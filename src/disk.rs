use crate::model::*;
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    f64::consts::TAU,
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{FileExt, OpenOptionsExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, SyncSender},
        Arc, Condvar, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
static SOCKET_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const ACCESS_HISTORY_LIMIT: usize = 8192;
const ACCESS_HISTORY_SECONDS: f64 = 30.;

#[derive(Clone)]
pub struct Access {
    pub head: usize,
    pub lba: u64,
    pub sectors: u64,
    pub write: bool,
    pub started: Instant,
    pub seconds: f64,
}

impl Access {
    pub(crate) fn visible_sectors(&self, now: Instant, lifetime: f64) -> (u64, u64) {
        let elapsed = now.saturating_duration_since(self.started).as_secs_f64();
        if self.seconds <= 0. {
            return (0, 0);
        }
        let completed = (elapsed / self.seconds * self.sectors as f64)
            .floor()
            .clamp(0., self.sectors as f64) as u64;
        let expired = ((elapsed - lifetime).max(0.) / self.seconds * self.sectors as f64)
            .floor()
            .clamp(0., completed as f64) as u64;
        (expired, completed)
    }

    fn sector_time(&self, completed: u64) -> Instant {
        self.started
            + Duration::from_secs_f64(self.seconds * completed as f64 / self.sectors as f64)
    }
}
pub struct State {
    pub config: Config,
    pub spin: Spin,
    pub radius: f64,
    pub movement: Option<Move>,
    pub phase: String,
    pub active: u64,
    pub count: u64,
    pub phase_start: Instant,
    pub phase_end: Instant,
    pub read: u64,
    pub written: u64,
    pub ops: u64,
    pub latency: f64,
    pub max_latency: f64,
    pub queued: usize,
    pub error: String,
    pub connected: bool,
    pub cache_hits: u64,
    pub errors: u64,
    pub retries: u64,
    last_write: Option<bool>,
    pub recent: VecDeque<Access>,
}
impl State {
    fn new(c: Config, radius: f64) -> Self {
        let now = Instant::now();
        Self {
            spin: Spin::new(&c),
            radius,
            movement: None,
            config: c,
            phase: "idle".into(),
            active: 0,
            count: 0,
            phase_start: now,
            phase_end: now,
            read: 0,
            written: 0,
            ops: 0,
            latency: 0.,
            max_latency: 0.,
            queued: 0,
            error: String::new(),
            connected: false,
            cache_hits: 0,
            errors: 0,
            retries: 0,
            last_write: None,
            recent: VecDeque::new(),
        }
    }
}
#[derive(Default)]
struct Dispatch {
    active: [Option<(u64, u64, bool)>; 8],
}
pub fn station(head: usize) -> f64 {
    [
        0.,
        std::f64::consts::PI,
        std::f64::consts::FRAC_PI_2,
        3. * std::f64::consts::FRAC_PI_2,
        std::f64::consts::FRAC_PI_4,
        5. * std::f64::consts::FRAC_PI_4,
        3. * std::f64::consts::FRAC_PI_4,
        7. * std::f64::consts::FRAC_PI_4,
    ][head]
}
pub struct Disk {
    pub geometry: Geometry,
    pub state: Mutex<State>,
    extra_heads: [Mutex<State>; 7],
    dispatch: Mutex<Dispatch>,
    active_mask: std::sync::atomic::AtomicU8,
    available: Condvar,
    workers: Mutex<Vec<Option<SyncSender<Job>>>>,
    pub bits: Mutex<Vec<u8>>,
    pub health: Mutex<crate::health::Health>,
    pub tx: SyncSender<Job>,
    pub socket: PathBuf,
    pub image: File,
    pub bitmap: File,
    cache: Mutex<VecDeque<(u64, Vec<u8>)>>,
}
pub struct Job {
    pub offset: u64,
    pub len: usize,
    pub data: Option<Vec<u8>>,
    pub flush: bool,
    pub reply: mpsc::Sender<Result<Vec<u8>, String>>,
    pub queued_at: Instant,
}
fn err(e: std::io::Error) -> String {
    e.to_string()
}
fn read_exact_at(f: &File, b: &mut [u8], off: u64) -> Result<(), String> {
    f.read_exact_at(b, off).map_err(err)
}
impl Disk {
    pub fn open(dir: &Path, id: usize, c: Config, new: bool) -> Result<Arc<Self>, String> {
        let geometry = Geometry::new(&c)?;
        let ip = dir.join(format!("disk-{id}.img"));
        let image = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(new)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&ip)
            .map_err(err)?;
        if !image.metadata().map_err(err)?.is_file() {
            return Err("Образ должен быть обычным файлом".into());
        }
        // The last head can still hold its Arc briefly after sending a reply.
        // Allow teardown on immediate reopen, retaining exclusive ownership.
        let deadline = Instant::now() + Duration::from_millis(25);
        while unsafe { libc::flock(image.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() != std::io::ErrorKind::WouldBlock {
                return Err(err(error));
            }
            if Instant::now() < deadline {
                thread::sleep(Duration::from_millis(1));
                continue;
            }
            return Err(
                "Образ уже используется другим процессом. Закройте второй экземпляр проекта".into(),
            );
        }
        if new {
            image.set_len(c.capacity).map_err(err)?
        } else if image.metadata().map_err(err)?.len() != c.capacity {
            return Err("Размер образа не соответствует геометрии проекта".into());
        }
        let size = ((geometry.sectors + 7) / 8) as usize;
        let bitmap = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(new)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(dir.join(format!("disk-{id}.map")))
            .map_err(err)?;
        let mut bits = vec![0; size];
        if new {
            bitmap.set_len(size as u64).map_err(err)?;
            image.sync_all().map_err(err)?;
            bitmap.sync_all().map_err(err)?;
        } else {
            if bitmap.metadata().map_err(err)?.len() != size as u64 {
                return Err("Повреждён размер карты секторов".into());
            }
            read_exact_at(&bitmap, &mut bits, 0)?
        }
        let health =
            crate::health::Health::open(dir, id, geometry.sectors, c.sector, c.wear_enabled)?;
        let runtime = std::env::var("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| dir.to_path_buf());
        // A crash or an older build may leave a socket behind after PID reuse.
        // Never unlink an address we did not bind.
        let mut retries = 0;
        let (socket, listener) = loop {
            let token = SOCKET_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let path = runtime.join(format!("msl05-{}-{token}-{id}.sock", std::process::id()));
            match UnixListener::bind(&path) {
                Ok(listener) => break (path, listener),
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && retries < 64 => {
                    retries += 1;
                }
                Err(e) => return Err(err(e)),
            }
        };
        std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600)).map_err(err)?;
        let (tx, rx) = mpsc::sync_channel(c.queue);
        let d = Arc::new(Self {
            state: Mutex::new(State::new(c.clone(), geometry.radii[0])),
            extra_heads: std::array::from_fn(|_| {
                Mutex::new(State::new(c.clone(), geometry.radii[0]))
            }),
            dispatch: Mutex::new(Dispatch::default()),
            active_mask: std::sync::atomic::AtomicU8::new(0),
            available: Condvar::new(),
            workers: Mutex::new(vec![None; 8]),
            health: Mutex::new(health),
            geometry,
            bits: Mutex::new(bits),
            tx,
            socket,
            image,
            bitmap,
            cache: Mutex::new(VecDeque::new()),
        });
        let weak = Arc::downgrade(&d);
        thread::Builder::new()
            .name(format!("msl05-io-{id}"))
            .stack_size(256 * 1024)
            .spawn(move || {
                while let Ok(j) = rx.recv() {
                    let Some(d) = weak.upgrade() else { break };
                    d.dispatch_job(j);
                }
            })
            .map_err(|e| format!("Не удалось создать поток HDD {id}: {e}"))?;
        let listener = crate::block::Ports::bind(listener, &d.socket)?;
        let weak = Arc::downgrade(&d);
        thread::Builder::new()
            .name(format!("msl05-nbd-{id}"))
            .stack_size(256 * 1024)
            .spawn(move || loop {
                if weak.strong_count() == 0 {
                    break;
                }
                match listener.accept() {
                    Ok((mut stream, rootless)) => {
                        let Some(d) = weak.upgrade() else { break };
                        d.state.lock().unwrap().connected = true;
                        crate::diagnostics::log(if rootless {
                            "hdd rootless connected"
                        } else {
                            "hdd native connected"
                        });
                        let result = d.serve(&mut stream, rootless);
                        crate::diagnostics::log(if result.is_ok() {
                            "hdd disconnected"
                        } else {
                            "hdd transport error"
                        });
                        let mut s = d.state.lock().unwrap();
                        s.connected = false;
                        if let Err(e) = result {
                            s.error = e
                        }
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                        ) =>
                    {
                        continue
                    }
                    Err(_) => break,
                }
            })
            .map_err(|e| format!("Не удалось создать поток NBD {id}: {e}"))?;
        Ok(d)
    }
    pub fn submit(
        &self,
        offset: u64,
        len: usize,
        data: Option<Vec<u8>>,
        flush: bool,
    ) -> Result<Vec<u8>, String> {
        self.enqueue(offset, len, data, flush)?
            .recv()
            .map_err(|e| e.to_string())?
    }
    fn enqueue(
        &self,
        offset: u64,
        len: usize,
        data: Option<Vec<u8>>,
        flush: bool,
    ) -> Result<mpsc::Receiver<Result<Vec<u8>, String>>, String> {
        let (tx, rx) = mpsc::channel();
        self.state.lock().unwrap().queued += 1;
        let j = Job {
            offset,
            len,
            data,
            flush,
            reply: tx,
            queued_at: Instant::now(),
        };
        if self.tx.send(j).is_err() {
            self.state.lock().unwrap().queued -= 1;
            return Err("Поток обслуживания HDD остановлен".into());
        }
        Ok(rx)
    }
    fn head(&self, id: usize) -> &Mutex<State> {
        if id == 0 {
            &self.state
        } else {
            &self.extra_heads[id - 1]
        }
    }
    fn finish(&self, j: Job, head: usize, result: Result<Vec<u8>, String>) {
        {
            let mut s = self.state.lock().unwrap();
            s.queued = s.queued.saturating_sub(1);
            if let Err(ref e) = result {
                s.errors += 1;
                s.ops += 1;
                let latency = j.queued_at.elapsed().as_secs_f64();
                s.latency += latency;
                s.max_latency = s.max_latency.max(latency);
                s.error = e.clone();
            }
        }
        if let Err(ref error) = result {
            let mut h = self.head(head).lock().unwrap();
            h.phase = "error".into();
            h.error = error.clone();
        }
        {
            let mut gate = self.dispatch.lock().unwrap();
            gate.active[head] = None;
            self.active_mask
                .fetch_and(!(1u8 << head), std::sync::atomic::Ordering::Release);
            if gate.active.iter().all(Option::is_none) {
                let mut s = self.state.lock().unwrap();
                let c = s.config.clone();
                if (s.spin.target - c.rpm / 60. * TAU).abs() > 1e-8 {
                    s.spin.change(&c);
                }
            }
            self.available.notify_all();
        }
        let _ = j.reply.send(result);
    }
    fn worker(self: &Arc<Self>, head: usize) -> Result<SyncSender<Job>, String> {
        let mut workers = self.workers.lock().unwrap();
        if let Some(tx) = &workers[head] {
            return Ok(tx.clone());
        }
        let (tx, rx) = mpsc::sync_channel(1);
        let weak = Arc::downgrade(self);
        thread::Builder::new()
            .name(format!("msl05-head-{head}"))
            .stack_size(256 * 1024)
            .spawn(move || {
                while let Ok(j) = rx.recv() {
                    let Some(d) = weak.upgrade() else {
                        break;
                    };
                    let result = d.perform(&j, head);
                    d.finish(j, head, result);
                }
            })
            .map_err(|e| format!("Не удалось создать поток головки {}: {e}", head + 1))?;
        workers[head] = Some(tx.clone());
        Ok(tx)
    }
    fn dispatch_job(self: &Arc<Self>, j: Job) {
        let mut gate = self.dispatch.lock().unwrap();
        loop {
            let c = self.state.lock().unwrap().config.clone();
            let motor_pending =
                (self.state.lock().unwrap().spin.target - c.rpm / 60. * TAU).abs() > 1e-8;
            if (j.flush || motor_pending) && gate.active.iter().any(Option::is_some) {
                gate = self.available.wait(gate).unwrap();
                continue;
            }
            if motor_pending {
                self.state.lock().unwrap().spin.change(&c);
            }
            if j.flush {
                drop(gate);
                let result = self.perform(&j, 0);
                self.finish(j, 0, result);
                return;
            }
            let end = j.offset.saturating_add(j.len as u64);
            let write = j.data.is_some();
            if gate
                .active
                .iter()
                .flatten()
                .any(|&(start, stop, w)| j.offset < stop && end > start && (write || w))
            {
                gate = self.available.wait(gate).unwrap();
                continue;
            }
            let track = self
                .geometry
                .locate((j.offset / c.sector).min(self.geometry.sectors - 1))
                .0;
            let target = self.geometry.radii[track];
            let free = (0..c.heads as usize)
                .filter(|&h| gate.active[h].is_none())
                .min_by(|&a, &b| {
                    let ra = self.head(a).lock().unwrap().radius;
                    let rb = self.head(b).lock().unwrap().radius;
                    (ra - target).abs().total_cmp(&(rb - target).abs())
                });
            if let Some(head) = free {
                match self.worker(head) {
                    Ok(tx) => {
                        gate.active[head] = Some((j.offset, end, write));
                        self.active_mask
                            .fetch_or(1u8 << head, std::sync::atomic::Ordering::Release);
                        drop(gate);
                        if let Err(e) = tx.send(j) {
                            self.finish(e.0, head, Err("Поток головки остановлен".into()));
                        }
                        return;
                    }
                    Err(e) => {
                        drop(gate);
                        self.finish(j, head, Err(e));
                        return;
                    }
                }
            }
            gate = self.available.wait(gate).unwrap();
        }
    }
    pub fn invalidate_cache(&self, first: u64, count: u64) {
        let sector = self.state.lock().unwrap().config.sector;
        self.cache.lock().unwrap().retain(|(off, data)| {
            *off + data.len() as u64 <= first * sector || *off >= (first + count) * sector
        });
    }
    pub fn configure(&self, c: Config) {
        let gate = self.dispatch.lock().unwrap();
        let mut s = self.state.lock().unwrap();
        if gate.active.iter().all(Option::is_none) {
            s.spin.change(&c);
        }
        s.config = c;
        drop(s);
        self.available.notify_all();
    }
    pub fn active_accesses(&self) -> Vec<Access> {
        let mut events = vec![];
        for id in 1..8 {
            let s = self.head(id).lock().unwrap();
            if matches!(s.phase.as_str(), "read" | "write") && s.count > 0 {
                events.push(Access {
                    head: id,
                    lba: s.active,
                    sectors: s.count,
                    write: s.phase == "write",
                    started: s.phase_start,
                    seconds: s.phase_end.duration_since(s.phase_start).as_secs_f64(),
                });
            }
        }
        events
    }
    fn wait(&self, seconds: f64) {
        if seconds > 0. {
            thread::sleep(Duration::from_secs_f64(seconds))
        }
    }
    fn phase(&self, head: usize, name: &str, lba: u64, count: u64, duration: f64) {
        self.phase_at(head, name, lba, count, Instant::now(), duration);
    }
    fn phase_at(
        &self,
        head: usize,
        name: &str,
        lba: u64,
        count: u64,
        start: Instant,
        duration: f64,
    ) {
        let mut s = self.head(head).lock().unwrap();
        s.phase = name.into();
        s.active = lba;
        s.count = count;
        s.phase_start = start;
        s.phase_end = s.phase_start + Duration::from_secs_f64(duration.max(0.));
    }
    fn wait_until(&self, deadline: Instant) {
        if let Some(duration) = deadline.checked_duration_since(Instant::now()) {
            thread::sleep(duration);
        }
    }
    fn perform(&self, j: &Job, head: usize) -> Result<Vec<u8>, String> {
        if j.flush {
            self.image.sync_all().map_err(err)?;
            self.bitmap.sync_all().map_err(err)?;
            self.health.lock().unwrap().sync()?;
            return Ok(vec![]);
        }
        let c = self.state.lock().unwrap().config.clone();
        if j.offset % c.sector != 0
            || j.len as u64 % c.sector != 0
            || j.offset
                .checked_add(j.len as u64)
                .map_or(true, |e| e > c.capacity)
            || j.len > 32 * 1024 * 1024
        {
            return Err("Запрос не выровнен по сектору или выходит за границы HDD".into());
        }
        if j.data.as_ref().is_some_and(|d| d.len() != j.len) {
            return Err("Некорректный размер записываемых данных".into());
        }
        let started = j.queued_at;
        let write = j.data.is_some();
        if write {
            self.cache.lock().unwrap().retain(|(offset, data)| {
                *offset + data.len() as u64 <= j.offset || *offset >= j.offset + j.len as u64
            });
        } else if c.cache > 0
            && self
                .health
                .lock()
                .unwrap()
                .range_healthy(j.offset / c.sector, j.len as u64 / c.sector)
        {
            if let Some((_, data)) = self
                .cache
                .lock()
                .unwrap()
                .iter()
                .find(|(offset, data)| *offset == j.offset && data.len() == j.len)
            {
                let elapsed = started.elapsed().as_secs_f64();
                let mut s = self.state.lock().unwrap();
                s.cache_hits += 1;
                s.read += j.len as u64;
                s.ops += 1;
                s.latency += elapsed;
                s.max_latency = s.max_latency.max(elapsed);
                return Ok(data.clone());
            }
        }
        let switching = {
            let mut s = self.head(head).lock().unwrap();
            let changed = s.last_write.is_some_and(|last| last != write);
            s.last_write = Some(write);
            changed
        };
        if switching {
            self.phase(head, "switch", j.offset / c.sector, 1, c.settle);
            self.wait(c.settle);
        }
        let mut result = if write { vec![] } else { vec![0; j.len] };
        let mut lba = j.offset / c.sector;
        let end = lba + j.len as u64 / c.sector;
        let mut cursor = 0;
        while lba < end {
            let (t, sec, angle) = self.geometry.locate(lba);
            let cfg = self.state.lock().unwrap().config.clone();
            let radius = self.geometry.radii[t];
            let duration = {
                let mut s = self.head(head).lock().unwrap();
                let m = Move::new(s.radius, radius, &cfg);
                let duration = m.duration;
                s.movement = Some(m);
                duration
            };
            if duration > 0. {
                self.phase(head, "seek", lba, 1, duration);
                self.wait(duration);
                self.head(head).lock().unwrap().radius = radius;
                self.phase(head, "settle", lba, 1, cfg.settle);
                self.wait(cfg.settle)
            }
            self.head(head).lock().unwrap().movement = None;
            // NBD already supplies a request buffer. Service a bounded burst on the
            // medium and account for channel processing separately from rotation.
            // Limiting a burst to one sector misses its neighbour every revolution.
            let mut count = (end - lba)
                .min(self.geometry.counts[t] - sec)
                .min(1024 * 1024 / cfg.sector);
            let (bad, retries) = {
                let bits = self.bits.lock().unwrap();
                self.health
                    .lock()
                    .unwrap()
                    .plan(lba, count, write, &bits, &cfg)?
            };
            if let Some(bad) = bad {
                count = count.min(bad - lba + 1);
            }
            let target_rps = self.state.lock().unwrap().spin.target / TAU;
            let media_seconds = count as f64 / (target_rps * self.geometry.counts[t] as f64);
            let processing_seconds =
                (count as f64 * cfg.sector as f64 / cfg.head_rate - media_seconds).max(0.);
            if write && processing_seconds > 0. {
                self.phase(head, "processing", lba, 0, processing_seconds);
                self.wait(processing_seconds);
            }
            // Solve angle arrival against the same acceleration integral used by the renderer.
            self.phase(head, "rotation", lba, 1, 0.);
            let arrival = loop {
                let (now, a, v, target, remaining) = {
                    let s = self.state.lock().unwrap();
                    let now = Instant::now();
                    let (a, v) = s.spin.at(now);
                    let ramp = ((s.spin.target - s.spin.from) / s.spin.accel).abs();
                    (
                        now,
                        a,
                        v,
                        s.spin.target,
                        (ramp - now.saturating_duration_since(s.spin.epoch).as_secs_f64()).max(0.),
                    )
                };
                if (v - target).abs() > target.abs() * 1e-9 + 1e-10 {
                    self.wait(remaining.max(0.000001));
                    continue;
                }
                break now
                    + Duration::from_secs_f64((angle - station(head) - a).rem_euclid(TAU) / v);
            };
            self.wait_until(arrival);
            let rpm = self.state.lock().unwrap().spin.target / TAU;
            let slot = 1. / (rpm * self.geometry.counts[t] as f64);
            let mut media_started = arrival;
            if retries > 0 {
                let seconds = retries as f64 / rpm;
                self.phase_at(head, "retry", lba, 0, arrival, seconds);
                self.state.lock().unwrap().retries += retries as u64;
                media_started += Duration::from_secs_f64(seconds);
                self.wait_until(media_started);
            }
            let transfer = count as f64 * slot;
            self.phase_at(
                head,
                if write { "write" } else { "read" },
                lba,
                count,
                media_started,
                transfer,
            );
            self.wait_until(media_started + Duration::from_secs_f64(transfer));
            let good_count = bad.map_or(count, |b| b - lba);
            let n = (good_count * cfg.sector) as usize;
            let offset = lba * cfg.sector;
            if let Some(data) = &j.data {
                if n > 0 {
                    self.image
                        .write_all_at(&data[cursor..cursor + n], offset)
                        .map_err(err)?;
                }
                let mut bits = self.bits.lock().unwrap();
                self.health
                    .lock()
                    .unwrap()
                    .record(lba, count, &bits, &cfg, &self.geometry)?;
                for k in lba..lba + good_count {
                    bits[(k / 8) as usize] |= 1 << (k % 8)
                }
                let first = (lba / 8) as usize;
                let last = ((lba + good_count + 7) / 8) as usize;
                self.bitmap
                    .write_all_at(&bits[first..last], first as u64)
                    .map_err(err)?
            } else {
                read_exact_at(&self.image, &mut result[cursor..cursor + n], offset)?;
            }
            {
                let mut s = self.state.lock().unwrap();
                if write {
                    s.written += n as u64
                } else {
                    s.read += n as u64
                }
                s.recent.push_back(Access {
                    head,
                    lba,
                    sectors: count,
                    write,
                    started: media_started,
                    seconds: transfer,
                });
                while s.recent.len() > ACCESS_HISTORY_LIMIT
                    || s.recent.front().is_some_and(|event| {
                        Instant::now()
                            .saturating_duration_since(event.sector_time(event.sectors))
                            .as_secs_f64()
                            > ACCESS_HISTORY_SECONDS
                    })
                {
                    s.recent.pop_front();
                }
            }
            if let Some(bad) = bad {
                if write {
                    self.image.sync_data().map_err(err)?;
                    self.bitmap.sync_data().map_err(err)?;
                    self.health.lock().unwrap().sync()?;
                }
                return Err(format!(
                    "Невосстановимая ошибка поверхности: LBA {bad}, {}",
                    if write {
                        "запись"
                    } else {
                        "чтение"
                    }
                ));
            }
            if !write && processing_seconds > 0. {
                self.phase(head, "processing", lba, 0, processing_seconds);
                self.wait(processing_seconds);
            }
            cursor += n;
            lba += count;
        }
        // Write-through: completion includes persistence of both image and written-sector map.
        if write {
            self.image.sync_data().map_err(err)?;
            self.bitmap.sync_data().map_err(err)?;
            self.health.lock().unwrap().sync()?;
        }
        let elapsed = started.elapsed().as_secs_f64();
        let mut s = self.state.lock().unwrap();
        s.ops += 1;
        s.latency += elapsed;
        s.max_latency = s.max_latency.max(elapsed);
        drop(s);
        {
            let mut h = self.head(head).lock().unwrap();
            h.phase = "idle".into();
            h.count = 0;
        }
        if !write && c.cache > 0 && result.len() <= c.cache {
            let mut cache = self.cache.lock().unwrap();
            cache.push_back((j.offset, result.clone()));
            while cache.iter().map(|(_, v)| v.len()).sum::<usize>() > c.cache {
                cache.pop_front();
            }
        }
        Ok(result)
    }
    fn serve(&self, stream: &mut UnixStream, rootless: bool) -> Result<(), String> {
        let c = self.state.lock().unwrap().config.clone();
        if rootless {
            crate::block::greeting(stream, c.capacity, false)?;
        } else {
            stream.write_all(b"MSL05R01").map_err(err)?;
            stream.write_all(&c.capacity.to_be_bytes()).map_err(err)?;
            stream
                .write_all(&(c.sector as u32).to_be_bytes())
                .map_err(err)?;
            stream
                .write_all(
                    &(if self.bits.lock().unwrap().iter().all(|b| *b == 0) {
                        1u32
                    } else {
                        0
                    })
                    .to_be_bytes(),
                )
                .map_err(err)?;
        }
        struct Pending {
            handle: [u8; 8],
            cmd: u32,
            cost: usize,
            result: mpsc::Receiver<Result<Vec<u8>, String>>,
        }
        let quota = Arc::new((Mutex::new(0usize), Condvar::new()));
        let stopped = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (tx, rx) = mpsc::sync_channel::<Pending>(c.queue);
        let mut output = stream.try_clone().map_err(err)?;
        let writer_quota = quota.clone();
        let writer_stopped = stopped.clone();
        let writer = thread::Builder::new()
            .name("msl05-nbd-reply".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                let outcome = (|| -> Result<(), String> {
                    while let Ok(p) = rx.recv() {
                        let result = p
                            .result
                            .recv()
                            .unwrap_or_else(|_| Err("Головка остановлена без ответа".into()));
                        if result.is_err() {
                            crate::diagnostics::log(&format!("hdd EIO cmd={}", p.cmd));
                        }
                        let mut header = [0u8; 16];
                        header[..4].copy_from_slice(&0x67446698u32.to_be_bytes());
                        header[4..8].copy_from_slice(
                            &(if result.is_ok() {
                                0u32
                            } else {
                                libc::EIO as u32
                            })
                            .to_be_bytes(),
                        );
                        header[8..].copy_from_slice(&p.handle);
                        output.write_all(&header).map_err(err)?;
                        if p.cmd == 0 {
                            if let Ok(data) = result {
                                output.write_all(&data).map_err(err)?;
                            }
                        }
                        let (lock, changed) = &*writer_quota;
                        let mut used = lock.lock().unwrap();
                        *used = used.saturating_sub(p.cost);
                        changed.notify_all();
                    }
                    Ok(())
                })();
                if outcome.is_err() {
                    let _ = output.shutdown(std::net::Shutdown::Both);
                }
                writer_stopped.store(true, std::sync::atomic::Ordering::Release);
                writer_quota.1.notify_all();
                outcome
            })
            .map_err(|e| format!("Не удалось создать поток ответов NBD: {e}"))?;
        let budget = (c.queue.saturating_mul(128 * 1024)).clamp(1024 * 1024, 32 * 1024 * 1024);
        let read_result = (|| -> Result<(), String> {
            loop {
                let mut h = [0u8; 28];
                match stream.read_exact(&mut h) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
                    Err(e) => return Err(err(e)),
                }
                if u32::from_be_bytes(h[..4].try_into().unwrap()) != 0x25609513 {
                    return Err("Некорректная сигнатура NBD".into());
                }
                let flags = u32::from_be_bytes(h[4..8].try_into().unwrap());
                let cmd = flags & 0xffff;
                let offset = u64::from_be_bytes(h[16..24].try_into().unwrap());
                let len = u32::from_be_bytes(h[24..].try_into().unwrap()) as usize;
                if len > 32 * 1024 * 1024 {
                    return Err("Запрос NBD превышает 32 MiB".into());
                }
                if cmd == 2 {
                    break;
                }
                let cost = len.max(512);
                let (lock, changed) = &*quota;
                let mut used = lock.lock().unwrap();
                while *used > 0
                    && used.saturating_add(cost) > budget
                    && !stopped.load(std::sync::atomic::Ordering::Acquire)
                {
                    used = changed.wait(used).unwrap();
                }
                if stopped.load(std::sync::atomic::Ordering::Acquire) {
                    return Err("Канал ответов NBD закрыт".into());
                }
                *used += cost;
                drop(used);
                let data = if cmd == 1 {
                    let mut data = vec![0u8; len];
                    stream.read_exact(&mut data).map_err(err)?;
                    Some(data)
                } else {
                    None
                };
                let result = if flags & !(0xffff | 0x10000) != 0 || !matches!(cmd, 0 | 1 | 3) {
                    let (tx, rx) = mpsc::channel();
                    let _ = tx.send(Err("Команда NBD не поддерживается".into()));
                    rx
                } else {
                    self.enqueue(offset, len, data, cmd == 3)?
                };
                tx.send(Pending {
                    handle: h[8..16].try_into().unwrap(),
                    cmd,
                    cost,
                    result,
                })
                .map_err(|_| "Канал ответов NBD закрыт")?;
            }
            Ok(())
        })();
        drop(tx);
        // All previously admitted requests, including failures, reach the fence.
        let flush_result = self.submit(0, 0, None, true);
        let output_result = writer
            .join()
            .map_err(|_| "Поток ответов NBD завершился аварийно".to_string())?;
        read_result?;
        flush_result?;
        output_result
    }
    fn sample_head(&self, s: &State, id: usize, now: Instant, ready: bool) -> crate::HeadVisual {
        let radius = s.movement.as_ref().map_or(s.radius, |m| m.at(now));
        let fraction = if s.phase_end > s.phase_start {
            now.saturating_duration_since(s.phase_start).as_secs_f64()
                / s.phase_end.duration_since(s.phase_start).as_secs_f64()
        } else {
            0.
        }
        .clamp(0., 0.999999);
        let lba = (s.active + (fraction * s.count as f64) as u64).min(self.geometry.sectors - 1);
        let (track, sector, _) = self.geometry.locate(lba);
        let phase = match s.phase.as_str() {
            "seek" => 1,
            "settle" => 2,
            "rotation" => 3,
            "processing" => 4,
            "read" => 5,
            "write" => 6,
            "flush" => 7,
            "error" => 8,
            "retry" => 9,
            "switch" => 10,
            _ => 0,
        };
        let mut leds = if ready { 1 } else { 0 };
        if phase == 5 {
            leds |= 2;
        }
        if phase == 6 {
            leds |= 4;
        }
        if phase == 1 {
            leds |= 8;
        }
        if phase == 9 {
            leds |= if s.last_write == Some(true) { 4 } else { 2 };
        }
        if !s.error.is_empty() {
            leds |= 16;
        }
        for event in s.recent.iter().rev().take(128) {
            if now
                .saturating_duration_since(event.sector_time(event.sectors))
                .as_secs_f64()
                < 0.15
            {
                leds |= if event.write { 4 } else { 2 };
            }
        }
        crate::HeadVisual {
            radius,
            station: station(id),
            lba,
            track: track as u64,
            sector_index: sector,
            track_sectors: self.geometry.counts[track],
            phase,
            leds,
        }
    }
    pub fn heads_visual(&self, blocking: bool) -> Option<crate::HeadsVisual> {
        let s = if blocking {
            Some(self.state.lock().unwrap())
        } else {
            self.state.try_lock().ok()
        }?;
        let now = Instant::now();
        let (angle, velocity) = s.spin.at(now);
        let ready = (velocity - s.spin.target).abs() < 0.01;
        let mask = self.active_mask.load(std::sync::atomic::Ordering::Acquire);
        let count = (s.config.heads as u32).max(8 - mask.leading_zeros());
        let mut view = crate::HeadsVisual {
            count,
            reserved: 0,
            angle,
            rpm: velocity / TAU * 60.,
            heads: [crate::HeadVisual::default(); 8],
        };
        view.heads[0] = self.sample_head(&s, 0, now, ready);
        for i in 1..count as usize {
            let h = if blocking {
                Some(self.head(i).lock().unwrap())
            } else {
                self.head(i).try_lock().ok()
            }?;
            view.heads[i] = self.sample_head(&h, i, now, ready);
        }
        Some(view)
    }
    pub fn visual(&self) -> Option<crate::Visual> {
        let v = self.heads_visual(false)?;
        let heads = &v.heads[..v.count as usize];
        let h = heads
            .iter()
            .find(|h| h.phase != 0 && h.phase != 8)
            .unwrap_or(&heads[0]);
        Some(crate::Visual {
            angle: v.angle,
            rpm: v.rpm,
            radius: h.radius,
            lba: h.lba,
            track: h.track,
            sector_index: h.sector_index,
            track_sectors: h.track_sectors,
            phase: h.phase,
            leds: heads.iter().fold(0, |mask, h| mask | h.leds),
        })
    }
    pub fn snapshot(&self) -> Value {
        let heads = self.heads_visual(true).unwrap();
        let head_rows:Vec<_>=heads.heads[..heads.count as usize].iter().enumerate().map(|(id,h)|json!({"id":id,"station":h.station,"radius":h.radius,"lba":h.lba,"track":h.track,"phase":(["idle","seek","settle","rotation","processing","read","write","flush","error","retry","switch"][h.phase as usize])})).collect();
        let health = self
            .health
            .try_lock()
            .map(|h| h.summary())
            .unwrap_or(json!({"busy":true}));
        let s = self.state.lock().unwrap();
        let now = Instant::now();
        let representative = heads.heads[..heads.count as usize]
            .iter()
            .find(|h| h.phase != 0 && h.phase != 8)
            .unwrap_or(&heads.heads[0]);
        let phase = [
            "idle",
            "seek",
            "settle",
            "rotation",
            "processing",
            "read",
            "write",
            "flush",
            "error",
            "retry",
            "switch",
        ][representative.phase as usize];
        let active_heads = self
            .active_mask
            .load(std::sync::atomic::Ordering::Acquire)
            .count_ones();
        json!({"angle":heads.angle,"rpm":heads.rpm,"ready":(heads.rpm*TAU/60.-s.spin.target).abs()<0.01&&s.error.is_empty(),"radius":representative.radius,"phase":phase,"lba":representative.lba,"track":representative.track,"sectorIndex":representative.sector_index,"trackSectors":representative.track_sectors,"activeHeads":active_heads,"read":s.read,"written":s.written,"ops":s.ops,"cacheHits":s.cache_hits,"health":health,"heads":head_rows,"headCount":s.config.heads,"errors":s.errors,"retries":s.retries,"latency":if s.ops>0{s.latency/s.ops as f64}else{0.},"maxLatency":s.max_latency,"queue":s.queued,"error":s.error,"connected":s.connected,"tracks":self.geometry.counts.len(),"config":s.config,"socket":self.socket,"activity":s.recent.iter().rev().take(128).filter(|event|now.saturating_duration_since(event.sector_time(event.sectors)).as_secs_f64()<0.15).map(|event|if event.write{"write"}else{"read"}).collect::<Vec<_>>()})
    }
    pub fn heat(&self, request: &Value) -> Value {
        let now = Instant::now();
        let lifetime = request["seconds"]
            .as_f64()
            .filter(|v| v.is_finite())
            .unwrap_or(10.)
            .clamp(1., ACCESS_HISTORY_SECONDS);
        let g = &self.geometry;
        let first = (request["firstTrack"].as_u64().unwrap_or(0) as usize).min(g.counts.len() - 1);
        let last = (request["lastTrack"]
            .as_u64()
            .unwrap_or(g.counts.len() as u64) as usize)
            .min(g.counts.len())
            .max(first + 1);
        let detailed = request["level"].as_u64().unwrap_or(0) > 0;
        let rows =
            (last - first).min(request["maxRows"].as_u64().unwrap_or(48).clamp(1, 96) as usize);
        let columns = 128usize;
        let (mut events, pitch) = {
            let s = self.state.lock().unwrap();
            let mut events: Vec<_> = s
                .recent
                .iter()
                .filter(|event| {
                    now.saturating_duration_since(event.sector_time(event.sectors))
                        .as_secs_f64()
                        < lifetime
                })
                .cloned()
                .collect();
            if matches!(s.phase.as_str(), "read" | "write") && s.count > 0 {
                events.push(Access {
                    head: 0,
                    lba: s.active,
                    sectors: s.count,
                    write: s.phase == "write",
                    started: s.phase_start,
                    seconds: s.phase_end.duration_since(s.phase_start).as_secs_f64(),
                });
            }
            (events, s.config.pitch)
        };
        events.extend(self.active_accesses());
        let mut cells = vec![None::<(Instant, bool)>; rows * columns];
        let mut arcs = vec![];
        for event in events {
            let (expired, completed) = event.visible_sectors(now, lifetime);
            if completed <= expired {
                continue;
            }
            let (track, sector, _) = g.locate(event.lba);
            if track < first || track >= last {
                continue;
            }
            if detailed {
                arcs.push(json!({"inner":g.radii[track]-pitch/2.,"outer":g.radii[track]+pitch/2.,"start":TAU*(sector+expired)as f64/g.counts[track]as f64,"end":TAU*(sector+completed)as f64/g.counts[track]as f64,"write":event.write,"age":now.saturating_duration_since(event.sector_time(completed)).as_secs_f64()}));
                continue;
            }
            let row = ((track - first + 1) * rows - 1) / (last - first);
            let begin = ((sector + expired) * columns as u64 / g.counts[track]) as usize;
            let end = (((sector + completed) * columns as u64 + g.counts[track] - 1)
                / g.counts[track]) as usize;
            for column in begin..end.min(columns) {
                let boundary = (((column + 1) as u64 * g.counts[track] + columns as u64 - 1)
                    / columns as u64)
                    .min(sector + completed);
                let time = event.sector_time(boundary.saturating_sub(sector).min(completed));
                let cell = &mut cells[row * columns + column];
                if cell.is_none_or(|old| time >= old.0) {
                    *cell = Some((time, event.write));
                }
            }
        }
        if !detailed {
            for (index, cell) in cells.into_iter().enumerate() {
                if let Some((time, write)) = cell {
                    let row = index / columns;
                    let column = index % columns;
                    let t0 = first + row * (last - first) / rows;
                    let t1 = first + (row + 1) * (last - first) / rows;
                    arcs.push(json!({"inner":g.radii[t1-1]-pitch/2.,"outer":g.radii[t0]+pitch/2.,"start":TAU*column as f64/columns as f64,"end":TAU*(column+1)as f64/columns as f64,"write":write,"age":now.saturating_duration_since(time).as_secs_f64()}));
                }
            }
        }
        json!(arcs)
    }
    pub fn map(&self, start: u64, count: u64, bins: usize) -> Value {
        let bits = self.bits.lock().unwrap();
        let count = count.min(self.geometry.sectors.saturating_sub(start));
        let bins = bins.clamp(1, 16384).min(count.max(1) as usize);
        let mut out = vec![];
        for i in 0..bins {
            let a = start + count * i as u64 / bins as u64;
            let b = start + count * (i + 1) as u64 / bins as u64;
            let n = crate::count_set_bits(&bits, a, b);
            out.push(n as f64 / (b - a).max(1) as f64)
        }
        json!(out)
    }
}
impl Drop for Disk {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket);
        let _ = std::fs::remove_file(self.socket.with_extension("nbd"));
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;
    #[test]
    fn rootless_hdd_reconnect_and_bounds() {
        for sector in [512, 4096] {
            let dir = std::env::temp_dir().join(format!("msl-nbd-{}-{sector}", std::process::id()));
            std::fs::create_dir(&dir).unwrap();
            let c = Config {
                capacity: 8 << 20,
                sector,
                ..Config::default()
            };
            let d = Disk::open(&dir, 0, c.clone(), true).unwrap();
            let connect = || {
                let mut stream = UnixStream::connect(d.socket.with_extension("nbd")).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(8)))
                    .unwrap();
                let mut hello = [0; 152];
                stream.read_exact(&mut hello).unwrap();
                assert_eq!(&hello[..8], b"NBDMAGIC");
                assert_eq!(&hello[16..24], &c.capacity.to_be_bytes());
                assert_eq!(&hello[24..28], &5u32.to_be_bytes());
                stream
            };
            let data = vec![0x5a; sector as usize];
            let request = |s: &mut UnixStream, cmd: u32, offset: u64, fails: bool| {
                let mut h = [0; 28];
                h[..4].copy_from_slice(&0x25609513u32.to_be_bytes());
                h[4..8].copy_from_slice(&cmd.to_be_bytes());
                h[8..16].copy_from_slice(b"test-hdd");
                h[16..24].copy_from_slice(&offset.to_be_bytes());
                if cmd != 3 {
                    h[24..].copy_from_slice(&(sector as u32).to_be_bytes());
                }
                s.write_all(&h).unwrap();
                if cmd == 1 {
                    s.write_all(&data).unwrap();
                }
                let mut reply = [0; 16];
                s.read_exact(&mut reply).unwrap();
                assert_eq!(&reply[..4], &0x67446698u32.to_be_bytes());
                assert_eq!(&reply[8..], b"test-hdd");
                assert_eq!(reply[4..8] != [0; 4], fails);
                if cmd == 0 && !fails {
                    let mut out = vec![0; data.len()];
                    s.read_exact(&mut out).unwrap();
                    assert_eq!(out, data);
                }
            };
            let mut s = connect();
            request(&mut s, 1, c.capacity - sector, false);
            request(&mut s, 3, 0, false);
            drop(s);
            let mut s = connect();
            request(&mut s, 1, c.capacity, true);
            request(&mut s, 0, c.capacity - sector, false);
            drop(s);
            drop(d);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn sector_storage_cache_and_live_state() {
        for sector in [512, 4096] {
            let dir =
                std::env::temp_dir().join(format!("msl05-unit-{}-{sector}", std::process::id()));
            std::fs::create_dir(&dir).unwrap();
            let c = Config {
                capacity: 8 * 1024 * 1024,
                sector,
                cache: 65536,
                ..Config::default()
            };
            let d = Disk::open(&dir, 0, c.clone(), true).unwrap();
            let bytes: Vec<u8> = (0..65536).map(|i| (i % 239) as u8).collect();
            let worker = d.clone();
            let expected = bytes.clone();
            let handle = thread::spawn(move || {
                worker
                    .submit(4 * 1024 * 1024, expected.len(), Some(expected), false)
                    .unwrap()
            });
            let mut saw_io = false;
            while !handle.is_finished() {
                let s = d.snapshot();
                if s["phase"] == "write" {
                    saw_io = true;
                    let l = s["lba"].as_u64().unwrap();
                    let (t, sec, _) = d.geometry.locate(l);
                    assert_eq!(s["track"], t);
                    assert_eq!(s["sectorIndex"], sec);
                    assert_eq!(s["trackSectors"], d.geometry.counts[t]);
                    assert!((s["radius"].as_f64().unwrap() - d.geometry.radii[t]).abs() < 1e-7);
                }
                thread::sleep(Duration::from_micros(200));
            }
            handle.join().unwrap();
            assert!(saw_io);
            assert_eq!(
                d.submit(4 * 1024 * 1024, bytes.len(), None, false).unwrap(),
                bytes
            );
            assert_eq!(
                d.submit(4 * 1024 * 1024, bytes.len(), None, false).unwrap(),
                bytes
            );
            assert_eq!(d.state.lock().unwrap().cache_hits, 1);
            let changed = vec![42; sector as usize];
            d.submit(4 * 1024 * 1024, changed.len(), Some(changed.clone()), false)
                .unwrap();
            assert_eq!(
                d.submit(4 * 1024 * 1024, changed.len(), None, false)
                    .unwrap(),
                changed
            );
            assert_eq!(d.state.lock().unwrap().cache_hits, 1);
            assert!(d.submit(1, sector as usize, None, false).is_err());
            assert!(d.submit(c.capacity, sector as usize, None, false).is_err());
            drop(d);
            let d = Disk::open(&dir, 0, c, false).unwrap();
            assert_eq!(
                d.submit(4 * 1024 * 1024, changed.len(), None, false)
                    .unwrap(),
                changed
            );
            drop(d);
            std::fs::remove_file(dir.join("disk-0.img")).unwrap();
            std::fs::remove_file(dir.join("disk-0.map")).unwrap();
            std::fs::remove_dir(dir).unwrap();
        }
    }
}

#[cfg(test)]
mod bandwidth_regression {
    use super::*;

    #[test]
    fn dense_track_processing_limit_keeps_burst_io() {
        for rate in [300e6, 1e6] {
            let dir = std::env::temp_dir().join(format!(
                "msl05-dense-bandwidth-{}-{}",
                std::process::id(),
                rate as u64
            ));
            std::fs::create_dir(&dir).unwrap();
            let config = Config {
                capacity: 64 * 1024 * 1024,
                diameter: 200.,
                density: 200000.,
                head_rate: rate,
                ..Config::default()
            };
            let disk = Disk::open(&dir, 0, config, true).unwrap();
            disk.state.lock().unwrap().spin.epoch = Instant::now() - Duration::from_secs(2);
            let bytes = vec![0x79; 256 * 1024];
            let started = Instant::now();
            disk.submit(0, bytes.len(), Some(bytes.clone()), false)
                .unwrap();
            let elapsed = started.elapsed().as_secs_f64();
            assert!(
                elapsed >= bytes.len() as f64 / rate - 0.001,
                "Channel bandwidth must bound completion, elapsed={elapsed}"
            );
            assert!(
                elapsed < 2.,
                "Dense sequential sectors must use bursts, elapsed={elapsed}"
            );
            assert_eq!(disk.submit(0, bytes.len(), None, false).unwrap(), bytes);
            drop(disk);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}

#[cfg(test)]
mod heat_tests {
    use super::*;

    #[test]
    fn only_completed_sectors_are_visible_and_old_accesses_expire() {
        let started = Instant::now();
        let event = Access {
            head: 0,
            lba: 40,
            sectors: 100,
            write: false,
            started,
            seconds: 10.,
        };
        assert_eq!(
            event.visible_sectors(started + Duration::from_secs(3), 2.),
            (10, 30)
        );
        assert_eq!(
            event.visible_sectors(started + Duration::from_secs(11), 2.),
            (90, 100)
        );
        assert_eq!(
            event.visible_sectors(started + Duration::from_secs(13), 2.),
            (100, 100)
        );
    }

    #[test]
    fn real_io_heat_uses_last_operation_and_fades_without_changing_written_map() {
        let dir = std::env::temp_dir().join(format!("msl05-heat-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let disk = Disk::open(
            &dir,
            0,
            Config {
                capacity: 8 * 1024 * 1024,
                ..Config::default()
            },
            true,
        )
        .unwrap();
        disk.state.lock().unwrap().spin.epoch = Instant::now() - Duration::from_secs(2);
        let data = vec![0x47; 4096];
        disk.submit(0, data.len(), Some(data.clone()), false)
            .unwrap();
        let request = json!({"seconds":10,"level":0,"maxRows":40});
        assert!(disk
            .heat(&request)
            .as_array()
            .unwrap()
            .iter()
            .any(|cell| cell["write"] == true));
        assert_eq!(disk.submit(0, data.len(), None, false).unwrap(), data);
        assert!(disk
            .heat(&request)
            .as_array()
            .unwrap()
            .iter()
            .all(|cell| cell["write"] == false));
        let written = disk.bits.lock().unwrap().clone();
        {
            let mut state = disk.state.lock().unwrap();
            for event in &mut state.recent {
                event.started -= Duration::from_secs(31);
            }
        }
        assert!(disk.heat(&request).as_array().unwrap().is_empty());
        assert_eq!(*disk.bits.lock().unwrap(), written);
        drop(disk);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod multihead_fault_tests {
    use super::*;
    #[test]
    fn pipelined_nbd_uses_eight_real_heads_and_live_retirement() {
        let root = std::env::temp_dir().join(format!("msl05-eight-heads-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let config = Config {
            capacity: 8 * 1048576,
            heads: 8,
            speed: 10.,
            accel: 100.,
            brake: 100.,
            ..Config::default()
        };
        let d = Disk::open(&root, 0, config.clone(), true).unwrap();
        let mut client = UnixStream::connect(&d.socket).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut hello = [0; 24];
        client.read_exact(&mut hello).unwrap();
        let base = config.capacity - 8 * 512;
        for i in 0..8u64 {
            let mut h = vec![];
            h.extend(0x25609513u32.to_be_bytes());
            h.extend(0x10001u32.to_be_bytes());
            h.extend(i.to_be_bytes());
            h.extend((base + i * 512).to_be_bytes());
            h.extend(512u32.to_be_bytes());
            h.extend(vec![i as u8 + 1; 512]);
            client.write_all(&h).unwrap();
        }
        let until = Instant::now() + Duration::from_secs(2);
        let mut peak = 0;
        while Instant::now() < until {
            peak = peak.max(d.dispatch.lock().unwrap().active.iter().flatten().count());
            if peak == 8 {
                break;
            }
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(
            peak, 8,
            "All NBD requests must actually run concurrently, not await each prior reply"
        );
        let snapshot = d.snapshot();
        assert_eq!(snapshot["activeHeads"], 8);
        assert_ne!(snapshot["phase"], "idle");
        d.configure(Config {
            heads: 1,
            ..config.clone()
        });
        for i in 0..8u64 {
            let mut reply = [0; 16];
            client.read_exact(&mut reply).unwrap();
            assert_eq!(&reply[..4], &0x67446698u32.to_be_bytes());
            assert_eq!(&reply[4..8], &0u32.to_be_bytes());
            assert_eq!(&reply[8..], &i.to_be_bytes());
        }
        d.submit(0, 0, None, true).unwrap();
        {
            let state = d.state.lock().unwrap();
            for event in &state.recent {
                let expected = d.geometry.locate(event.lba).2;
                let actual = (state.spin.at(event.started).0 + station(event.head)).rem_euclid(TAU);
                let error = (actual - expected)
                    .rem_euclid(TAU)
                    .min((expected - actual).rem_euclid(TAU));
                assert!(
                    error < 1e-4,
                    "Sector must pass the real head at service start: {error}"
                );
            }
        }
        for i in 0..8u64 {
            assert_eq!(
                d.submit(base + i * 512, 512, None, false).unwrap(),
                vec![i as u8 + 1; 512]
            );
        }
        // Conflicting writes retain submission order even with eight heads enabled.
        d.configure(config.clone());
        let a = d.enqueue(base, 512, Some(vec![11; 512]), false).unwrap();
        let b = d.enqueue(base, 512, Some(vec![22; 512]), false).unwrap();
        let fence = d.enqueue(0, 0, None, true).unwrap();
        a.recv().unwrap().unwrap();
        b.recv().unwrap().unwrap();
        fence.recv().unwrap().unwrap();
        assert_eq!(d.submit(base, 512, None, false).unwrap(), vec![22; 512]);
        drop(client);
        thread::sleep(Duration::from_millis(150));
        drop(d);
        let reopened = Disk::open(&root, 0, config, false).unwrap();
        assert_eq!(
            reopened.submit(base, 512, None, false).unwrap(),
            vec![22; 512]
        );
        drop(reopened);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn bad_sectors_and_wear_are_real_persistent_io_failures() {
        let root = std::env::temp_dir().join(format!("msl05-media-errors-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let c = Config {
            capacity: 8 * 1048576,
            wear_enabled: true,
            wear_limit: 2,
            wear_spread: 0,
            weak_start: 50,
            weak_retries: 1,
            ..Config::default()
        };
        let d = Disk::open(&root, 0, c.clone(), true).unwrap();
        d.submit(0, 512, Some(vec![1; 512]), false).unwrap();
        d.submit(0, 512, Some(vec![2; 512]), false).unwrap();
        assert_eq!(d.health.lock().unwrap().severity(0), 50);
        assert!(d.submit(0, 512, Some(vec![3; 512]), false).is_err());
        assert!(d.submit(0, 512, None, false).is_err());
        assert_eq!(d.health.lock().unwrap().severity(0), 100);
        assert!(d.state.lock().unwrap().retries >= 2);
        d.health
            .lock()
            .unwrap()
            .inject(8, 1, 100, &d.geometry)
            .unwrap();
        assert!(d.submit(8 * 512, 512, None, false).is_err());
        d.submit(16 * 512, 512, Some(vec![7; 512]), false).unwrap();
        assert_eq!(d.submit(16 * 512, 512, None, false).unwrap(), vec![7; 512]);
        // The real wire protocol must send EIO, then continue serving healthy LBAs.
        let mut socket = UnixStream::connect(&d.socket).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut hello = [0; 24];
        socket.read_exact(&mut hello).unwrap();
        for (lba, expected_error) in [(0, libc::EIO as u32), (16, 0)] {
            let mut request = vec![];
            request.extend(0x25609513u32.to_be_bytes());
            request.extend(0u32.to_be_bytes());
            request.extend(99u64.to_be_bytes());
            request.extend((lba * 512u64).to_be_bytes());
            request.extend(512u32.to_be_bytes());
            socket.write_all(&request).unwrap();
            let mut response = [0; 16];
            socket.read_exact(&mut response).unwrap();
            assert_eq!(
                u32::from_be_bytes(response[4..8].try_into().unwrap()),
                expected_error
            );
            if expected_error == 0 {
                let mut data = [0; 512];
                socket.read_exact(&mut data).unwrap();
                assert_eq!(data, [7; 512]);
            }
        }
        drop(socket);
        thread::sleep(Duration::from_millis(150));
        drop(d);
        let d = Disk::open(
            &root,
            0,
            Config {
                wear_enabled: false,
                ..c
            },
            false,
        )
        .unwrap();
        assert!(d.submit(0, 512, None, false).is_err());
        assert!(d.submit(8 * 512, 512, None, false).is_err());
        assert_eq!(d.submit(16 * 512, 512, None, false).unwrap(), vec![7; 512]);
        drop(d);
        std::fs::remove_dir_all(root).unwrap();
    }
}
