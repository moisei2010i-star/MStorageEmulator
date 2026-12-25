mod diagnostics;
pub mod block;
mod disk;
pub mod ext4;
pub mod fsmap;
mod health;
mod model;
mod presets;
mod sectors;
pub mod ssd;
pub use disk::Disk;
/// mdadm metadata 1.2: (4096 - 256) / sizeof(u16).
pub const MAX_DISKS: usize = 1920;
pub use model::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    ffi::{CStr, CString},
    os::raw::c_char,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock, RwLock, Weak},
};
/// Reserved topology identifiers. Only Single and Raid0 are executable today.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum RaidLevel {
    Single,
    Raid0,
    Raid1,
    Raid5,
    Raid6,
    Raid10,
}
impl RaidLevel {
    pub fn supported(self) -> bool {
        matches!(self, Self::Single | Self::Raid0)
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Manifest {
    pub version: u32,
    pub name: String,
    pub disks: Vec<Config>,
    pub raid: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raid_level: Option<RaidLevel>,
    pub stripe: u32,
}
pub struct Project {
    pub path: PathBuf,
    pub manifest: Manifest,
    pub disks: Vec<Arc<Disk>>,
    pub allocation: Option<Vec<Vec<u8>>>,
    pub fs_revision: u64,
    pub fs_used: Vec<u64>,
}
// Roll back only files inside the new directory owned by this creation attempt.
// Never recursively delete a supplied/existing project directory.
struct CreationGuard {
    path: PathBuf,
    count: usize,
    committed: bool,
}
impl Drop for CreationGuard {
    fn drop(&mut self) {
        if !self.committed {
            for i in 0..self.count {
                for ext in ["img", "map", "health"] {
                    let _ = std::fs::remove_file(self.path.join(format!("disk-{i}.{ext}")));
                }
            }
            for name in [
                "project.json.tmp",
                "project.json",
                "msl05.json",
                ".msl05-marker.tmp",
            ] {
                let _ = std::fs::remove_file(self.path.join(name));
            }
            let _ = std::fs::remove_dir(&self.path);
        }
    }
}
impl Manifest {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("Неподдерживаемая версия проекта".into());
        }
        if self.disks.is_empty() || self.disks.len() > MAX_DISKS {
            return Err(format!(
                "Выберите от 1 до {MAX_DISKS} дисков (предел метаданных mdadm 1.2)"
            ));
        }
        if let Some(level) = self.raid_level {
            if !level.supported() {
                return Err(format!("Уровень {level:?} зарезервирован для будущей реализации. Сейчас доступны одиночные HDD и RAID0."));
            }
            if (level == RaidLevel::Raid0) != self.raid {
                return Err("Противоречивые параметры уровня RAID в проекте".into());
            }
        }
        if self.raid && self.disks.len() < 2 {
            return Err("Для RAID 0 нужно минимум два HDD".into());
        }
        if ![4, 8, 16, 32, 64, 128, 256, 512, 1024].contains(&self.stripe) {
            return Err("Недопустимый размер полосы RAID (KiB)".into());
        }
        for (i, c) in self.disks.iter().enumerate() {
            Geometry::new(c).map_err(|e| format!("HDD {}: {e}", i + 1))?;
        }
        Ok(())
    }
}
impl Project {
    pub fn create(path: PathBuf, m: Manifest) -> Result<Self, String> {
        m.validate()?;
        reserve_resources(&m)?;
        std::fs::create_dir(&path)
            .map_err(|e| format!("Не удалось создать новую папку {}: {e}", path.display()))?;
        let mut creation = CreationGuard {
            path: path.clone(),
            count: m.disks.len(),
            committed: false,
        };
        let mut disks = vec![];
        for (i, c) in m.disks.iter().enumerate() {
            disks.push(Disk::open(&path, i, c.clone(), true)?)
        }
        let p = Self {
            path,
            manifest: m,
            disks,
            allocation: None,
            fs_revision: 0,
            fs_used: vec![],
        };
        p.save()?;
        write_project_marker(&p.path, "hdd")?;
        creation.committed = true;
        Ok(p)
    }
    pub fn open(path: PathBuf) -> Result<Self, String> {
        crate::check_project_05(&path, "hdd")?;
        let m: Manifest =
            serde_json::from_slice(&std::fs::read(path.join("project.json")).map_err(|e| {
                format!(
                    "Не удалось прочитать {}: {e}",
                    path.join("project.json").display()
                )
            })?)
            .map_err(|e| format!("Некорректный файл project.json: {e}"))?;
        m.validate()?;
        reserve_resources(&m)?;
        let mut disks = vec![];
        for (i, c) in m.disks.iter().enumerate() {
            disks.push(Disk::open(&path, i, c.clone(), false)?)
        }
        Ok(Self {
            path,
            manifest: m,
            disks,
            allocation: None,
            fs_revision: 0,
            fs_used: vec![],
        })
    }
    pub fn save(&self) -> Result<(), String> {
        use std::io::Write;
        let data = serde_json::to_vec_pretty(&self.manifest).unwrap();
        let temp = self.path.join("project.json.tmp");
        let mut f = std::fs::File::create(&temp).map_err(|e| e.to_string())?;
        f.write_all(&data).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        std::fs::rename(temp, self.path.join("project.json")).map_err(|e| e.to_string())?;
        std::fs::File::open(&self.path)
            .and_then(|f| f.sync_all())
            .map_err(|e| e.to_string())
    }
}
fn reserve_resources(m: &Manifest) -> Result<(), String> {
    // Keep space for the GUI, filesystem scan, queues and OS; sparse images are not RAM.
    let estimated: u64 = m
        .disks
        .iter()
        .map(|c| c.capacity / c.sector / 8 * 2 + c.cache as u64 + 1024 * 1024)
        .sum();
    let available = std::fs::read_to_string("/proc/meminfo").ok().and_then(|s| {
        s.lines()
            .find(|l| l.starts_with("MemAvailable:"))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<u64>().ok())
    });
    if available.is_some_and(|kb| estimated > kb * 1024 / 2) {
        return Err(format!(
            "Для проекта требуется около {} MiB памяти. Уменьшите число HDD, ёмкость или кэш.",
            estimated / 1048576
        ));
    }
    let needed = (m.disks.len() * 5 + 256) as libc::rlim_t;
    unsafe {
        let mut limit: libc::rlimit = std::mem::zeroed();
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) == 0 && limit.rlim_cur < needed {
            limit.rlim_cur = needed.min(limit.rlim_max);
            if limit.rlim_cur < needed || libc::setrlimit(libc::RLIMIT_NOFILE, &limit) != 0 {
                return Err(format!(
                    "Недостаточен лимит открытых файлов: требуется {needed}. Увеличьте ulimit -n."
                ));
            }
        }
    }
    Ok(())
}
/// Popcount whole words; only the two sector-range edges require individual bits.
pub(crate) fn count_set_bits(bits: &[u8], mut start: u64, end: u64) -> u64 {
    let mut total = 0;
    while start < end && start % 8 != 0 {
        total += ((bits[(start / 8) as usize] >> (start % 8)) & 1) as u64;
        start += 1;
    }
    if start == end {
        return total;
    }
    let mut chunks = bits[(start / 8) as usize..(end / 8) as usize].chunks_exact(8);
    for word in &mut chunks {
        total += u64::from_ne_bytes(word.try_into().unwrap()).count_ones() as u64;
    }
    total += chunks
        .remainder()
        .iter()
        .map(|b| b.count_ones() as u64)
        .sum::<u64>();
    for l in end / 8 * 8..end {
        total += ((bits[(l / 8) as usize] >> (l % 8)) & 1) as u64;
    }
    total
}
static VISUAL_DISKS: OnceLock<RwLock<Vec<Weak<Disk>>>> = OnceLock::new();
static PROJECT: OnceLock<Mutex<Option<Project>>> = OnceLock::new();
fn handle(v: Value) -> Result<Value, String> {
    let project = PROJECT.get_or_init(|| Mutex::new(None));
    let mut guard = if v["nonblocking"].as_bool().unwrap_or(false) {
        project.try_lock().map_err(|_| "Движок занят")?
    } else {
        project.lock().unwrap()
    };
    let cmd = v["cmd"].as_str().unwrap_or("");
    if cmd == "close" {
        if let Some(p) = guard.as_ref() {
            if p.disks.iter().any(|d| d.state.lock().unwrap().connected) {
                return Err("Сначала безопасно отключите виртуальные устройства".into());
            }
            p.save()?;
        }
        *guard = None;
        VISUAL_DISKS
            .get_or_init(|| RwLock::new(vec![]))
            .write()
            .unwrap()
            .clear();
        return Ok(json!(true));
    }
    if cmd == "presets" {
        return Ok(presets::list());
    }
    if cmd == "limits" {
        return Ok(json!({"maxDisks":MAX_DISKS}));
    }
    if cmd == "validate" {
        let c: Config = serde_json::from_value(v["config"].clone())
            .map_err(|e| format!("Некорректные значения параметров: {e}"))?;
        let g = Geometry::new(&c)?;
        return Ok(
            json!({"tracks":g.starts.len(),"sectors":g.sectors,"estimates":presets::estimates(&c,&g)}),
        );
    }
    if cmd == "defaults" {
        return Ok(json!(Config::default()));
    }
    if cmd == "create" || cmd == "open" {
        if guard
            .as_ref()
            .is_some_and(|p| p.disks.iter().any(|d| d.state.lock().unwrap().connected))
        {
            return Err("Сначала безопасно отключите виртуальные устройства".into());
        }
        let path = PathBuf::from(v["path"].as_str().ok_or("Не указан путь проекта")?);
        let p = if cmd == "create" {
            let m: Manifest =
                serde_json::from_value(v["manifest"].clone()).map_err(|e| e.to_string())?;
            Project::create(path, m)?
        } else {
            Project::open(path)?
        };
        *VISUAL_DISKS
            .get_or_init(|| RwLock::new(vec![]))
            .write()
            .unwrap() = p.disks.iter().map(Arc::downgrade).collect();
        *guard = Some(p);
    }
    if cmd == "analyze" {
        let p = guard.as_ref().ok_or("Сначала откройте проект")?;
        let disks = p.disks.clone();
        let configs = p.manifest.disks.clone();
        let raid = p.manifest.raid;
        drop(guard);
        let maps = if v["mount"].as_str().is_some_and(|s| !s.is_empty()) {
            fsmap::capture(&disks, &configs, &v)?
        } else {
            if raid || disks.len() != 1 {
                return Err("Подключите ext4 для обновления карты RAID".into());
            }
            if disks[0].state.lock().unwrap().connected {
                return Err("Неизвестная точка монтирования ext4".into());
            }
            vec![ext4::allocation(
                &disks[0].image,
                configs[0].capacity,
                configs[0].sector,
            )?]
        };
        let mut guard = PROJECT.get().unwrap().lock().unwrap();
        let p = guard.as_mut().ok_or("Проект закрыт во время анализа")?;
        if !Arc::ptr_eq(&p.disks[0], &disks[0]) {
            return Err("Проект изменился во время анализа".into());
        }
        p.fs_used = maps
            .iter()
            .zip(&configs)
            .map(|(bits, c)| bits.iter().map(|b| b.count_ones() as u64).sum::<u64>() * c.sector)
            .collect();
        if p.allocation.as_ref() != Some(&maps) {
            p.fs_revision += 1;
        }
        p.allocation = Some(maps);
        return Ok(json!({"revision":p.fs_revision,"used":p.fs_used}));
    }
    let p = guard.as_mut().ok_or("Сначала откройте проект")?;

    match cmd {
        "virgin" => Ok(json!(p.disks.iter().all(|d| d
            .bits
            .lock()
            .unwrap()
            .iter()
            .all(|b| *b == 0)))),
        "create" | "open" | "snapshot" => Ok(
            json!({"path":p.path,"fsAvailable":p.allocation.is_some(),"fsRevision":p.fs_revision,"manifest":p.manifest,"disks":p.disks.iter().enumerate().map(|(i,d)|{let mut state=d.snapshot();state["fsRevision"]=json!(p.fs_revision);state["allocatedBytes"]=json!(p.fs_used.get(i));state}).collect::<Vec<_>>()}),
        ),
        "configure" => {
            let ids = v["ids"].as_array().ok_or("Не выбраны HDD")?;
            let mut changes = vec![];
            for id in ids {
                let i = id.as_u64().ok_or("Некорректный номер HDD")? as usize;
                let d = p.disks.get(i).ok_or("Некорректный номер HDD")?;
                let mut c = d.state.lock().unwrap().config.clone();
                let mut j = serde_json::to_value(&c).unwrap();
                for (k, val) in v["values"].as_object().ok_or("Не указаны параметры")?
                {
                    if ![
                        "rpm",
                        "motor_accel",
                        "motor_brake",
                        "speed",
                        "accel",
                        "brake",
                        "settle",
                        "head_rate",
                        "heads",
                        "wear_enabled",
                        "wear_limit",
                        "wear_spread",
                        "weak_start",
                        "weak_retries",
                    ]
                    .contains(&k.as_str())
                    {
                        return Err("Геометрия записанного HDD неизменна. Создайте новый HDD с нужной геометрией".into());
                    }
                    j[k] = val.clone()
                }
                c = serde_json::from_value(j).map_err(|e| e.to_string())?;
                Geometry::new(&c)?;
                if c.wear_enabled {
                    d.health.lock().unwrap().ensure()?;
                }
                changes.push((i, c));
            }
            let previous = p.manifest.clone();
            for (i, c) in &changes {
                p.manifest.disks[*i] = c.clone();
            }
            if let Err(e) = p.save() {
                p.manifest = previous;
                return Err(e);
            }
            for (i, c) in changes {
                p.disks[i].configure(c);
            }
            Ok(json!(true))
        }
        "health_mark" => {
            let ids = v["ids"].as_array().ok_or("Выберите HDD")?;
            let first = v["first"].as_u64().ok_or("Введите LBA начала")?;
            let count = v["count"].as_u64().ok_or("Введите число секторов")?;
            let damage = v["damage"].as_u64().ok_or("Введите степень повреждения")?;
            if damage == 0 || damage > 100 || count == 0 || count > 1_000_000 || ids.is_empty() {
                return Err("Повреждение:1–100%, диапазон1–1000000секторов, выберите HDD".into());
            }
            for id in ids {
                let d = p
                    .disks
                    .get(id.as_u64().ok_or("Неверный номер HDD")? as usize)
                    .ok_or("Неверный номер HDD")?;
                if first >= d.geometry.sectors || count > d.geometry.sectors - first {
                    return Err("Диапазон повреждения выходит за границы HDD".into());
                }
            }
            for id in ids {
                let d = &p.disks[id.as_u64().unwrap() as usize];
                d.health
                    .lock()
                    .unwrap()
                    .inject(first, count, damage as u8, &d.geometry)?;
                d.invalidate_cache(first, count);
            }
            Ok(json!({"disks":ids.len(),"first":first,"count":count,"damage":damage}))
        }
        "health_map" => {
            let d = p
                .disks
                .get(v["id"].as_u64().unwrap_or(0) as usize)
                .ok_or("Неверный номер HDD")?;
            let g = &d.geometry;
            let base_rows = crate::health::ROWS.min(g.counts.len());
            let rows = (v["maxRows"].as_u64().unwrap_or(48) as usize).clamp(1, base_rows);
            let cols = crate::health::COLS;
            let tiles = d.health.lock().unwrap().tiles();
            let bits = d.bits.lock().unwrap();
            let c = &p.manifest.disks[v["id"].as_u64().unwrap_or(0) as usize];
            let mut cells = vec![];
            for row in 0..rows {
                let t0 = row * g.counts.len() / rows;
                let t1 = (row + 1) * g.counts.len() / rows;
                let a = ((t0 + 1) * base_rows - 1) / g.counts.len();
                let b = (t1 * base_rows - 1) / g.counts.len();
                let mut values = vec![0.; cols];
                let mut health = vec![0.; cols];
                for col in 0..cols {
                    let (mut n, mut total) = (0, 0);
                    for t in t0..t1 {
                        let x = g.starts[t] + g.counts[t] * col as u64 / cols as u64;
                        let y = g.starts[t] + g.counts[t] * (col + 1) as u64 / cols as u64;
                        n += count_set_bits(&bits, x, y);
                        total += y - x;
                    }
                    values[col] = n as f64 / total.max(1) as f64;
                    health[col] =
                        (a..=b).map(|r| tiles[r * cols + col]).max().unwrap_or(0) as f64 / 100.;
                }
                cells.push(json!({"outer":g.radii[t0]+c.pitch/2.,"inner":g.radii[t1-1]-c.pitch/2.,"values":values,"health":health}));
            }
            Ok(json!(cells))
        }
        "sector_window" | "next_written" => {
            let id = v["id"].as_u64().unwrap_or(0) as usize;
            let disk = p.disks.get(id).ok_or("Некорректный номер HDD")?;
            if cmd == "next_written" {
                Ok(sectors::next_written(disk, v["from"].as_u64().unwrap_or(0)))
            } else {
                Ok(sectors::window(
                    disk,
                    p.allocation
                        .as_ref()
                        .and_then(|a| a.get(id))
                        .map(Vec::as_slice),
                    &v,
                ))
            }
        }
        "heat" => {
            let disk = p
                .disks
                .get(v["id"].as_u64().unwrap_or(0) as usize)
                .ok_or("Некорректный номер HDD")?;
            Ok(disk.heat(&v))
        }
        "map" => {
            let d = p
                .disks
                .get(v["id"].as_u64().unwrap_or(0) as usize)
                .ok_or("Некорректный номер HDD")?;
            let level = v["level"].as_u64().unwrap_or(0);
            let g = &d.geometry;
            let first = (v["firstTrack"].as_u64().unwrap_or(0) as usize).min(g.counts.len() - 1);
            let last = (v["lastTrack"].as_u64().unwrap_or(g.counts.len() as u64) as usize)
                .min(g.counts.len())
                .max(first + 1);
            let rows = if level > 0 {
                (last - first).min(512)
            } else {
                (last - first).min(v["maxRows"].as_u64().unwrap_or(48).clamp(1, 96) as usize)
            };
            let columns = if level > 1 { 0 } else { 96 };
            let written_bits = d.bits.lock().unwrap();
            let bits = if v["filesystem"].as_bool().unwrap_or(false) {
                p.allocation
                    .as_ref()
                    .ok_or("Сначала обновите карту занятости ext4")?
                    .get(v["id"].as_u64().unwrap_or(0) as usize)
                    .ok_or("Для этого HDD нет карты занятости")?
            } else {
                &*written_bits
            };
            let mut cells = vec![];
            for row in 0..rows {
                let t0 = first + row * (last - first) / rows;
                let t1 = first + (row + 1) * (last - first) / rows;
                let cols = if columns == 0 {
                    // Below pixel resolution, group sectors instead of allocating
                    // millions of invisible QML/JSON cells for a dense track.
                    (g.counts[t0] as usize)
                        .min(v["maxColumns"].as_u64().unwrap_or(4096).clamp(96, 4096) as usize)
                        .min(262144 / rows)
                } else {
                    columns
                };
                let mut values = vec![0.; cols];
                for (col, out) in values.iter_mut().enumerate() {
                    let (mut written, mut total) = (0u64, 0u64);
                    for t in t0..t1 {
                        let start = g.starts[t] + g.counts[t] * col as u64 / cols as u64;
                        let end = g.starts[t] + g.counts[t] * (col + 1) as u64 / cols as u64;
                        written += count_set_bits(bits, start, end);
                        total += end - start;
                    }
                    *out = written as f64 / total.max(1) as f64;
                }
                let c = &p.manifest.disks[v["id"].as_u64().unwrap_or(0) as usize];
                cells.push(json!({"outer":g.radii[t0]+c.pitch/2.,"inner":g.radii[t1-1]-c.pitch/2.,"values":values}));
            }
            Ok(json!(cells))
        }
        "hover" => {
            let d = p
                .disks
                .get(v["id"].as_u64().unwrap_or(0) as usize)
                .ok_or("Некорректный номер HDD")?;
            let r = v["radius"].as_f64().unwrap_or(0.);
            let a = v["angle"]
                .as_f64()
                .unwrap_or(0.)
                .rem_euclid(std::f64::consts::TAU);
            let g = &d.geometry;
            if r < g.radii[g.radii.len() - 1]
                - p.manifest.disks[v["id"].as_u64().unwrap_or(0) as usize].pitch / 2.
                || r > g.radii[0]
                    + p.manifest.disks[v["id"].as_u64().unwrap_or(0) as usize].pitch / 2.
            {
                return Ok(json!({"unaddressed":true}));
            }
            let t = g.radii.partition_point(|x| *x > r).min(g.radii.len() - 1);
            let t = if t > 0 && (g.radii[t - 1] - r).abs() < (g.radii[t] - r).abs() {
                t - 1
            } else {
                t
            };
            let sec =
                ((a / std::f64::consts::TAU * g.counts[t] as f64) as u64).min(g.counts[t] - 1);
            let lba = g.starts[t] + sec;
            let b = d.bits.lock().unwrap();
            let written = b[(lba / 8) as usize] & (1 << (lba % 8)) != 0;
            let s = d.state.lock().unwrap();
            let recent = s
                .recent
                .iter()
                .rev()
                .find(|event| lba >= event.lba && lba < event.lba + event.sectors)
                .map(|event| if event.write { "WRITE" } else { "READ" });
            Ok(
                json!({"lba":lba,"track":t,"sector":sec,"bytes":s.config.sector,"written":written,"allocated":p.allocation.as_ref().and_then(|maps|maps.get(v["id"].as_u64().unwrap_or(0)as usize)).map(|b|b[(lba/8)as usize]&(1<<(lba%8))!=0),"last":recent}),
            )
        }
        "flush" => {
            for d in &p.disks {
                d.submit(0, 0, None, true)?;
            }
            Ok(json!(true))
        }
        _ => Err("Неизвестная команда движка".into()),
    }
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct HeadVisual {
    pub radius: f64,
    pub station: f64,
    pub lba: u64,
    pub track: u64,
    pub sector_index: u64,
    pub track_sectors: u64,
    pub phase: u32,
    pub leds: u32,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct HeadsVisual {
    pub count: u32,
    pub reserved: u32,
    pub angle: f64,
    pub rpm: f64,
    pub heads: [HeadVisual; 8],
}
#[no_mangle]
pub unsafe extern "C" fn msl_heads(id: u32, out: *mut HeadsVisual) -> bool {
    if out.is_null() {
        return false;
    }
    let Some(registry) = VISUAL_DISKS.get() else {
        return false;
    };
    let Ok(registry) = registry.try_read() else {
        return false;
    };
    let Some(d) = registry.get(id as usize).and_then(Weak::upgrade) else {
        return false;
    };
    drop(registry);
    let Some(sample) = d.heads_visual(false) else {
        return false;
    };
    out.write(sample);
    true
}
/// Fast read-only render sample. No JSON, bitmap copies, sleeps or waiting locks.
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Visual {
    pub angle: f64,
    pub rpm: f64,
    pub radius: f64,
    pub lba: u64,
    pub track: u64,
    pub sector_index: u64,
    pub track_sectors: u64,
    pub phase: u32,
    pub leds: u32,
}
#[no_mangle]
pub unsafe extern "C" fn msl_visual(id: u32, out: *mut Visual) -> bool {
    if out.is_null() {
        return false;
    }
    let Some(registry) = VISUAL_DISKS.get() else {
        return false;
    };
    let Ok(registry) = registry.try_read() else {
        return false;
    };
    let Some(disk) = registry.get(id as usize).and_then(Weak::upgrade) else {
        return false;
    };
    drop(registry);
    let Some(sample) = disk.visual() else {
        return false;
    };
    out.write(sample);
    true
}
fn dispatch(v: Value) -> Result<Value, String> {
    let cmd = v["cmd"].as_str().unwrap_or("");
    if cmd == "ssd_defaults" {
        return ssd::command(v);
    }
    let opening_ssd = cmd == "create_ssd"
        || cmd == "open"
            && v["path"].as_str().is_some_and(|path| {
                std::fs::read(std::path::Path::new(path).join("msl05.json"))
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                    .is_some_and(|m| m["kind"] == "ssd")
            });
    if opening_ssd {
        if PROJECT.get().is_some_and(|p| {
            p.lock()
                .unwrap()
                .as_ref()
                .is_some_and(|p| p.disks.iter().any(|d| d.state.lock().unwrap().connected))
        }) {
            return Err("Сначала безопасно отключите HDD".into());
        }
        let is_open = cmd == "open";
        let mut request = v;
        if is_open {
            request["cmd"] = json!("open_ssd")
        }
        let result = ssd::command(request)?;
        handle(json!({"cmd":"close"}))?;
        return Ok(result);
    }
    if matches!(cmd, "create" | "open") {
        if ssd::connected() {
            return Err("Сначала безопасно отключите SSD".into());
        }
        let result = handle(v)?;
        if ssd::active() {
            ssd::command(json!({"cmd":"close"}))?;
        }
        return Ok(result);
    }
    if ssd::active() && !matches!(cmd, "defaults" | "presets" | "limits" | "validate") {
        return ssd::command(v);
    }
    handle(v)
}

#[no_mangle]
pub unsafe extern "C" fn msl_command(input: *const c_char) -> *mut c_char {
    let result = std::panic::catch_unwind(|| {
        let s = CStr::from_ptr(input).to_str().map_err(|e| e.to_string())?;
        let v = serde_json::from_str(s).map_err(|e| e.to_string())?;
        dispatch(v)
    });
    let out = match result {
        Ok(Ok(v)) => json!({"ok":true,"data":v}),
        Ok(Err(e)) => json!({"ok":false,"error":e}),
        Err(_) => {
            json!({"ok":false,"error":"Внутренняя ошибка движка. Перезапустите приложение после безопасного отключения"})
        }
    };
    CString::new(out.to_string()).unwrap().into_raw()
}
#[no_mangle]
pub unsafe extern "C" fn msl_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s))
    }
}

#[cfg(test)]
mod project_tests {
    use super::*;
    #[test]
    fn bitmap_aggregation_matches_each_sector() {
        let bits: Vec<u8> = (0..24).map(|i| (i * 73 + 31) as u8).collect();
        for start in 0..192 {
            for end in start..=192 {
                let expected = (start..end)
                    .map(|l| ((bits[(l / 8) as usize] >> (l % 8)) & 1) as u64)
                    .sum::<u64>();
                assert_eq!(
                    count_set_bits(&bits, start, end),
                    expected,
                    "{start}..{end}"
                );
            }
        }
    }
    #[test]
    fn manifest_limits_and_corrupt_parameters() {
        let mut m = Manifest {
            version: 1,
            name: "Limits".into(),
            disks: vec![
                Config {
                    capacity: 8 * 1048576,
                    ..Config::default()
                };
                MAX_DISKS
            ],
            raid: true,
            raid_level: None,
            stripe: 64,
        };
        assert!(m.validate().is_ok(), "metadata1.2 supports 1920 slots");
        for level in [
            RaidLevel::Raid1,
            RaidLevel::Raid5,
            RaidLevel::Raid6,
            RaidLevel::Raid10,
        ] {
            m.raid_level = Some(level);
            assert!(m.validate().is_err());
        }
        m.raid_level = Some(RaidLevel::Raid0);
        assert!(m.validate().is_ok());
        m.raid_level = None;

        m.disks.push(Config::default());
        assert!(m.validate().is_err());
        m.disks.truncate(1);
        assert!(m.validate().is_err(), "RAID needs two components");
        m.raid = false;
        m.disks[0].sector = 0;
        assert!(m.validate().is_err());
        m.disks[0].sector = 512;
        m.stripe = 7;
        assert!(m.validate().is_err());
    }
    #[test]
    fn switch_and_restore() {
        let root = std::env::temp_dir().join(format!("msl05-project-test-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let a = root.join("a");
        let b = root.join("b");
        let m = Manifest {
            version: 1,
            name: "Project switch test".into(),
            disks: vec![Config {
                capacity: 8 * 1024 * 1024,
                ..Config::default()
            }],
            raid: false,
            raid_level: None,
            stripe: 64,
        };
        handle(json!({"cmd":"create","path":a,"manifest":m})).unwrap();
        handle(json!({"cmd":"configure","ids":[0],"values":{"rpm":3600,"speed":800}})).unwrap();
        let moved = root.join("moved");
        std::fs::rename(&a, &moved).unwrap();
        assert!(handle(json!({"cmd":"configure","ids":[0],"values":{"rpm":1000}})).is_err());
        let after_failure = handle(json!({"cmd":"snapshot"})).unwrap();
        assert_eq!(after_failure["disks"][0]["config"]["rpm"], 3600.);
        assert_eq!(after_failure["manifest"]["disks"][0]["rpm"], 3600.);
        std::fs::rename(moved, &a).unwrap();
        handle(json!({"cmd":"create","path":b,"manifest":m})).unwrap();
        let snap = handle(json!({"cmd":"open","path":a})).unwrap();
        assert_eq!(snap["disks"][0]["config"]["rpm"], 3600.);
        assert_eq!(snap["disks"][0]["config"]["speed"], 800.);
        assert!(handle(json!({"cmd":"configure","ids":[0],"values":{"pitch":1.}})).is_err());
        assert_eq!(handle(json!({"cmd":"virgin"})).unwrap(), true);
        {
            let guard = PROJECT.get().unwrap().lock().unwrap();
            guard.as_ref().unwrap().disks[0]
                .submit(0, 512, Some(vec![77; 512]), false)
                .unwrap();
        }
        assert_eq!(handle(json!({"cmd":"virgin"})).unwrap(), false);
        // Render sampling must work while the project/map lock is held, and
        // must never wait for the mechanical controller's state lock.
        let mut visual = Visual::default();
        assert_eq!(std::mem::size_of::<Visual>(), 64);
        unsafe {
            assert!(!msl_visual(0, std::ptr::null_mut()));
        }
        {
            let guard = PROJECT.get().unwrap().lock().unwrap();
            let disk = &guard.as_ref().unwrap().disks[0];
            unsafe {
                assert!(msl_visual(0, &mut visual));
            }
            assert_eq!(visual.lba, 0);
            assert_eq!(visual.track, 0);
            assert!(visual.leds & 4 != 0);
            assert_eq!(visual.radius, disk.geometry.radii[0]);
            let c = disk.state.lock().unwrap().config.clone();
            let movement = Move::new(
                disk.geometry.radii[0],
                disk.geometry.radii.last().copied().unwrap(),
                &c,
            );
            let spin;
            {
                let mut state = disk.state.lock().unwrap();
                state.phase = "seek".into();
                state.movement = Some(movement.clone());
                spin = state.spin.clone();
                unsafe {
                    assert!(!msl_visual(0, &mut visual));
                }
            }
            let before = std::time::Instant::now();
            unsafe {
                assert!(msl_visual(0, &mut visual));
            }
            let after = std::time::Instant::now();
            let a = movement.at(before);
            let b = movement.at(after);
            assert!(visual.radius >= a.min(b) - 1e-12 && visual.radius <= a.max(b) + 1e-12);
            assert_eq!(visual.phase, 1);
            assert!(visual.leds & 8 != 0);
            let low = spin.at(before).0;
            let high = spin.at(after).0;
            assert!(
                (visual.angle - low).rem_euclid(std::f64::consts::TAU)
                    <= (high - low).rem_euclid(std::f64::consts::TAU) + 1e-10
            );
            {
                let mut state = disk.state.lock().unwrap();
                state.phase = "idle".into();
                state.movement = None;
            }
        }

        handle(json!({"cmd":"close"})).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}

pub fn check_project_05(path: &std::path::Path, kind: &str) -> Result<(), String> {
    let marker = path.join("msl05.json");
    let m=std::fs::symlink_metadata(&marker).map_err(|_| "Это не независимый проект 0.5. Проекты 0.1 нельзя открывать на запись; используйте отдельную согласованную копию и явный импорт (ещё не реализован).".to_string())?;
    if !m.is_file() || m.file_type().is_symlink() {
        return Err("Некорректный маркер проекта 0.5".into());
    }
    let v: serde_json::Value =
        serde_json::from_slice(&std::fs::read(marker).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    if v["format"] != 5 || v["kind"] != kind {
        return Err("Несовместимый формат проекта 0.5".into());
    }
    Ok(())
}

pub fn write_project_marker(path: &std::path::Path, kind: &str) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let temp = path.join(".msl05-marker.tmp");
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    file.write_all(json!({"format":5,"kind":kind}).to_string().as_bytes())
        .map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    std::fs::rename(&temp, path.join("msl05.json")).map_err(|e| e.to_string())?;
    std::fs::File::open(path)
        .and_then(|f| f.sync_all())
        .map_err(|e| e.to_string())
}
#[cfg(test)]
mod isolation_tests {
    #[test]
    fn old_projects_are_rejected_before_disk_access() {
        let path = std::env::temp_dir().join(format!("msl05-legacy-deny-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("project.json"), b"{\"version\":1}").unwrap();
        std::fs::write(path.join("disk-0.img"), b"do not change").unwrap();
        assert!(super::Project::open(path.clone()).is_err());
        assert_eq!(
            std::fs::read(path.join("disk-0.img")).unwrap(),
            b"do not change"
        );
        assert!(!path.join("msl05.json").exists());
        std::fs::remove_dir_all(path).unwrap();
    }
}
