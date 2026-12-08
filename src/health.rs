//! Persistent, sparse file-backed media model. No per-sector heap objects.
use crate::{Config, Geometry};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::{Path, PathBuf},
};
const HEADER: usize = 8192;
pub const ROWS: usize = 48;
pub const COLS: usize = 96;
const MAGIC: &[u8; 8] = b"MSLHLT01";
#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Cell {
    cycles: u32,
    damage: u8,
    reserved: [u8; 3],
}
pub struct Health {
    path: PathBuf,
    sectors: u64,
    sector: u64,
    map: Option<Map>,
}
struct Map {
    file: File,
    ptr: *mut u8,
    len: usize,
    seed: u64,
    bad: u64,
    touched: u64,
    revision: u64,
    dirty_start: usize,
    dirty_end: usize,
    header_dirty: bool,
}
// Access to the mapping is exclusively protected by Disk::health's mutex.
unsafe impl Send for Map {}
impl Drop for Map {
    fn drop(&mut self) {
        unsafe {
            libc::munmap(self.ptr.cast(), self.len);
        }
    }
}
fn io(e: std::io::Error) -> String {
    format!("Файл здоровья секторов: {e}")
}
fn hash(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58476d1ce4e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
impl Map {
    fn cell(&self, l: u64) -> Cell {
        let mut c = unsafe {
            self.ptr
                .add(HEADER + l as usize * 8)
                .cast::<Cell>()
                .read_unaligned()
        };
        c.cycles = u32::from_le(c.cycles);
        c
    }
    fn set(&mut self, l: u64, mut c: Cell, g: &Geometry) {
        let old = self.cell(l);
        if old.cycles == c.cycles && old.damage == c.damage {
            return;
        }
        if old.cycles == 0 && old.damage == 0 {
            self.touched += 1;
        }
        if old.damage < 100 && c.damage >= 100 {
            self.bad += 1;
        }
        let damage = c.damage;
        c.cycles = c.cycles.to_le();
        let off = HEADER + l as usize * 8;
        unsafe {
            self.ptr.add(off).cast::<Cell>().write_unaligned(c);
        }
        let (t, sec, _) = g.locate(l);
        let rows = ROWS.min(g.counts.len());
        let row = ((t + 1) * rows - 1) / g.counts.len();
        let col = (sec * COLS as u64 / g.counts[t]) as usize;
        unsafe {
            let p = self.ptr.add(256 + row * COLS + col.min(COLS - 1));
            *p = (*p).max(damage);
        }
        self.revision += 1;
        self.header_dirty = true;
        self.dirty_start = self.dirty_start.min(off);
        self.dirty_end = self.dirty_end.max(off + 8);
    }
    fn threshold(&self, l: u64, c: &Config) -> u64 {
        let base = c.wear_limit as u64;
        let delta = base * c.wear_spread as u64 / 100;
        let spread = if delta > 0 {
            hash(l ^ self.seed) % (2 * delta + 1)
        } else {
            0
        };
        base.saturating_sub(delta).saturating_add(spread).max(1)
    }
    fn predicted(&self, l: u64, rewrite: bool, c: &Config) -> Cell {
        let mut cell = self.cell(l);
        if rewrite && c.wear_enabled && cell.damage < 100 {
            cell.cycles = cell.cycles.saturating_add(1);
            cell.damage = cell
                .damage
                .max(((cell.cycles as u64 * 100 / self.threshold(l, c)).min(100)) as u8);
        }
        cell
    }
    fn sync(&mut self) -> Result<(), String> {
        if !self.header_dirty && self.dirty_end <= self.dirty_start {
            return Ok(());
        }
        if self.header_dirty {
            unsafe {
                for (off, value) in [(40, self.bad), (48, self.touched), (56, self.revision)] {
                    std::ptr::copy_nonoverlapping(
                        value.to_le_bytes().as_ptr(),
                        self.ptr.add(off),
                        8,
                    );
                }
            }
            if unsafe { libc::msync(self.ptr.cast(), HEADER, libc::MS_SYNC) } != 0 {
                return Err(io(std::io::Error::last_os_error()));
            }
        }
        if self.dirty_end > self.dirty_start {
            let start = self.dirty_start / 4096 * 4096;
            let end = (self.dirty_end + 4095) / 4096 * 4096;
            if unsafe {
                libc::msync(
                    self.ptr.add(start).cast(),
                    end.min(self.len) - start,
                    libc::MS_SYNC,
                )
            } != 0
            {
                return Err(io(std::io::Error::last_os_error()));
            }
        }
        self.file.sync_data().map_err(io)?;
        self.header_dirty = false;
        self.dirty_start = usize::MAX;
        self.dirty_end = 0;
        Ok(())
    }
}
impl Health {
    pub fn open(
        dir: &Path,
        id: usize,
        sectors: u64,
        sector: u64,
        enabled: bool,
    ) -> Result<Self, String> {
        let mut h = Self {
            path: dir.join(format!("disk-{id}.health")),
            sectors,
            sector,
            map: None,
        };
        if enabled || h.path.exists() {
            h.ensure()?;
        }
        Ok(h)
    }
    pub fn ensure(&mut self) -> Result<(), String> {
        if self.map.is_some() {
            return Ok(());
        }
        let new = !self.path.exists();
        let mut f = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(new)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&self.path)
            .map_err(io)?;
        if !f.metadata().map_err(io)?.is_file() {
            return Err("Карта здоровья должна быть обычным файлом".into());
        }
        let len = HEADER
            + (self.sectors as usize)
                .checked_mul(8)
                .ok_or("Слишком большая карта здоровья")?;
        let mut header = vec![0; HEADER];
        if new {
            f.set_len(len as u64).map_err(io)?;
            header[..8].copy_from_slice(MAGIC);
            header[8..16].copy_from_slice(&self.sectors.to_le_bytes());
            header[16..24].copy_from_slice(&self.sector.to_le_bytes());
            let seed = hash(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos() as u64,
            );
            header[24..32].copy_from_slice(&seed.to_le_bytes());
            f.write_all(&header).map_err(io)?;
            f.sync_all().map_err(io)?;
        } else {
            f.read_exact(&mut header).map_err(io)?;
            if &header[..8] != MAGIC
                || u64::from_le_bytes(header[8..16].try_into().unwrap()) != self.sectors
                || u64::from_le_bytes(header[16..24].try_into().unwrap()) != self.sector
                || f.metadata().map_err(io)?.len() != len as u64
            {
                return Err("Карта здоровья повреждена или не совпадает с геометрией HDD".into());
            }
        }
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                f.as_raw_fd(),
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            return Err(io(std::io::Error::last_os_error()));
        }
        let n = |off| u64::from_le_bytes(header[off..off + 8].try_into().unwrap());
        self.map = Some(Map {
            file: f,
            ptr: ptr.cast(),
            len,
            seed: n(24),
            bad: n(40),
            touched: n(48),
            revision: n(56),
            dirty_start: usize::MAX,
            dirty_end: 0,
            header_dirty: false,
        });
        Ok(())
    }
    pub fn plan(
        &mut self,
        first: u64,
        count: u64,
        write: bool,
        bits: &[u8],
        c: &Config,
    ) -> Result<(Option<u64>, u8), String> {
        if c.wear_enabled {
            self.ensure()?;
        }
        let Some(m) = &self.map else {
            return Ok((None, 0));
        };
        let mut retry = 0;
        for l in first..first + count {
            let rewrite = write && (bits[(l / 8) as usize] >> (l % 8)) & 1 != 0;
            let cell = m.predicted(l, rewrite, c);
            if cell.damage >= c.weak_start {
                retry = c.weak_retries;
            }
            if cell.damage >= 100 {
                return Ok((Some(l), retry));
            }
        }
        Ok((None, retry))
    }
    pub fn record(
        &mut self,
        first: u64,
        count: u64,
        bits_before: &[u8],
        c: &Config,
        g: &Geometry,
    ) -> Result<(), String> {
        if !c.wear_enabled {
            return Ok(());
        }
        self.ensure()?;
        let m = self.map.as_mut().unwrap();
        for l in first..first + count {
            let rewrite = (bits_before[(l / 8) as usize] >> (l % 8)) & 1 != 0;
            let cell = m.predicted(l, rewrite, c);
            m.set(l, cell, g);
        }
        Ok(())
    }
    pub fn inject(
        &mut self,
        first: u64,
        count: u64,
        damage: u8,
        g: &Geometry,
    ) -> Result<(), String> {
        if first >= self.sectors
            || count == 0
            || count > 1_000_000
            || count > self.sectors - first
            || damage > 100
        {
            return Err(
                "Диапазон повреждения: внутри HDD, от 1 до 1 000 000 секторов; степень 0–100%"
                    .into(),
            );
        }
        self.ensure()?;
        let m = self.map.as_mut().unwrap();
        for l in first..first + count {
            let mut cell = m.cell(l);
            cell.damage = cell.damage.max(damage);
            m.set(l, cell, g);
        }
        m.sync()
    }
    pub fn range_healthy(&self, first: u64, count: u64) -> bool {
        self.map
            .as_ref()
            .is_none_or(|m| (first..first + count).all(|l| m.cell(l).damage == 0))
    }
    pub fn severity(&self, l: u64) -> u8 {
        self.map.as_ref().map_or(0, |m| m.cell(l).damage)
    }
    pub fn cycles(&self, l: u64) -> u32 {
        self.map.as_ref().map_or(0, |m| m.cell(l).cycles)
    }
    pub fn summary(&self) -> serde_json::Value {
        self.map.as_ref().map_or_else(
            || serde_json::json!({"bad":0,"touched":0,"revision":0}),
            |m| serde_json::json!({"bad":m.bad,"touched":m.touched,"revision":m.revision}),
        )
    }
    pub fn tiles(&self) -> Vec<u8> {
        self.map.as_ref().map_or_else(
            || vec![0; ROWS * COLS],
            |m| unsafe { std::slice::from_raw_parts(m.ptr.add(256), ROWS * COLS).to_vec() },
        )
    }
    pub fn sync(&mut self) -> Result<(), String> {
        if let Some(m) = &mut self.map {
            m.sync()
        } else {
            Ok(())
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sparse_persistence_and_wear() {
        let root = std::env::temp_dir().join(format!("msl05-health-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let c = Config {
            capacity: 8 * 1048576,
            wear_enabled: true,
            wear_limit: 4,
            wear_spread: 0,
            ..Config::default()
        };
        let g = Geometry::new(&c).unwrap();
        let mut h = Health::open(&root, 0, g.sectors, c.sector, true).unwrap();
        let mut bits = vec![0; ((g.sectors + 7) / 8) as usize];
        h.record(0, 1, &bits, &c, &g).unwrap();
        assert_eq!(h.cycles(0), 0);
        bits[0] = 1;
        for expected in [25, 50, 75, 100] {
            h.record(0, 1, &bits, &c, &g).unwrap();
            assert_eq!(h.severity(0), expected);
        }
        h.inject(g.sectors - 1, 1, 100, &g).unwrap();
        h.sync().unwrap();
        drop(h);
        let h = Health::open(&root, 0, g.sectors, c.sector, false).unwrap();
        assert_eq!(h.cycles(0), 4);
        assert_eq!(h.severity(g.sectors - 1), 100);
        assert_eq!(h.summary()["bad"], 2);
        assert_eq!(*h.tiles().iter().max().unwrap(), 100);
        drop(h);
        std::fs::remove_dir_all(root).unwrap();
    }
}
