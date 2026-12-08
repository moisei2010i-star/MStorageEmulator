//! Read-only ext4 observer. RAID layout comes from the kernel, never guessed from stripe size.
use crate::{ext4, Config, Disk};
use serde_json::Value;
use std::{
    fs::File,
    io,
    os::{
        fd::AsRawFd,
        unix::fs::{FileExt, MetadataExt},
    },
    path::{Path, PathBuf},
    sync::Arc,
};
fn number(path: impl AsRef<Path>) -> Result<u64, String> {
    std::fs::read_to_string(path)
        .map_err(|e| e.to_string())?
        .trim()
        .parse::<u64>()
        .map_err(|e| e.to_string())
}
#[derive(Clone, Debug)]
pub struct Member {
    pub disk: usize,
    pub offset: u64,
    pub size: u64,
}
pub struct Layout {
    pub members: Vec<Member>,
    pub chunk: u64,
    pub bytes: u64,
}
impl Layout {
    pub fn position(&self, logical: u64) -> (usize, u64) {
        let stripe = logical / self.chunk;
        let m = &self.members[stripe as usize % self.members.len()];
        (
            m.disk,
            m.offset + (stripe / self.members.len() as u64) * self.chunk + logical % self.chunk,
        )
    }
    fn read(&self, files: &[&File], mut buf: &mut [u8], mut logical: u64) -> io::Result<()> {
        if logical
            .checked_add(buf.len() as u64)
            .is_none_or(|end| end > self.bytes)
        {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "RAID read outside volume",
            ));
        }
        while !buf.is_empty() {
            let n = buf.len().min((self.chunk - logical % self.chunk) as usize);
            let (d, off) = self.position(logical);
            files[d].read_exact_at(&mut buf[..n], off)?;
            buf = &mut buf[n..];
            logical += n as u64;
        }
        Ok(())
    }
    pub fn distribute(&self, logical: &[u8], configs: &[Config]) -> Result<Vec<Vec<u8>>, String> {
        let sector = configs[0].sector;
        if configs.iter().any(|c| c.sector != sector) || self.chunk % sector != 0 {
            return Err("Размеры логических секторов несовместимы".into());
        }
        let mut maps: Vec<_> = configs
            .iter()
            .map(|c| vec![0; ((c.capacity / c.sector + 7) / 8) as usize])
            .collect();
        for m in &self.members {
            set_range(&mut maps[m.disk], 0, m.offset / sector);
            set_range(
                &mut maps[m.disk],
                (m.offset + m.size) / sector,
                configs[m.disk].capacity / sector,
            );
        }
        let mut l = 0;
        while l < self.bytes / sector {
            let bytes = (self.bytes - l * sector).min(self.chunk);
            let (d, off) = self.position(l * sector);
            let dst = off / sector;
            let n = bytes / sector;
            if l % 8 == 0 && dst % 8 == 0 && n % 8 == 0 {
                maps[d][(dst / 8) as usize..((dst + n) / 8) as usize]
                    .copy_from_slice(&logical[(l / 8) as usize..((l + n) / 8) as usize]);
            } else {
                for k in 0..n {
                    if logical[((l + k) / 8) as usize] & (1 << ((l + k) % 8)) != 0 {
                        maps[d][((dst + k) / 8) as usize] |= 1 << ((dst + k) % 8);
                    }
                }
            }
            l += n;
        }
        Ok(maps)
    }
}
fn set_range(bits: &mut [u8], mut a: u64, b: u64) {
    while a < b && a % 8 != 0 {
        bits[(a / 8) as usize] |= 1 << (a % 8);
        a += 1;
    }
    let end = b / 8;
    if a / 8 < end {
        bits[(a / 8) as usize..end as usize].fill(255);
        a = end * 8;
    }
    while a < b {
        bits[(a / 8) as usize] |= 1 << (a % 8);
        a += 1;
    }
}
fn layout(files: &[&File], configs: &[Config], v: &Value) -> Result<Layout, String> {
    let devices = v["devices"]
        .as_array()
        .ok_or("Нет схемы подключённых устройств")?;
    if devices.len() != files.len() {
        return Err("Число устройств не совпадает с проектом".into());
    }
    for (i, d) in devices.iter().enumerate() {
        let index = d["index"].as_u64().ok_or("Некорректный номер NBD")?;
        if number(format!("/sys/class/block/nbd{index}/pid"))?
            != d["pid"].as_u64().ok_or("Не указан процесс NBD")?
            || number(format!("/sys/class/block/nbd{index}/size"))? * 512 != configs[i].capacity
        {
            return Err("Владелец устройства NBD изменился".into());
        }
    }
    if files.len() == 1 && v["raid"].is_null() {
        return Ok(Layout {
            members: vec![Member {
                disk: 0,
                offset: 0,
                size: configs[0].capacity,
            }],
            chunk: 65536,
            bytes: configs[0].capacity,
        });
    }
    let device = std::fs::canonicalize(v["raid"].as_str().ok_or("Не указано устройство RAID")?)
        .map_err(|e| e.to_string())?;
    let name = device
        .file_name()
        .ok_or("Некорректное устройство md")?
        .to_string_lossy();
    let base = PathBuf::from(format!("/sys/class/block/{name}"));
    if std::fs::read_to_string(base.join("md/level"))
        .map_err(|e| e.to_string())?
        .trim()
        != "raid0"
        || number(base.join("md/raid_disks"))? as usize != files.len()
    {
        return Err("Карта занятости поддерживает только RAID 0 текущего проекта".into());
    }
    let chunk = number(base.join("md/chunk_size"))?;
    if chunk < 4096 || chunk > 1024 * 1024 || !chunk.is_power_of_two() {
        return Err("Неподдерживаемый размер полосы RAID".into());
    }
    let mut members = vec![];
    let mut sizes = vec![];
    for (i, d) in devices.iter().enumerate() {
        let index = d["index"].as_u64().unwrap();
        let p = base.join(format!("md/dev-nbd{index}"));
        let slot = number(p.join("slot"))? as usize;
        let offset = number(p.join("offset"))? * 512;
        let size = number(p.join("size"))? * 1024;
        let size = size / chunk * chunk;
        if offset % configs[i].sector != 0
            || offset
                .checked_add(size)
                .is_none_or(|e| e > configs[i].capacity)
        {
            return Err("Некорректное смещение или размер компонента RAID".into());
        }
        members.push((
            slot,
            Member {
                disk: i,
                offset,
                size,
            },
        ));
        sizes.push(size);
    }
    members.sort_by_key(|m| m.0);
    if members.iter().enumerate().any(|(i, m)| i != m.0) || sizes.iter().any(|s| *s != sizes[0]) {
        return Err(
            "Карта занятости RAID с компонентами разных размеров пока не поддерживается".into(),
        );
    }
    let bytes = number(base.join("size"))? * 512;
    if bytes != sizes.iter().sum::<u64>() {
        return Err("Размер RAID не совпадает с раскладкой полос".into());
    }
    Ok(Layout {
        members: members.into_iter().map(|(_, m)| m).collect(),
        chunk,
        bytes,
    })
}
pub fn capture(
    disks: &[Arc<Disk>],
    configs: &[Config],
    request: &Value,
) -> Result<Vec<Vec<u8>>, String> {
    capture_files(
        &disks.iter().map(|d| &d.image).collect::<Vec<_>>(),
        configs,
        request,
    )
}
pub fn capture_files(
    files: &[&File],
    configs: &[Config],
    request: &Value,
) -> Result<Vec<Vec<u8>>, String> {
    if files.is_empty() || files.len() != configs.len() {
        return Err("Некорректные параметры анализа файловой системы".into());
    }
    let layout = layout(files, configs, request)?;
    let mount = request["mount"]
        .as_str()
        .ok_or("Нет смонтированного тома ext4")?;
    let dir = File::open(mount).map_err(|e| e.to_string())?;
    let device = if let Some(md) = request["raid"].as_str() {
        PathBuf::from(md)
    } else {
        PathBuf::from(format!(
            "/dev/nbd{}",
            request["devices"][0]["index"]
                .as_u64()
                .ok_or("Некорректный номер NBD")?
        ))
    };
    if dir.metadata().map_err(|e| e.to_string())?.dev()
        != std::fs::metadata(device).map_err(|e| e.to_string())?.rdev()
    {
        return Err("Точка монтирования больше не соответствует этому тому".into());
    }
    if unsafe { libc::syncfs(dir.as_raw_fd()) } != 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    let logical = ext4::allocation_from(
        |buf, offset| layout.read(files, buf, offset),
        layout.bytes,
        configs[0].sector,
    )?;
    layout.distribute(&logical, configs)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stripe_offset_slot_and_reserved_mapping() {
        let configs = vec![
            Config {
                capacity: 8192,
                sector: 512,
                ..Config::default()
            };
            2
        ];
        let layout = Layout {
            members: vec![
                Member {
                    disk: 1,
                    offset: 1024,
                    size: 4096,
                },
                Member {
                    disk: 0,
                    offset: 512,
                    size: 4096,
                },
            ],
            chunk: 1024,
            bytes: 8192,
        };
        let mut bits = vec![0u8; 2];
        bits[0] = (1 << 0) | (1 << 2) | (1 << 4);
        bits[1] = 1 << 7;
        let maps = layout.distribute(&bits, &configs).unwrap();
        for l in 0..16 {
            let (d, p) = layout.position(l * 512);
            assert_eq!(
                maps[d][(p / 512 / 8) as usize] & (1 << (p / 512 % 8)) != 0,
                bits[(l / 8) as usize] & (1 << (l % 8)) != 0
            )
        }
        assert_eq!(layout.position(0), (1, 1024));
        assert_eq!(layout.position(1024), (0, 512));
        assert_eq!(layout.position(2048), (1, 2048));
        assert_eq!(maps[0][0] & 1, 1);
        assert_eq!(maps[1][0] & 3, 3);
        assert_eq!(maps[0][1] & 0b11111110, 0b11111110);
    }
}
