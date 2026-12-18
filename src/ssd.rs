//! Independent NAND engine. No Spin, Move, HDD Geometry or Disk service calls.
//! Physical page contents + FTL + block state commit in one SQLite FULL transaction.
use crate::block::{BlockDevice, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs::{File, OpenOptions},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
fn err(e: impl std::fmt::Display) -> String {
    format!("Ошибка хранения NAND SSD: {e}")
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub capacity: u64,
    pub sector: u32,
    pub page: u32,
    pub pages_per_block: u32,
    pub blocks: u64,
    pub channels: u32,
    pub chips_per_channel: u32,
    pub dies_per_chip: u32,
    pub planes_per_die: u32,
    pub nand: String,
    pub interface: String,
    pub read_us: f64,
    pub program_us: f64,
    pub erase_us: f64,
    pub channel_mib: f64,
    pub controller_mib: f64,
    pub interface_mib: f64,
    pub command_us: f64,
    pub wear_enabled: bool,
    pub pe_limit: u64,
    pub wear_spread: u32,
    pub seed: u64,
    pub ambient: f64,
    pub initial_temperature: f64,
    pub idle_watts: f64,
    pub read_watts: f64,
    pub write_watts: f64,
    pub thermal_resistance: f64,
    pub heat_capacity: f64,
    pub throttle_start: f64,
    pub throttle_end: f64,
    pub experimental: bool,
    pub profile_name: String,
    pub profile_note: String,
    pub profile_source: String,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            capacity: 128 * 1048576,
            sector: 512,
            page: 16384,
            pages_per_block: 64,
            blocks: 160,
            channels: 4,
            chips_per_channel: 1,
            dies_per_chip: 1,
            planes_per_die: 2,
            nand: "TLC".into(),
            interface: "NVMe PCIe (модель поверх NBD)".into(),
            read_us: 50.,
            program_us: 600.,
            erase_us: 3000.,
            channel_mib: 400.,
            controller_mib: 2000.,
            interface_mib: 3500.,
            command_us: 10.,
            wear_enabled: false,
            pe_limit: 3000,
            wear_spread: 20,
            seed: 42,
            ambient: 25.,
            initial_temperature: 25.,
            idle_watts: 0.3,
            read_watts: 2.,
            write_watts: 5.,
            thermal_resistance: 12.,
            heat_capacity: 3.,
            throttle_start: 70.,
            throttle_end: 90.,
            experimental: false,
            profile_name: String::new(),
            profile_note: String::new(),
            profile_source: String::new(),
        }
    }
}
impl Config {
    pub fn logical_pages(&self) -> u64 {
        self.capacity.div_ceil(self.page as u64)
    }
    pub fn physical_pages(&self) -> u64 {
        self.blocks * self.pages_per_block as u64
    }
    pub fn validate(&self) -> Result<()> {
        if ![512, 4096].contains(&self.sector)
            || self.capacity < 1048576
            || self.capacity > 1024u64.pow(5)
            || self.capacity % self.sector as u64 != 0
        {
            return Err("Ёмкость SSD: 1 МиБ–1 ПиБ, кратная сектору 512/4096".into());
        }
        if !self.page.is_power_of_two()
            || self.page < self.sector
            || self.page > 1048576
            || !(2..=65536).contains(&self.pages_per_block)
        {
            return Err("Некорректная страница NAND или число страниц блока".into());
        }
        if (self.page as u64) * self.pages_per_block as u64 > 64 * 1048576 {
            return Err(
                "Для ограниченного буфера GC блок стирания должен быть не больше 64 МиБ".into(),
            );
        }
        if self.blocks < self.logical_pages().div_ceil(self.pages_per_block as u64) + 2
            || self
                .blocks
                .checked_mul(self.pages_per_block as u64)
                .is_none_or(|n| n > i64::MAX as u64)
        {
            return Err(
                "Нужна физическая NAND под логическую ёмкость и минимум два резервных блока".into(),
            );
        }
        if !(1..=4096).contains(&self.channels)
            || !(1..=1024).contains(&self.chips_per_channel)
            || !(1..=128).contains(&self.dies_per_chip)
            || !(1..=128).contains(&self.planes_per_die)
        {
            return Err("Некорректная иерархия NAND".into());
        }
        for v in [
            self.read_us,
            self.program_us,
            self.erase_us,
            self.channel_mib,
            self.controller_mib,
            self.interface_mib,
            self.command_us,
            self.thermal_resistance,
            self.heat_capacity,
        ] {
            if !v.is_finite() || v <= 0. || v > 1e12 {
                return Err("Времена, скорости и тепловые коэффициенты должны быть конечными и положительными".into());
            }
        }
        for v in [
            self.ambient,
            self.initial_temperature,
            self.throttle_start,
            self.throttle_end,
            self.idle_watts,
            self.read_watts,
            self.write_watts,
        ] {
            if !v.is_finite() || v.abs() > 1e6 {
                return Err("Некорректные тепловые параметры".into());
            }
        }
        if self.throttle_end <= self.throttle_start
            || self.idle_watts < 0.
            || self.read_watts < 0.
            || self.write_watts < 0.
            || self.pe_limit == 0
            || self.wear_spread > 90
        {
            return Err("Некорректные пороги температуры или ресурса NAND".into());
        }
        Ok(())
    }
    fn immutable_equal(&self, b: &Self) -> bool {
        self.capacity == b.capacity
            && self.sector == b.sector
            && self.page == b.page
            && self.pages_per_block == b.pages_per_block
            && self.blocks == b.blocks
            && self.channels == b.channels
            && self.chips_per_channel == b.chips_per_channel
            && self.dies_per_chip == b.dies_per_chip
            && self.planes_per_die == b.planes_per_die
    }
    fn threshold(&self, block: u64) -> u64 {
        let mut h = block ^ self.seed;
        h ^= h >> 30;
        h = h.wrapping_mul(0xbf58476d1ce4e5b9);
        let f = (h % 20001) as f64 / 10000. - 1.;
        (self.pe_limit as f64 * (1. + f * self.wear_spread as f64 / 100.))
            .round()
            .max(1.) as u64
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub host_read: u64,
    pub host_write: u64,
    pub nand_read: u64,
    pub nand_write: u64,
    pub trimmed: u64,
    pub operations: u64,
    pub errors: u64,
    pub erase_count: u64,
    pub gc_moved: u64,
    pub gc_seconds: f64,
    pub live_pages: u64,
    pub stored_pages: u64,
    pub bad_blocks: u64,
    pub cursor: u64,
    pub max_cycles: u64,
    pub latency: f64,
    pub max_latency: f64,
    pub controller_temp: f64,
    pub nand_temp: f64,
    pub package_temps: Vec<f64>,
    pub last_wall: f64,
    pub readonly: bool,
    pub power_cycles: u64,
    pub service_seconds: f64,
    pub simulation_lag: f64,
}
impl Default for Stats {
    fn default() -> Self {
        Self {
            host_read: 0,
            host_write: 0,
            nand_read: 0,
            nand_write: 0,
            trimmed: 0,
            operations: 0,
            errors: 0,
            erase_count: 0,
            gc_moved: 0,
            gc_seconds: 0.,
            live_pages: 0,
            stored_pages: 0,
            bad_blocks: 0,
            cursor: 0,
            max_cycles: 0,
            latency: 0.,
            max_latency: 0.,
            controller_temp: 25.,
            nand_temp: 25.,
            package_temps: Vec::new(),
            last_wall: wall(),
            readonly: false,
            power_cycles: 0,
            service_seconds: 0.,
            simulation_lag: 0.,
        }
    }
}
fn wall() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
fn temperature(t: f64, ambient: f64, watts: f64, r: f64, c: f64, dt: f64) -> f64 {
    let equilibrium = ambient + watts * r;
    equilibrium + (t - equilibrium) * (-dt.max(0.) / (r * c)).exp()
}
// At most 256 thermal nodes; larger geometries group packages by index modulo N.
fn thermal_nodes(cfg: &Config) -> usize {
    (cfg.channels as usize * cfg.chips_per_channel as usize).min(256)
}
fn package_node(cfg: &Config, block: u64) -> usize {
    (block % (cfg.channels as u64 * cfg.chips_per_channel as u64)) as usize % thermal_nodes(cfg)
}
fn thermal_idle(stats: &mut Stats, cfg: &Config, dt: f64) {
    let n = thermal_nodes(cfg);
    stats.package_temps.resize(n, stats.nand_temp);
    let r = cfg.thermal_resistance * n as f64;
    let c = cfg.heat_capacity / n as f64;
    for t in &mut stats.package_temps {
        *t = temperature(*t, cfg.ambient, cfg.idle_watts * 0.4 / n as f64, r, c, dt);
    }
    stats.nand_temp = stats
        .package_temps
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
}
#[derive(Clone, Serialize)]
struct Event {
    channel: u32,
    phys: u64,
    lpn: Option<u64>,
    operation: String,
    start: f64,
    end: f64,
}
struct Status {
    config: Config,
    stats: Stats,
    connected: bool,
    phase: String,
    error: String,
    events: VecDeque<Event>,
    latencies: VecDeque<f64>,
}
struct Core {
    db: Connection,
    config: Config,
    stats: Stats,
}
pub struct Ssd {
    pub socket: PathBuf,
    image_path: PathBuf,
    core: Mutex<Core>,
    status: Mutex<Status>,
    origin: Instant,
    _lock: File,
}
fn secure_file(path: &Path, create: bool) -> Result<File> {
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(create)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(err)?;
    if !f.metadata().map_err(err)?.is_file() {
        return Err("Образ NAND должен быть обычным файлом".into());
    }
    Ok(f)
}
impl Ssd {
    pub fn open(dir: &Path, id: usize, config: Config, create: bool) -> Result<Arc<Self>> {
        config.validate()?;
        let lock = secure_file(&dir.join(format!("ssd-{id}.lock")), create)?;
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err("SSD уже открыт другим процессом".into());
        }
        let path = dir.join(format!("ssd-{id}.nand"));
        if create {
            secure_file(&path, true)?.sync_all().map_err(err)?;
        } else {
            secure_file(&path, false)?;
        }
        for suffix in ["-wal", "-shm"] {
            let p = PathBuf::from(format!("{}{suffix}", path.display()));
            if std::fs::symlink_metadata(&p)
                .is_ok_and(|m| !m.is_file() || m.file_type().is_symlink())
            {
                return Err("Небезопасный файл WAL/SHM".into());
            }
        }
        let db = Connection::open(&path).map_err(err)?;
        db.busy_timeout(Duration::from_secs(2)).map_err(err)?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON; PRAGMA cache_size=-4096; PRAGMA temp_store=FILE;").map_err(err)?;
        let (mut cfg, mut stats) = (config, Stats::default());
        if create {
            db.execute_batch("CREATE TABLE meta(k TEXT PRIMARY KEY,v TEXT NOT NULL); CREATE TABLE pages(phys INTEGER PRIMARY KEY,block INTEGER NOT NULL,lpn INTEGER NOT NULL,valid INTEGER NOT NULL,data BLOB NOT NULL); CREATE INDEX pages_block ON pages(block); CREATE TABLE mapping(lpn INTEGER PRIMARY KEY,phys INTEGER NOT NULL UNIQUE REFERENCES pages(phys)); CREATE TABLE blocks(id INTEGER PRIMARY KEY,used INTEGER NOT NULL,live INTEGER NOT NULL,cycles INTEGER NOT NULL,bad INTEGER NOT NULL); CREATE INDEX gc_candidates ON blocks(bad,live,used);").map_err(err)?;
            stats.controller_temp = cfg.initial_temperature;
            stats.nand_temp = cfg.initial_temperature;
            db.execute("INSERT INTO meta VALUES('format','5')", [])
                .map_err(err)?;
            db.execute(
                "INSERT INTO meta VALUES('config',?1)",
                [serde_json::to_string(&cfg).map_err(err)?],
            )
            .map_err(err)?;
            db.execute(
                "INSERT INTO meta VALUES('stats',?1)",
                [serde_json::to_string(&stats).map_err(err)?],
            )
            .map_err(err)?;
        } else {
            let version: String = db
                .query_row("SELECT v FROM meta WHERE k='format'", [], |r| r.get(0))
                .map_err(err)?;
            if version != "5" {
                return Err("Неподдерживаемый формат NAND".into());
            }
            cfg = serde_json::from_str(
                &db.query_row::<String, _, _>("SELECT v FROM meta WHERE k='config'", [], |r| {
                    r.get(0)
                })
                .map_err(err)?,
            )
            .map_err(err)?;
            cfg.validate()?;
            stats = serde_json::from_str(
                &db.query_row::<String, _, _>("SELECT v FROM meta WHERE k='stats'", [], |r| {
                    r.get(0)
                })
                .map_err(err)?,
            )
            .map_err(err)?;
        }
        if stats.live_pages > stats.stored_pages
            || stats.stored_pages > cfg.physical_pages()
            || stats.bad_blocks > cfg.blocks
            || stats.cursor >= cfg.physical_pages()
            || !stats.controller_temp.is_finite()
            || !stats.nand_temp.is_finite()
            || stats.package_temps.len() > 256
            || stats.package_temps.iter().any(|t| !t.is_finite())
        {
            return Err(
                "Повреждены счётчики NAND; открытие остановлено без изменения страниц".into(),
            );
        }
        let idle = wall() - stats.last_wall;
        stats.controller_temp = temperature(
            stats.controller_temp,
            cfg.ambient,
            cfg.idle_watts * 0.6,
            cfg.thermal_resistance,
            cfg.heat_capacity,
            idle,
        );
        thermal_idle(&mut stats, &cfg, idle);
        stats.last_wall = wall();
        stats.power_cycles += 1;
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let socket = runtime.join(format!(
            "msl05-ssd-{}-{}-{id}.sock",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let s = Arc::new(Self {
            socket,
            image_path: path,
            origin: Instant::now(),
            status: Mutex::new(Status {
                config: cfg.clone(),
                stats: stats.clone(),
                connected: false,
                phase: "idle".into(),
                error: String::new(),
                events: VecDeque::new(),
                latencies: VecDeque::new(),
            }),
            core: Mutex::new(Core {
                db,
                config: cfg,
                stats,
            }),
            _lock: lock,
        });
        crate::block::listen(&s, &s.socket)?;
        Ok(s)
    }
    pub fn snapshot(&self) -> Value {
        let s = self.status.lock().unwrap();
        let now = self.origin.elapsed().as_secs_f64();
        let mut stats = s.stats.clone();
        let idle = wall() - stats.last_wall;
        stats.controller_temp = temperature(
            stats.controller_temp,
            s.config.ambient,
            s.config.idle_watts * 0.6,
            s.config.thermal_resistance,
            s.config.heat_capacity,
            idle,
        );
        thermal_idle(&mut stats, &s.config, idle);
        let mut channels = vec![
            json!({"phase":"idle","phys":null,"recent":""});
            (s.config.channels as usize).min(64)
        ];
        for e in &s.events {
            if e.channel as usize >= channels.len() {
                continue;
            }
            if now >= e.end && now - e.end < 0.15 {
                channels[e.channel as usize]["recent"] = json!(e.operation);
            }
            if now >= e.start && now < e.end {
                channels[e.channel as usize] =
                    json!({"phase":e.operation,"phys":e.phys,"lpn":e.lpn});
            }
        }
        let mut latencies: Vec<_> = s.latencies.iter().copied().collect();
        latencies.sort_by(f64::total_cmp);
        let percentile = |q: f64| {
            if latencies.is_empty() {
                0.
            } else {
                latencies[((latencies.len() - 1) as f64 * q).ceil() as usize]
            }
        };
        json!({"time":now,"kind":"ssd","config":s.config,"socket":self.socket,"connected":s.connected,"ready":s.error.is_empty(),"phase":s.phase,"read":stats.host_read,"written":stats.host_write,"ops":stats.operations,"queue":if s.phase=="idle"{0}else{1},"latency":if stats.operations>0{stats.latency/stats.operations as f64}else{0.},"maxLatency":stats.max_latency,"p50":percentile(0.5),"p95":percentile(0.95),"p99":percentile(0.99),"error":s.error,"stats":stats,"channels":channels,"waf":if stats.host_write>0{stats.nand_write as f64/stats.host_write as f64}else{0.},"events":s.events.iter().rev().filter(|e|e.start<=now && now-e.end<0.65).take(2048).collect::<Vec<_>>(),"transport":"Linux NBD; интерфейс SATA/NVMe моделируется","controller":"FIFO: одна команда; каналы параллельны внутри команды","cache":"write-through, без DRAM/SLC","ftl":"page-level, физические страницы out-of-place"})
    }
    fn publish(&self, c: &Core) {
        let mut s = self.status.lock().unwrap();
        s.stats = c.stats.clone();
        s.config = c.config.clone();
    }
    fn schedule(&self, c: &Config, stats: &Stats) -> Schedule {
        let mut cooled = stats.clone();
        let idle = (wall() - stats.last_wall).max(0.);
        thermal_idle(&mut cooled, c, idle);
        cooled.controller_temp = temperature(
            stats.controller_temp,
            c.ambient,
            c.idle_watts * 0.6,
            c.thermal_resistance,
            c.heat_capacity,
            idle,
        );
        Schedule::new(self.origin.elapsed().as_secs_f64(), c, &cooled)
    }
    fn wait_schedule(&self, plan: &Schedule) {
        {
            let mut s = self.status.lock().unwrap();
            s.events.extend(plan.events.iter().cloned());
            while s.events.len() > 8192 {
                s.events.pop_front();
            }
        }
        let deadline = self.origin + Duration::from_secs_f64(plan.finish.max(0.));
        if let Some(d) = deadline.checked_duration_since(Instant::now()) {
            std::thread::sleep(d)
        }
    }
    fn physical(&self, c: &mut Core, plan: &Schedule, write: bool) {
        let duration = (plan.finish - plan.start).max(0.);
        let cfg = &c.config;
        let idle = (wall() - c.stats.last_wall - duration).max(0.);
        c.stats.controller_temp = temperature(
            c.stats.controller_temp,
            cfg.ambient,
            cfg.idle_watts * 0.6,
            cfg.thermal_resistance,
            cfg.heat_capacity,
            idle,
        );
        thermal_idle(&mut c.stats, cfg, idle);
        let p = if write {
            cfg.write_watts
        } else {
            cfg.read_watts
        };
        c.stats.controller_temp = temperature(
            c.stats.controller_temp,
            cfg.ambient,
            p * 0.4,
            cfg.thermal_resistance,
            cfg.heat_capacity,
            duration,
        );
        let n = thermal_nodes(cfg);
        let mut activity = vec![0.; n];
        for e in &plan.events {
            activity[package_node(cfg, e.phys / cfg.pages_per_block as u64)] +=
                (e.end - e.start).max(0.);
        }
        let total: f64 = activity.iter().sum();
        for (i, t) in c.stats.package_temps.iter_mut().enumerate() {
            let baseline = (cfg.idle_watts * 0.4).min(p * 0.6);
            let watts = if total > 0. {
                baseline / n as f64 + (p * 0.6 - baseline) * activity[i] / total
            } else {
                p * 0.6 / n as f64
            };
            *t = temperature(
                *t,
                cfg.ambient,
                watts,
                cfg.thermal_resistance * n as f64,
                cfg.heat_capacity / n as f64,
                duration,
            );
        }
        c.stats.nand_temp = c
            .stats
            .package_temps
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        c.stats.last_wall = wall();
        c.stats.service_seconds += duration;
        c.stats.simulation_lag += (self.origin.elapsed().as_secs_f64() - plan.finish).max(0.);
    }
    fn load_page(c: &Core, lpn: u64) -> Result<Option<(u64, Vec<u8>)>> {
        let row:Option<(u64,Vec<u8>,u32)>=c.db.query_row("SELECT p.phys,p.data,coalesce(b.bad,0) FROM mapping m JOIN pages p ON p.phys=m.phys LEFT JOIN blocks b ON b.id=p.block WHERE m.lpn=?1",[lpn],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(err)?;
        match row {
            Some((_, _, bad)) if bad != 0 => Err(format!(
                "Неисправимый блок NAND для логической страницы {lpn}"
            )),
            Some((p, b, _)) => Ok(Some((p, b))),
            None => Ok(None),
        }
    }
    fn allocate(c: &mut Core, reserved: &mut HashSet<u64>, exclude: Option<u64>) -> Result<u64> {
        let total = c.config.physical_pages();
        let ppb = c.config.pages_per_block as u64;
        // Round-robin blocks distributes pages over independent channels without
        // putting one physical erase block on several channels.
        for _ in 0..total {
            let cursor = c.stats.cursor % total;
            c.stats.cursor = (cursor + 1) % total;
            let block = cursor % c.config.blocks;
            let phys = block * ppb + cursor / c.config.blocks;
            if Some(block) == exclude || reserved.contains(&phys) {
                continue;
            }
            let bad: u32 =
                c.db.query_row("SELECT bad FROM blocks WHERE id=?1", [block], |r| r.get(0))
                    .optional()
                    .map_err(err)?
                    .unwrap_or(0);
            if bad != 0 {
                continue;
            }
            if c.db
                .query_row("SELECT 1 FROM pages WHERE phys=?1", [phys], |r| {
                    r.get::<_, u32>(0)
                })
                .optional()
                .map_err(err)?
                .is_none()
            {
                reserved.insert(phys);
                return Ok(phys);
            }
        }
        Err("ENOSPC: свободные страницы NAND исчерпаны".into())
    }
    fn free(c: &Core) -> u64 {
        c.config
            .physical_pages()
            .saturating_sub(c.stats.bad_blocks * c.config.pages_per_block as u64)
            .saturating_sub(c.stats.stored_pages)
    }
    fn store_stats(db: &Connection, stats: &Stats) -> Result<()> {
        db.execute(
            "UPDATE meta SET v=?1 WHERE k='stats'",
            [serde_json::to_string(stats).map_err(err)?],
        )
        .map_err(err)?;
        Ok(())
    }
    fn insert_page(
        db: &Connection,
        cfg: &Config,
        lpn: u64,
        phys: u64,
        old: Option<u64>,
        data: &[u8],
    ) -> Result<()> {
        let block = phys / cfg.pages_per_block as u64;
        if let Some(old) = old {
            db.execute("DELETE FROM mapping WHERE lpn=?1", [lpn])
                .map_err(err)?;
            db.execute("UPDATE pages SET valid=0 WHERE phys=?1", [old])
                .map_err(err)?;
            db.execute(
                "UPDATE blocks SET live=live-1 WHERE id=?1",
                [old / cfg.pages_per_block as u64],
            )
            .map_err(err)?;
        }
        db.execute(
            "INSERT INTO pages VALUES(?1,?2,?3,1,?4)",
            params![phys, block, lpn, data],
        )
        .map_err(err)?;
        db.execute("INSERT INTO mapping VALUES(?1,?2)", params![lpn, phys])
            .map_err(err)?;
        db.execute("INSERT INTO blocks VALUES(?1,1,1,0,0) ON CONFLICT(id) DO UPDATE SET used=used+1,live=live+1",[block]).map_err(err)?;
        Ok(())
    }
    fn gc(&self, c: &mut Core) -> Result<bool> {
        let victim:Option<(u64,u64,u64,u64)>=c.db.query_row("SELECT id,used,live,cycles FROM blocks WHERE bad=0 AND used>live ORDER BY live ASC,used DESC LIMIT 1",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(err)?;
        let Some((block, used, live, cycles)) = victim else {
            return Ok(false);
        };
        if Self::free(c) < live {
            return Ok(false);
        }
        let pages: Vec<(u64, u64, Vec<u8>)> = {
            let mut stmt =
                c.db.prepare("SELECT lpn,phys,data FROM pages WHERE block=?1 AND valid=1")
                    .map_err(err)?;
            let rows = stmt
                .query_map([block], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(err)?;
            rows.collect::<std::result::Result<_, _>>().map_err(err)?
        };
        let mut reserved = HashSet::new();
        let mut moves = Vec::new();
        let mut plan = self.schedule(&c.config, &c.stats);
        for (lpn, old, data) in pages {
            let new = Self::allocate(c, &mut reserved, Some(block))?;
            let read = plan.nand(old, Some(lpn), "gc-read", c.config.read_us, 0.);
            plan.nand(new, Some(lpn), "gc-write", c.config.program_us, read);
            moves.push((lpn, old, new, data));
        }
        let dependency = plan.finish;
        plan.nand(
            block * c.config.pages_per_block as u64,
            None,
            "erase",
            c.config.erase_us,
            dependency,
        );
        self.wait_schedule(&plan);
        let mut stats = c.stats.clone();
        stats.nand_read += live * c.config.page as u64;
        stats.nand_write += live * c.config.page as u64;
        stats.gc_moved += live;
        stats.gc_seconds += plan.finish - plan.start;
        stats.erase_count += 1;
        stats.stored_pages = stats.stored_pages + live - used;
        stats.max_cycles = stats.max_cycles.max(cycles + 1);
        let bad = c.config.wear_enabled && cycles + 1 >= c.config.threshold(block);
        if bad {
            stats.bad_blocks += 1;
        }
        let tx = c.db.transaction().map_err(err)?;
        for (lpn, old, new, data) in moves {
            Self::insert_page(&tx, &c.config, lpn, new, Some(old), &data)?;
        }
        tx.execute("DELETE FROM pages WHERE block=?1", [block])
            .map_err(err)?;
        tx.execute(
            "UPDATE blocks SET used=0,live=0,cycles=cycles+1,bad=?2 WHERE id=?1",
            params![block, bad as u32],
        )
        .map_err(err)?;
        Self::store_stats(&tx, &stats)?;
        tx.commit().map_err(err)?;
        c.stats = stats;
        self.physical(c, &plan, true);
        self.publish(c);
        Ok(true)
    }
    fn make_space(&self, c: &mut Core, pages: u64) -> Result<()> {
        let reserve = c.config.pages_per_block as u64;
        while Self::free(c) < pages + reserve {
            if !self.gc(c)? {
                c.stats.readonly = true;
                return Err("EROFS: резерв NAND исчерпан; запись остановлена".into());
            }
        }
        Ok(())
    }
    fn write(&self, c: &mut Core, offset: u64, data: &[u8]) -> Result<()> {
        if c.stats.readonly {
            return Err("EROFS: SSD в режиме только чтения".into());
        }
        let page = c.config.page as u64;
        let end = offset + data.len() as u64;
        let mut cursor = offset;
        while cursor < end {
            let first = cursor / page;
            let max_pages = (c.config.pages_per_block as u64 / 2).clamp(1, 128);
            let stop = end.min((first + max_pages) * page);
            let count = (stop - 1) / page - first + 1;
            self.make_space(c, count)?;
            let mut reserved = HashSet::new();
            let mut changes = Vec::new();
            let mut plan = self.schedule(&c.config, &c.stats);
            let mut rmw_reads = 0;
            for lpn in first..=(stop - 1) / page {
                let old = Self::load_page(c, lpn)?;
                let old_phys = old.as_ref().map(|x| x.0);
                let mut bytes = old.map_or_else(|| vec![0; page as usize], |x| x.1);
                let from = cursor.max(lpn * page);
                let to = stop.min((lpn + 1) * page);
                let mut dependency = 0.;
                if (from > lpn * page || to < (lpn + 1) * page) && old_phys.is_some() {
                    dependency =
                        plan.nand(old_phys.unwrap(), Some(lpn), "read", c.config.read_us, 0.);
                    rmw_reads += 1;
                }
                bytes[(from - lpn * page) as usize..(to - lpn * page) as usize]
                    .copy_from_slice(&data[(from - offset) as usize..(to - offset) as usize]);
                let phys = Self::allocate(c, &mut reserved, None)?;
                plan.nand(phys, Some(lpn), "write", c.config.program_us, dependency);
                changes.push((lpn, phys, old_phys, bytes));
            }
            plan.transfer(stop - cursor);
            self.wait_schedule(&plan);
            let mut stats = c.stats.clone();
            stats.host_write += stop - cursor;
            stats.nand_write += count * page;
            stats.nand_read += rmw_reads * page;
            stats.stored_pages += count;
            stats.live_pages += changes.iter().filter(|x| x.2.is_none()).count() as u64;
            let tx = c.db.transaction().map_err(err)?;
            for (lpn, phys, old, bytes) in changes {
                Self::insert_page(&tx, &c.config, lpn, phys, old, &bytes)?;
            }
            Self::store_stats(&tx, &stats)?;
            tx.commit().map_err(err)?;
            c.stats = stats;
            self.physical(c, &plan, true);
            self.publish(c);
            cursor = stop;
        }
        Ok(())
    }
    fn read(&self, c: &mut Core, offset: u64, len: usize) -> Result<Vec<u8>> {
        let page = c.config.page as u64;
        let mut out = vec![0; len];
        let mut plan = self.schedule(&c.config, &c.stats);
        let mut count = 0;
        if len > 0 {
            for lpn in offset / page..=(offset + len as u64 - 1) / page {
                if let Some((phys, bytes)) = Self::load_page(c, lpn)? {
                    plan.nand(phys, Some(lpn), "read", c.config.read_us, 0.);
                    count += 1;
                    let a = offset.max(lpn * page);
                    let b = (offset + len as u64).min((lpn + 1) * page);
                    out[(a - offset) as usize..(b - offset) as usize].copy_from_slice(
                        &bytes[(a - lpn * page) as usize..(b - lpn * page) as usize],
                    );
                }
            }
        }
        plan.transfer(len as u64);
        self.wait_schedule(&plan);
        c.stats.host_read += len as u64;
        c.stats.nand_read += count * page;
        self.physical(c, &plan, false);
        Ok(out)
    }
    fn trim(&self, c: &mut Core, offset: u64, len: usize) -> Result<()> {
        let page = c.config.page as u64;
        let end = offset + len as u64;
        let mut cursor = offset;
        let original_host_writes = c.stats.host_write;
        let original_trimmed = c.stats.trimmed;
        // Partial-page discard must preserve neighbouring live sectors.
        if cursor < end && cursor % page != 0 {
            let to = end.min(cursor.next_multiple_of(page));
            self.write(c, cursor, &vec![0; (to - cursor) as usize])?;
            cursor = to;
        }
        let full_end = end / page * page;
        if cursor < full_end {
            let mut plan = self.schedule(&c.config, &c.stats);
            plan.transfer(0);
            self.wait_schedule(&plan);
            let tx = c.db.transaction().map_err(err)?;
            let rows: Vec<(u64, u64)> = {
                let mut stmt = tx
                    .prepare("SELECT lpn,phys FROM mapping WHERE lpn>=?1 AND lpn<?2")
                    .map_err(err)?;
                let rows = stmt
                    .query_map(params![cursor / page, full_end / page], |r| {
                        Ok((r.get(0)?, r.get(1)?))
                    })
                    .map_err(err)?;
                rows.collect::<std::result::Result<_, _>>().map_err(err)?
            };
            let mut stats = c.stats.clone();
            for (lpn, phys) in rows {
                tx.execute("DELETE FROM mapping WHERE lpn=?1", [lpn])
                    .map_err(err)?;
                tx.execute("UPDATE pages SET valid=0 WHERE phys=?1", [phys])
                    .map_err(err)?;
                tx.execute(
                    "UPDATE blocks SET live=live-1 WHERE id=?1",
                    [phys / c.config.pages_per_block as u64],
                )
                .map_err(err)?;
                stats.live_pages -= 1;
            }
            stats.trimmed += full_end - cursor;
            Self::store_stats(&tx, &stats)?;
            tx.commit().map_err(err)?;
            c.stats = stats;
            cursor = full_end;
        }
        if cursor < end {
            self.write(c, cursor, &vec![0; (end - cursor) as usize])?;
        }
        c.stats.host_write = original_host_writes;
        c.stats.trimmed = original_trimmed + len as u64;
        Self::store_stats(&c.db, &c.stats)?;
        Ok(())
    }
    pub fn configure(&self, config: Config) -> Result<()> {
        config.validate()?;
        let mut c = self.core.lock().unwrap();
        if !config.immutable_equal(&c.config) {
            return Err("Геометрию NAND и число каналов существующего SSD менять нельзя; создайте новый SSD".into());
        }
        c.db.execute(
            "UPDATE meta SET v=?1 WHERE k='config'",
            [serde_json::to_string(&config).map_err(err)?],
        )
        .map_err(err)?;
        c.config = config;
        self.publish(&c);
        Ok(())
    }
    fn render_grid(
        image: PathBuf,
        cfg: Config,
        mut stats: Stats,
        first: u64,
        count: u64,
    ) -> Result<Value> {
        let total = cfg.physical_pages();
        let first = first.min(total - 1);
        let count = count.clamp(1, 524288).min(total - first);
        let end = first + count;
        let ppb = cfg.pages_per_block as u64;
        let block_first = first / ppb;
        let block_end = end.div_ceil(ppb);
        let db = Connection::open_with_flags(
            image,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(err)?;
        db.busy_timeout(Duration::from_millis(20)).map_err(err)?;
        db.execute_batch("BEGIN;").map_err(err)?;
        let mut states = vec![b'0'; count as usize];
        {
            let mut stmt = db
                .prepare("SELECT phys,valid FROM pages WHERE phys>=?1 AND phys<?2")
                .map_err(err)?;
            let mut rows = stmt.query(params![first, end]).map_err(err)?;
            while let Some(r) = rows.next().map_err(err)? {
                let phys: u64 = r.get(0).map_err(err)?;
                let valid: bool = r.get(1).map_err(err)?;
                states[(phys - first) as usize] = if valid { b'1' } else { b'2' };
            }
        }
        let elapsed = wall() - stats.last_wall;
        thermal_idle(&mut stats, &cfg, elapsed);
        let mut wear = vec![0.; (block_end - block_first) as usize];
        let mut temps = Vec::with_capacity(wear.len());
        for block in block_first..block_end {
            temps.push(stats.package_temps[package_node(&cfg, block)]);
        }
        {
            let mut stmt = db
                .prepare("SELECT id,cycles,bad FROM blocks WHERE id>=?1 AND id<?2")
                .map_err(err)?;
            let mut rows = stmt.query(params![block_first, block_end]).map_err(err)?;
            while let Some(r) = rows.next().map_err(err)? {
                let block: u64 = r.get(0).map_err(err)?;
                let cycles: u64 = r.get(1).map_err(err)?;
                let bad: u32 = r.get(2).map_err(err)?;
                wear[(block - block_first) as usize] =
                    (cycles as f64 / cfg.threshold(block) as f64).min(1.);
                if bad != 0 {
                    let a = (block * ppb).max(first) - first;
                    let b = ((block + 1) * ppb).min(end) - first;
                    states[a as usize..b as usize].fill(b'3');
                }
            }
        }
        let mut counts = [0u64; 4];
        for b in &states {
            counts[(b - b'0') as usize] += 1;
        }
        Ok(
            json!({"first":first,"count":count,"total":total,"states":String::from_utf8(states).map_err(err)?,
            "pages_per_block":ppb,"block_first":block_first,"channels":cfg.channels,"wear":wear,"temperatures":temps,
            "free_pages":counts[0],"valid_pages":counts[1],"stale_pages":counts[2],"bad_pages":counts[3],
            "state_stamp":[stats.host_write,stats.trimmed,stats.erase_count,stats.bad_blocks,cfg.pe_limit,cfg.wear_spread as u64,cfg.seed]}),
        )
    }
    pub fn map(&self, first: u64, count: u64, pages: bool) -> Result<Value> {
        self.map_view(first, count, pages, false)
    }
    pub fn map_view(&self, first: u64, budget: u64, pages: bool, overview: bool) -> Result<Value> {
        let (cfg, thermal) = {
            let s = self.status.lock().unwrap();
            (s.config.clone(), s.stats.clone())
        };
        Self::render_map(
            self.image_path.clone(),
            cfg,
            thermal,
            first,
            budget,
            pages,
            overview,
        )
    }
    fn render_map(
        image_path: PathBuf,
        cfg: Config,
        mut thermal: Stats,
        first: u64,
        budget: u64,
        pages: bool,
        overview: bool,
    ) -> Result<Value> {
        // Read-only WAL snapshot, no owning device Arc or registry/I/O lock.
        let db = Connection::open_with_flags(
            &image_path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(err)?;
        db.busy_timeout(Duration::from_millis(20)).map_err(err)?;
        db.execute_batch("BEGIN;").map_err(err)?;
        let elapsed = wall() - thermal.last_wall;
        thermal_idle(&mut thermal, &cfg, elapsed);
        let limit = if pages {
            cfg.physical_pages()
        } else {
            cfg.blocks
        };
        let budget = budget.clamp(1, 16384);
        let first = if overview { 0 } else { first.min(limit - 1) };
        // Large page overviews aggregate whole erase blocks, preserving exact totals.
        let stride = if !overview || limit <= budget {
            1
        } else if pages {
            cfg.blocks.div_ceil(budget) * cfg.pages_per_block as u64
        } else {
            limit.div_ceil(budget)
        };
        let count = if overview {
            limit.div_ceil(stride)
        } else {
            budget.min(limit - first)
        };
        let end = (first + count * stride).min(limit);
        let ppb = cfg.pages_per_block as u64;
        let first_block = if pages { first / ppb } else { first };
        let end_block = if pages { end.div_ceil(ppb) } else { end };
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let begin = first + i * stride;
            let end = (begin + stride).min(limit);
            let block = if pages { begin / ppb } else { begin };
            let total = if pages {
                end - begin
            } else {
                (end - begin) * ppb
            };
            out.push(json!({"index":begin,"end":end,"block":block,"phys_first":if pages{begin}else{begin*ppb},
                "phys_end":if pages{end}else{end*ppb},"total_pages":total,"valid_pages":0,"stale_pages":0,
                "bad_pages":0,"free_pages":total,"cycles":0,"wear":0.,"state":"free","lpn":null,
                "channel":if stride==1{json!(block%cfg.channels as u64)}else{Value::Null},
                "chip":(block/cfg.channels as u64)%cfg.chips_per_channel as u64,
                "die":(block/(cfg.channels as u64*cfg.chips_per_channel as u64))%cfg.dies_per_chip as u64,
                "plane":(block/(cfg.channels as u64*cfg.chips_per_channel as u64*cfg.dies_per_chip as u64))%cfg.planes_per_die as u64,
                "temperature":thermal.package_temps[package_node(&cfg,block)],"thermal_node":package_node(&cfg,block)}));
        }
        // A single metadata scan rather than 2 SQL queries per visible cell.
        let mut blocks = HashMap::new();
        let mut stmt = db
            .prepare("SELECT id,used,live,cycles,bad FROM blocks WHERE id>=?1 AND id<?2")
            .map_err(err)?;
        let mut rows = stmt.query(params![first_block, end_block]).map_err(err)?;
        while let Some(r) = rows.next().map_err(err)? {
            let id: u64 = r.get(0).map_err(err)?;
            let used: u64 = r.get(1).map_err(err)?;
            let live: u64 = r.get(2).map_err(err)?;
            let cycles: u64 = r.get(3).map_err(err)?;
            let bad: u32 = r.get(4).map_err(err)?;
            if pages && stride == 1 {
                blocks.insert(id, (cycles, bad));
                continue;
            }
            let addr = if pages { id * ppb } else { id };
            let i = ((addr - first) / stride) as usize;
            let row = &mut out[i];
            if bad != 0 {
                row["bad_pages"] = json!(row["bad_pages"].as_u64().unwrap() + ppb);
            } else {
                row["valid_pages"] = json!(row["valid_pages"].as_u64().unwrap() + live);
                row["stale_pages"] = json!(row["stale_pages"].as_u64().unwrap() + used - live);
            }
            row["cycles"] = json!(row["cycles"].as_u64().unwrap().max(cycles));
            row["wear"] = json!(row["wear"]
                .as_f64()
                .unwrap()
                .max((cycles as f64 / cfg.threshold(id) as f64).min(1.)));
            row["temperature"] = json!(row["temperature"]
                .as_f64()
                .unwrap()
                .max(thermal.package_temps[package_node(&cfg, id)]));
        }
        if pages && stride == 1 {
            // At most budget pages; no BLOB data are read into Rust memory.
            let mut stmt = db
                .prepare("SELECT phys,lpn,valid FROM pages WHERE phys>=?1 AND phys<?2")
                .map_err(err)?;
            let mut rows = stmt.query(params![first, end]).map_err(err)?;
            while let Some(r) = rows.next().map_err(err)? {
                let phys: u64 = r.get(0).map_err(err)?;
                let lpn: u64 = r.get(1).map_err(err)?;
                let valid: bool = r.get(2).map_err(err)?;
                let row = &mut out[(phys - first) as usize];
                row[if valid { "valid_pages" } else { "stale_pages" }] = json!(1);
                if valid {
                    row["lpn"] = json!(lpn);
                }
            }
            for row in &mut out {
                let block = row["block"].as_u64().unwrap();
                let (cycles, bad) = blocks.get(&block).copied().unwrap_or((0, 0));
                row["cycles"] = json!(cycles);
                row["wear"] = json!((cycles as f64 / cfg.threshold(block) as f64).min(1.));
                if bad != 0 {
                    row["bad_pages"] = json!(1);
                    row["valid_pages"] = json!(0);
                    row["stale_pages"] = json!(0);
                    row["lpn"] = Value::Null;
                }
            }
        }
        let mut totals = [0u64; 4];
        for row in &mut out {
            let valid = row["valid_pages"].as_u64().unwrap();
            let stale = row["stale_pages"].as_u64().unwrap();
            let bad = row["bad_pages"].as_u64().unwrap();
            let total = row["total_pages"].as_u64().unwrap();
            let free = total.saturating_sub(valid + stale + bad);
            row["free_pages"] = json!(free);
            row["live"] = json!(valid);
            row["used"] = json!(valid + stale);
            row["state"] = json!(if bad == total {
                "bad"
            } else if valid == total {
                "valid"
            } else if stale == total {
                "stale"
            } else if free == total {
                "free"
            } else {
                "mixed"
            });
            totals[0] += valid;
            totals[1] += stale;
            totals[2] += free;
            totals[3] += bad;
        }
        Ok(
            json!({"busy":false,"first":first,"count":count,"total":limit,"pages":pages,"overview":overview,
            "stride":stride,"covered_end":end,"state_stamp":[thermal.host_write,thermal.trimmed,thermal.erase_count,thermal.bad_blocks,cfg.pe_limit,cfg.wear_spread as u64,cfg.seed],"valid_pages":totals[0],"stale_pages":totals[1],"free_pages":totals[2],"bad_pages":totals[3],"cells":out}),
        )
    }
}
impl BlockDevice for Ssd {
    fn capacity(&self) -> u64 {
        self.status.lock().unwrap().config.capacity
    }
    fn sector(&self) -> u32 {
        self.status.lock().unwrap().config.sector
    }
    fn virgin(&self) -> bool {
        self.status.lock().unwrap().stats.host_write == 0
    }
    fn rotational(&self) -> bool {
        false
    }
    fn discard_supported(&self) -> bool {
        true
    }
    fn set_connected(&self, v: bool) {
        self.status.lock().unwrap().connected = v;
    }
    fn execute(&self, cmd: u32, offset: u64, len: usize, data: Option<Vec<u8>>) -> Result<Vec<u8>> {
        let begin = Instant::now();
        let mut c = self.core.lock().unwrap();
        let cfg = &c.config;
        if cmd != 3
            && (offset % cfg.sector as u64 != 0
                || len % cfg.sector as usize != 0
                || offset
                    .checked_add(len as u64)
                    .is_none_or(|e| e > cfg.capacity)
                || len > 32 * 1048576)
        {
            return Err("Запрос выходит за границы SSD или не выровнен по сектору".into());
        }
        {
            self.status.lock().unwrap().phase = match cmd {
                0 => "read",
                1 => "write",
                3 => "flush",
                4 => "trim",
                _ => "error",
            }
            .into();
        }
        let result = match cmd {
            0 => self.read(&mut c, offset, len),
            1 => {
                if let Some(data) = data {
                    if data.len() != len {
                        Err("Неверная длина записи SSD".into())
                    } else {
                        self.write(&mut c, offset, &data).map(|_| vec![])
                    }
                } else {
                    Err("Нет данных записи SSD".into())
                }
            }
            3 => Self::store_stats(&c.db, &c.stats)
                .and_then(|_| {
                    c.db.execute_batch("PRAGMA wal_checkpoint(FULL);")
                        .map_err(err)
                })
                .map(|_| vec![]),
            4 => self.trim(&mut c, offset, len).map(|_| vec![]),
            _ => Err("Команда SSD не поддерживается".into()),
        };
        let latency = begin.elapsed().as_secs_f64();
        c.stats.operations += 1;
        c.stats.latency += latency;
        c.stats.max_latency = c.stats.max_latency.max(latency);
        if result.is_err() {
            c.stats.errors += 1;
        }
        // Successful write data/FTL are already FULL-committed. SMART read counters
        // are periodically captured by writes and explicitly at FLUSH/disconnect.
        self.publish(&c);
        let mut status = self.status.lock().unwrap();
        status.phase = "idle".into();
        if let Err(e) = &result {
            status.error = e.clone();
        }
        status.latencies.push_back(latency);
        while status.latencies.len() > 1024 {
            status.latencies.pop_front();
        }
        result
    }
}
impl Drop for Ssd {
    fn drop(&mut self) {
        if let Ok(c) = self.core.get_mut() {
            let _ = Self::store_stats(&c.db, &c.stats);
            let _ = c.db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
        let _ = std::fs::remove_file(&self.socket);
        let _ = std::fs::remove_file(self.socket.with_extension("nbd"));
    }
}
struct Schedule {
    start: f64,
    finish: f64,
    lanes: Vec<f64>,
    events: Vec<Event>,
    config: Config,
    slow: f64,
}
impl Schedule {
    fn new(now: f64, c: &Config, s: &Stats) -> Self {
        let t = s
            .package_temps
            .iter()
            .copied()
            .fold(s.controller_temp.max(s.nand_temp), f64::max);
        let factor = ((t - c.throttle_start) / (c.throttle_end - c.throttle_start)).clamp(0., 1.);
        let start = now + c.command_us / 1e6;
        Self {
            start: now,
            finish: start,
            lanes: vec![start; c.channels as usize],
            events: vec![],
            config: c.clone(),
            slow: 1. + factor * 9.,
        }
    }
    fn nand(
        &mut self,
        phys: u64,
        lpn: Option<u64>,
        operation: &str,
        microseconds: f64,
        dependency: f64,
    ) -> f64 {
        let ch = (phys / self.config.pages_per_block as u64 % self.config.channels as u64) as usize;
        let start = self.lanes[ch].max(dependency);
        let transfer = if operation == "erase" {
            0.
        } else {
            self.config.page as f64 / (self.config.channel_mib * 1048576.)
        };
        let end = start + (microseconds / 1e6 + transfer) * self.slow;
        self.lanes[ch] = end;
        self.finish = self.finish.max(end);
        self.events.push(Event {
            channel: ch as u32,
            phys,
            lpn,
            operation: operation.into(),
            start,
            end,
        });
        end
    }
    fn transfer(&mut self, bytes: u64) {
        self.finish += bytes as f64
            / (self.config.controller_mib.min(self.config.interface_mib) * 1048576.)
            * self.slow;
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Manifest {
    version: u32,
    kind: String,
    name: String,
    disks: Vec<Config>,
    raid: bool,
    stripe: u32,
}
struct Project {
    path: PathBuf,
    manifest: Manifest,
    disks: Vec<Arc<Ssd>>,
}
static PROJECT: OnceLock<Mutex<Option<Project>>> = OnceLock::new();
pub fn active() -> bool {
    PROJECT.get().is_some_and(|p| p.lock().unwrap().is_some())
}
pub fn connected() -> bool {
    PROJECT.get().is_some_and(|p| {
        p.lock()
            .unwrap()
            .as_ref()
            .is_some_and(|p| p.disks.iter().any(|d| d.status.lock().unwrap().connected))
    })
}
pub fn command(v: Value) -> Result<Value> {
    let cmd = v["cmd"].as_str().unwrap_or("");
    if cmd == "ssd_defaults" {
        return Ok(json!(Config::default()));
    }
    let registry = PROJECT.get_or_init(|| Mutex::new(None));
    let mut guard = registry.lock().unwrap();
    if cmd == "create_ssd" || cmd == "open_ssd" {
        if guard
            .as_ref()
            .is_some_and(|p| p.disks.iter().any(|d| d.status.lock().unwrap().connected))
        {
            return Err("Сначала безопасно отключите SSD".into());
        }
        let path = PathBuf::from(v["path"].as_str().ok_or("Не указан путь SSD-проекта")?);
        let create = cmd == "create_ssd";
        let manifest: Manifest = if create {
            serde_json::from_value(v["manifest"].clone()).map_err(err)?
        } else {
            crate::check_project_05(&path, "ssd")?;
            serde_json::from_slice(&std::fs::read(path.join("project.json")).map_err(err)?)
                .map_err(err)?
        };
        if manifest.version != 5
            || manifest.kind != "ssd"
            || manifest.disks.is_empty()
            || manifest.disks.len() > 40
            || manifest.raid && manifest.disks.len() < 2
            || ![4, 8, 16, 32, 64, 128, 256, 512, 1024].contains(&manifest.stripe)
        {
            return Err("Некорректный SSD-проект 0.5".into());
        }
        let mut max_buffer = 0u64;
        for c in &manifest.disks {
            c.validate()?;
            max_buffer =
                max_buffer.saturating_add(c.page as u64 * c.pages_per_block as u64 + 32 * 1048576);
        }
        if max_buffer > 1024 * 1048576 {
            return Err("Слишком большие совокупные буферы SSD: уменьшите число SSD или блок стирания (лимит 1 ГиБ)".into());
        }
        if create {
            std::fs::create_dir(&path).map_err(err)?;
        }
        let mut disks = vec![];
        for (i, c) in manifest.disks.iter().enumerate() {
            match Ssd::open(&path, i, c.clone(), create) {
                Ok(d) => disks.push(d),
                Err(e) => {
                    drop(disks);
                    if create {
                        for i in 0..manifest.disks.len() {
                            for suffix in ["lock", "nand", "nand-wal", "nand-shm"] {
                                let _ =
                                    std::fs::remove_file(path.join(format!("ssd-{i}.{suffix}")));
                            }
                        }
                        let _ = std::fs::remove_dir(&path);
                    }
                    return Err(e);
                }
            }
        }
        if create {
            let file = path.join("project.json");
            let f = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&file)
                .map_err(err)?;
            serde_json::to_writer_pretty(&f, &manifest).map_err(err)?;
            f.sync_all().map_err(err)?;
            crate::write_project_marker(&path, "ssd")?;
            File::open(&path).map_err(err)?.sync_all().map_err(err)?;
        }
        *guard = Some(Project {
            path,
            manifest,
            disks,
        });
    }
    if cmd == "close" {
        if guard
            .as_ref()
            .is_some_and(|p| p.disks.iter().any(|d| d.status.lock().unwrap().connected))
        {
            return Err("Сначала отключите SSD".into());
        }
        *guard = None;
        return Ok(json!(true));
    }
    let p = guard.as_ref().ok_or("Нет открытого SSD-проекта")?;
    if cmd == "ssd_map" || cmd == "ssd_grid" {
        let (image, cfg, stats) = {
            let disk = p
                .disks
                .get(v["id"].as_u64().unwrap_or(0) as usize)
                .ok_or("Не найден SSD")?;
            let status = disk.status.lock().unwrap();
            (
                disk.image_path.clone(),
                status.config.clone(),
                status.stats.clone(),
            )
        };
        drop(guard);
        if cmd == "ssd_grid" {
            return Ssd::render_grid(
                image,
                cfg,
                stats,
                v["first"].as_u64().unwrap_or(0),
                v["count"].as_u64().unwrap_or(16384),
            );
        }
        return Ssd::render_map(
            image,
            cfg,
            stats,
            v["first"].as_u64().unwrap_or(0),
            v["count"].as_u64().unwrap_or(16384),
            v["pages"].as_bool().unwrap_or(true),
            v["overview"].as_bool().unwrap_or(false),
        );
    }
    if cmd == "ssd_configure" {
        let cfg: Config = serde_json::from_value(v["config"].clone()).map_err(err)?;
        let disk = p
            .disks
            .get(v["id"].as_u64().unwrap_or(0) as usize)
            .ok_or("Не найден SSD")?
            .clone();
        drop(guard);
        disk.configure(cfg)?;
        return Ok(json!(true));
    }
    match cmd{
  "create_ssd"|"open_ssd"|"snapshot"=>Ok(json!({"kind":"ssd","path":p.path,"manifest":p.manifest,"disks":p.disks.iter().map(|d|d.snapshot()).collect::<Vec<_>>(),"fsAvailable":false})),
  "flush"=>{for d in &p.disks{d.execute(3,0,0,None)?;}Ok(json!(true))},
  "virgin"=>Ok(json!(p.disks.iter().all(|d|d.virgin()))),
  "ssd_map"=>p.disks.get(v["id"].as_u64().unwrap_or(0)as usize).ok_or("Не найден SSD")?.map(v["first"].as_u64().unwrap_or(0),v["count"].as_u64().unwrap_or(512),v["pages"].as_bool().unwrap_or(false)),
  "ssd_configure"=>{let cfg:Config=serde_json::from_value(v["config"].clone()).map_err(err)?;p.disks.get(v["id"].as_u64().unwrap_or(0)as usize).ok_or("Не найден SSD")?.configure(cfg)?;Ok(json!(true))},
  "analyze"=>Err("Карта ext4 для SSD пока не реализована; карта NAND показывает отдельное физическое размещение".into()),
  _=>Err("Эта команда относится к HDD; для SSD используйте раздел NAND".into())
 }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn directory(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "msl05-ssd-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&p).unwrap();
        p
    }
    fn tiny() -> Config {
        Config {
            capacity: 1048576,
            page: 4096,
            pages_per_block: 4,
            blocks: 72,
            read_us: 1.,
            program_us: 1.,
            erase_us: 10.,
            command_us: 1.,
            ..Config::default()
        }
    }
    #[test]
    #[ignore = "requires qemu-io"]
    fn rootless_qemu() {
        let path = directory("qemu");
        let d = Ssd::open(&path, 0, tiny(), true).unwrap();
        let socket = d.socket.with_extension("nbd");
        let status = std::process::Command::new("qemu-io")
            .args(["-f", "raw", "-c", "write -P 90 0 4096", "-c", "flush",
                   "-c", "read -P 90 0 4096"])
            .arg(format!("nbd+unix:///?socket={}", socket.display()))
            .status().unwrap();
        assert!(status.success());
        assert_eq!(d.execute(0, 0, 4096, None).unwrap(), vec![90; 4096]);
        drop(d);
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn persistent_out_of_place_ftl_trim_and_failure_atomicity() {
        let path = directory("ftl");
        let cfg = tiny();
        let d = Ssd::open(&path, 0, cfg.clone(), true).unwrap();
        d.execute(1, 0, 4096, Some(vec![19; 4096])).unwrap();
        let first = d.map(0, 300, true).unwrap();
        assert_eq!(
            first["cells"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| c["state"] == "valid")
                .count(),
            1
        );
        d.execute(1, 512, 512, Some(vec![37; 512])).unwrap();
        let mut expected = vec![19; 4096];
        expected[512..1024].fill(37);
        assert_eq!(d.execute(0, 0, 4096, None).unwrap(), expected);
        let pages = d.map(0, 300, true).unwrap();
        assert!(pages["cells"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["state"] == "stale"));
        d.execute(4, 1024, 512, None).unwrap();
        expected[1024..1536].fill(0);
        assert_eq!(d.execute(0, 0, 4096, None).unwrap(), expected);
        // The data and FTL must roll back together if metadata persistence fails.
        d.core.lock().unwrap().db.execute_batch("CREATE TRIGGER force_failure BEFORE UPDATE ON meta BEGIN SELECT RAISE(ABORT,'injected metadata failure'); END;").unwrap();
        assert!(d.execute(1, 0, 4096, Some(vec![88; 4096])).is_err());
        assert_eq!(d.execute(0, 0, 4096, None).unwrap(), expected);
        d.core
            .lock()
            .unwrap()
            .db
            .execute_batch("DROP TRIGGER force_failure;")
            .unwrap();
        d.execute(3, 0, 0, None).unwrap();
        drop(d);
        let d = Ssd::open(&path, 0, cfg, false).unwrap();
        assert_eq!(d.execute(0, 0, 4096, None).unwrap(), expected);
        d.execute(4, 0, 4096, None).unwrap();
        assert_eq!(d.execute(0, 0, 4096, None).unwrap(), vec![0; 4096]);
        assert_eq!(d.snapshot()["stats"]["live_pages"], 0);
        d.execute(3, 0, 0, None).unwrap();
        drop(d);
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn garbage_collection_preserves_data_and_wears_physical_blocks() {
        let path = directory("gc");
        let mut cfg = tiny();
        cfg.blocks = 66;
        cfg.wear_enabled = true;
        cfg.pe_limit = 20;
        cfg.wear_spread = 0;
        let d = Ssd::open(&path, 0, cfg.clone(), true).unwrap();
        d.execute(1, 0, 1048576, Some(vec![3; 1048576])).unwrap();
        let mut last = vec![3; 16384];
        for n in 0..12u8 {
            last.fill(n);
            d.execute(1, 0, last.len(), Some(last.clone())).unwrap();
        }
        assert_eq!(d.execute(0, 0, last.len(), None).unwrap(), last);
        assert_eq!(d.execute(0, 16384, 4096, None).unwrap(), vec![3; 4096]);
        let s = d.snapshot();
        assert!(s["stats"]["erase_count"].as_u64().unwrap() > 0);
        assert!(s["stats"]["gc_moved"].as_u64().unwrap() > 0);
        assert!(s["waf"].as_f64().unwrap() > 1.);
        // Erase a worn candidate: valid pages move before it is retired.
        {
            let mut c = d.core.lock().unwrap();
            c.db.execute("UPDATE blocks SET cycles=19 WHERE used>live AND bad=0", [])
                .unwrap();
            assert!(d.gc(&mut c).unwrap());
        }
        assert!(d.snapshot()["stats"]["bad_blocks"].as_u64().unwrap() > 0);
        assert_eq!(d.execute(0, 0, last.len(), None).unwrap(), last);
        d.execute(3, 0, 0, None).unwrap();
        drop(d);
        let d = Ssd::open(&path, 0, cfg, false).unwrap();
        assert_eq!(d.execute(0, 0, last.len(), None).unwrap(), last);
        assert!(d.snapshot()["stats"]["bad_blocks"].as_u64().unwrap() > 0);
        drop(d);
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn channels_and_thermal_throttling_change_actual_schedule() {
        let mut cfg = tiny();
        cfg.channels = 4;
        let stats = Stats::default();
        let mut p = Schedule::new(0., &cfg, &stats);
        for block in 0..4 {
            p.nand(block * cfg.pages_per_block as u64, None, "write", 1000., 0.);
        }
        let parallel = p.finish - p.start;
        assert!(p
            .events
            .iter()
            .all(|e| (e.start - cfg.command_us / 1e6).abs() < 1e-10));
        cfg.channels = 1;
        let mut single = Schedule::new(0., &cfg, &stats);
        for block in 0..4 {
            single.nand(block * cfg.pages_per_block as u64, None, "write", 1000., 0.);
        }
        assert!(single.finish > parallel * 3.9);
        let mut hot = stats;
        hot.controller_temp = cfg.throttle_end + 5.;
        let mut p = Schedule::new(0., &cfg, &hot);
        p.nand(0, None, "write", 1000., 0.);
        let mut cold = Schedule::new(0., &cfg, &Stats::default());
        cold.nand(0, None, "write", 1000., 0.);
        assert!(p.finish > cold.finish * 9.);
        let path = directory("physics");
        cfg.program_us = 100000.;
        let d = Ssd::open(&path, 0, cfg, true).unwrap();
        let other = d.clone();
        let t =
            std::thread::spawn(move || other.execute(1, 0, 4096, Some(vec![41; 4096])).unwrap());
        let until = Instant::now() + Duration::from_secs(1);
        while d.status.lock().unwrap().events.is_empty() {
            assert!(Instant::now() < until);
            std::thread::yield_now();
        }
        let map_started = Instant::now();
        let during = d.map_view(0, 16384, true, true).unwrap();
        assert!(
            map_started.elapsed() < Duration::from_millis(80),
            "map must not wait for NAND programming"
        );
        assert_eq!(
            during["valid_pages"], 0,
            "no visible data before NAND completion"
        );
        let db = Connection::open(path.join("ssd-0.nand")).unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM mapping", [], |r| r.get::<_, u64>(0))
                .unwrap(),
            0,
            "No persistent page/FTL before NAND program completion"
        );
        t.join().unwrap();
        assert_eq!(d.execute(0, 0, 4096, None).unwrap(), vec![41; 4096]);
        drop(db);
        drop(d);
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn package_heat_follows_operations_persists_and_throttles() {
        let path = directory("package-thermal");
        let mut cfg = tiny();
        cfg.channels = 2;
        cfg.chips_per_channel = 2;
        cfg.heat_capacity = 0.1;
        cfg.profile_name = "thermal-test".into();
        let d = Ssd::open(&path, 0, cfg.clone(), true).unwrap();
        {
            let mut c = d.core.lock().unwrap();
            let mut plan = Schedule::new(d.origin.elapsed().as_secs_f64(), &cfg, &c.stats);
            plan.nand(0, None, "write", 100000., 0.);
            d.physical(&mut c, &plan, true);
            assert_eq!(c.stats.package_temps.len(), 4);
            assert!(c.stats.package_temps[0] > c.stats.package_temps[1] + 1.);
            assert_eq!(c.stats.package_temps[1], c.stats.package_temps[3]);
            c.stats.package_temps[0] = cfg.throttle_end + 5.;
            let mut hot = Schedule::new(0., &cfg, &c.stats);
            hot.nand(0, None, "read", 1000., 0.);
            let mut cold = Schedule::new(0., &cfg, &Stats::default());
            cold.nand(0, None, "read", 1000., 0.);
            assert!(hot.finish > cold.finish * 9.);
            c.stats.last_wall = wall() - 100000.;
            assert_eq!(
                d.schedule(&cfg, &c.stats).slow,
                1.,
                "idle cooling must remove obsolete throttling"
            );
            c.stats.last_wall = wall();
            d.publish(&c);
        }
        d.execute(3, 0, 0, None).unwrap();
        drop(d);
        let d = Ssd::open(&path, 0, cfg.clone(), false).unwrap();
        let s = d.snapshot();
        assert_eq!(s["config"]["profile_name"], "thermal-test");
        assert_eq!(s["stats"]["package_temps"].as_array().unwrap().len(), 4);
        assert!(
            s["stats"]["package_temps"][0].as_f64().unwrap()
                > s["stats"]["package_temps"][1].as_f64().unwrap()
        );
        assert!(d.map(0, 1, false).unwrap()["cells"][0]["temperature"]
            .as_f64()
            .unwrap()
            .is_finite());
        let mut stats = Stats::default();
        cfg.channels = 4096;
        cfg.chips_per_channel = 1024;
        thermal_idle(&mut stats, &cfg, 100.);
        assert_eq!(stats.package_temps.len(), 256);
        assert!(package_node(&cfg, u64::MAX) < 256);
        // Old metadata without package temperatures retains its aggregate state.
        let mut old = serde_json::to_value(Stats::default()).unwrap();
        old.as_object_mut().unwrap().remove("package_temps");
        let mut legacy: Stats = serde_json::from_value(old).unwrap();
        legacy.nand_temp = 60.;
        thermal_idle(&mut legacy, &cfg, 0.);
        assert!(legacy.package_temps.iter().all(|t| (*t - 60.).abs() < 1e-9));
        drop(d);
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn compact_grid_matches_individual_pages_and_bounds_payload() {
        let path = directory("compact-grid");
        let cfg = tiny();
        let d = Ssd::open(&path, 0, cfg.clone(), true).unwrap();
        d.execute(1, 0, 4096, Some(vec![8; 4096])).unwrap();
        d.execute(1, 0, 4096, Some(vec![9; 4096])).unwrap();
        {
            let c = d.core.lock().unwrap();
            c.db.execute(
                "INSERT INTO blocks(id,used,live,cycles,bad) VALUES(2,0,0,5,1)",
                [],
            )
            .unwrap();
        }
        let stats = d.status.lock().unwrap().stats.clone();
        let compact =
            Ssd::render_grid(d.image_path.clone(), cfg.clone(), stats.clone(), 0, 524288).unwrap();
        let detailed = d.map_view(0, 16384, true, true).unwrap();
        let encoded = compact["states"].as_str().unwrap().as_bytes();
        assert_eq!(encoded.len(), cfg.physical_pages() as usize);
        for (i, cell) in detailed["cells"].as_array().unwrap().iter().enumerate() {
            let state = match cell["state"].as_str().unwrap() {
                "free" => b'0',
                "valid" => b'1',
                "stale" => b'2',
                "bad" => b'3',
                _ => panic!("not a page"),
            };
            assert_eq!(encoded[i], state, "physical page {i}");
        }
        let cross =
            Ssd::render_grid(d.image_path.clone(), cfg.clone(), stats.clone(), 3, 7).unwrap();
        assert_eq!(
            cross["states"].as_str().unwrap().as_bytes(),
            &encoded[3..10]
        );
        drop(d);
        std::fs::remove_dir_all(&path).unwrap();
        let mut huge = Config::default();
        huge.capacity = 1u64 << 40;
        huge.blocks = huge.logical_pages().div_ceil(huge.pages_per_block as u64) + 100;
        std::fs::create_dir(&path).unwrap();
        let d = Ssd::open(&path, 0, huge.clone(), true).unwrap();
        let stats = d.status.lock().unwrap().stats.clone();
        let full =
            Ssd::render_grid(d.image_path.clone(), huge.clone(), stats.clone(), 0, 524288).unwrap();
        assert_eq!(full["states"].as_str().unwrap().len(), 524288);
        assert!(
            full.to_string().len() < 2 * 1048576,
            "compact viewport must stay bounded"
        );
        let last = Ssd::render_grid(
            d.image_path.clone(),
            huge.clone(),
            stats,
            huge.physical_pages() + 1,
            524288,
        )
        .unwrap();
        assert_eq!(last["first"], huge.physical_pages() - 1);
        assert_eq!(last["states"], "0");
        drop(d);
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn visualization_reports_current_nand_instead_of_future_tail() {
        let path = directory("visual-events");
        let d = Ssd::open(&path, 0, tiny(), true).unwrap();
        let now = d.origin.elapsed().as_secs_f64();
        {
            let mut status = d.status.lock().unwrap();
            status.events.push_back(Event {
                channel: 0,
                phys: 0,
                lpn: Some(0),
                operation: "write".into(),
                start: now,
                end: now + 1.,
            });
            for i in 1..300 {
                status.events.push_back(Event {
                    channel: 0,
                    phys: i,
                    lpn: Some(i),
                    operation: "write".into(),
                    start: now + 20.,
                    end: now + 21.,
                });
            }
        }
        let snap = d.snapshot();
        let events = snap["events"].as_array().unwrap();
        assert_eq!(
            events.len(),
            1,
            "future NAND operations must not displace the active operation"
        );
        assert_eq!(events[0]["phys"], 0);
        drop(d);
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn full_map_preserves_page_counts_ranges_and_mixed_blocks() {
        let path = directory("overview");
        let cfg = tiny();
        let d = Ssd::open(&path, 0, cfg.clone(), true).unwrap();
        d.execute(1, 0, 4096, Some(vec![7; 4096])).unwrap();
        d.execute(1, 0, 4096, Some(vec![8; 4096])).unwrap();
        {
            let c = d.core.lock().unwrap();
            c.db.execute(
                "INSERT INTO blocks(id,used,live,cycles,bad) VALUES(?1,0,0,5,1)",
                [cfg.blocks - 1],
            )
            .unwrap();
        }
        for pages in [false, true] {
            for budget in [1, 7, 128, 16384] {
                let map = d.map_view(0, budget, pages, true).unwrap();
                let rows = map["cells"].as_array().unwrap();
                assert!(rows.len() <= budget as usize);
                let mut end = 0;
                let mut sums = [0u64; 4];
                for row in rows {
                    assert_eq!(row["index"].as_u64().unwrap(), end, "no missing addresses");
                    end = row["end"].as_u64().unwrap();
                    let mut total = 0;
                    for (i, key) in ["valid_pages", "stale_pages", "free_pages", "bad_pages"]
                        .iter()
                        .enumerate()
                    {
                        let value = row[key].as_u64().unwrap();
                        sums[i] += value;
                        total += value;
                    }
                    assert_eq!(total, row["total_pages"].as_u64().unwrap());
                }
                assert_eq!(
                    end,
                    if pages {
                        cfg.physical_pages()
                    } else {
                        cfg.blocks
                    }
                );
                assert_eq!(sums[0], 1);
                assert_eq!(sums[1], 1);
                assert_eq!(sums[3], cfg.pages_per_block as u64);
                assert_eq!(sums.iter().sum::<u64>(), cfg.physical_pages());
            }
        }
        let blocks = d.map_view(0, 16384, false, true).unwrap();
        assert_eq!(
            blocks["cells"][0]["state"], "mixed",
            "one stale page must not mark a whole block stale"
        );
        let page = d.map(cfg.physical_pages() + 99, 999, true).unwrap();
        assert_eq!(page["count"], 1);
        assert_eq!(page["cells"][0]["state"], "bad");
        assert_eq!(d.execute(0, 0, 4096, None).unwrap(), vec![8; 4096]);
        drop(d);
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn large_nand_is_sparse_and_exclusive() {
        let path = directory("sparse");
        let mut cfg = Config::default();
        cfg.capacity = 1024u64.pow(4);
        cfg.blocks = (cfg.logical_pages().div_ceil(cfg.pages_per_block as u64) * 5 / 4) + 2;
        let d = Ssd::open(&path, 0, cfg.clone(), true).unwrap();
        assert!(std::fs::metadata(path.join("ssd-0.nand")).unwrap().len() < 1048576);
        assert!(Ssd::open(&path, 0, cfg, false).is_err());
        let last_page = d.status.lock().unwrap().config.physical_pages() - 1;
        let map = d.map(last_page, 1, true).unwrap();
        assert_eq!(map["cells"][0]["state"], "free");
        drop(d);
        std::fs::remove_dir_all(path).unwrap();
    }
}
