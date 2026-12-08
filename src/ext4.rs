//! Read-only ext4 allocation analysis over either an image or a RAID logical view.
use std::{fs::File, os::unix::fs::FileExt};
fn u16at(b: &[u8], p: usize) -> u16 {
    u16::from_le_bytes(b[p..p + 2].try_into().unwrap())
}
fn u32at(b: &[u8], p: usize) -> u32 {
    u32::from_le_bytes(b[p..p + 4].try_into().unwrap())
}
pub fn allocation(f: &File, capacity: u64, sector: u64) -> Result<Vec<u8>, String> {
    allocation_from(|buf, offset| f.read_exact_at(buf, offset), capacity, sector)
}
pub fn allocation_from(
    mut read: impl FnMut(&mut [u8], u64) -> std::io::Result<()>,
    capacity: u64,
    sector: u64,
) -> Result<Vec<u8>, String> {
    let mut sb = [0; 1024];
    read(&mut sb, 1024).map_err(|e| e.to_string())?;
    if u16at(&sb, 56) != 0xef53 {
        return Err("В образе нет целой файловой системы ext4. Для других ФС доступна история записей и тепловая карта".into());
    }
    let shift = u32at(&sb, 24);
    if shift > 6 {
        return Err("Размер блока ext4 не поддерживается анализатором".into());
    }
    let bs = 1024u64 << shift;
    let incompat = u32at(&sb, 96);
    let ro = u32at(&sb, 100);
    if incompat & 0x10 != 0 || ro & 0x200 != 0 {
        return Err("Анализ занятости ext4 с meta_bg или bigalloc пока не поддерживается".into());
    }
    let wide = incompat & 0x80 != 0;
    let blocks = u32at(&sb, 4) as u64
        + if wide {
            (u32at(&sb, 336) as u64) << 32
        } else {
            0
        };
    let first = u32at(&sb, 20) as u64;
    let per = u32at(&sb, 32) as u64;
    if per == 0 || per > bs * 8 || blocks > capacity / bs || blocks <= first || bs < sector {
        return Err("Некорректная геометрия ext4".into());
    }
    let groups = (blocks - first + per - 1) / per;
    if groups > 1000000 {
        return Err("Слишком много групп блоков ext4".into());
    }
    let desc = if wide { u16at(&sb, 254) as usize } else { 32 };
    if desc < 32 || desc > bs as usize || wide && desc < 64 {
        return Err("Некорректные дескрипторы ext4".into());
    }
    let inode_size = u16at(&sb, 88) as u64;
    if inode_size < 128 || inode_size > bs {
        return Err("Некорректный размер inode ext4".into());
    }
    let itable = (u32at(&sb, 40) as u64 * inode_size + bs - 1) / bs;
    let mut allocated = vec![0u8; ((capacity / sector + 7) / 8) as usize];
    let mut mark = |block: u64| {
        if block < blocks {
            let start = block * bs / sector;
            for l in start..start + bs / sector {
                allocated[(l / 8) as usize] |= 1 << (l % 8)
            }
        }
    };
    let mut descriptors = vec![];
    for group in 0..groups {
        let mut d = vec![0; desc];
        read(&mut d, (first + 1) * bs + group * desc as u64).map_err(|e| e.to_string())?;
        descriptors.push(d)
    }
    for (group, d) in descriptors.iter().enumerate() {
        let group = group as u64;
        let bitmap = u32at(d, 0) as u64 + if wide { (u32at(d, 32) as u64) << 32 } else { 0 };
        if bitmap >= blocks {
            return Err("Карта занятости выходит за границы файловой системы".into());
        }
        if u16at(d, 18) & 2 == 0 {
            let mut map = vec![0; bs as usize];
            read(&mut map, bitmap * bs).map_err(|e| e.to_string())?;
            for bit in 0..per.min(blocks - first - group * per) {
                if map[(bit / 8) as usize] & (1 << (bit % 8)) != 0 {
                    mark(first + group * per + bit)
                }
            }
        }
    }
    // Reconstruct implicit metadata allocations in BLOCK_UNINIT groups (including flex_bg).
    if first == 1 {
        mark(0)
    }
    let reserved = u16at(&sb, 206) as u64;
    let gdblocks = (groups * desc as u64 + bs - 1) / bs;
    fn power(mut n: u64, b: u64) -> bool {
        if n == 0 {
            return false;
        }
        while n % b == 0 {
            n /= b
        }
        n == 1
    }
    for group in 0..groups {
        let sparse2 = u32at(&sb, 92) & 0x200 != 0;
        let backup = if sparse2 {
            group == 0 || group == u32at(&sb, 588) as u64 || group == u32at(&sb, 592) as u64
        } else {
            ro & 1 == 0
                || group == 0
                || group == 1
                || power(group, 3)
                || power(group, 5)
                || power(group, 7)
        };
        if backup {
            let start = first + group * per;
            for b in start..start + 1 + gdblocks + reserved {
                mark(b)
            }
        }
    }
    for d in &descriptors {
        for low in [0, 4] {
            let block = u32at(d, low) as u64
                + if wide {
                    (u32at(d, low + 32) as u64) << 32
                } else {
                    0
                };
            mark(block)
        }
        let table = u32at(d, 8) as u64 + if wide { (u32at(d, 40) as u64) << 32 } else { 0 };
        if table + itable > blocks {
            return Err("Таблица inode выходит за границы файловой системы".into());
        }
        for b in table..table + itable {
            mark(b)
        }
    }
    Ok(allocated)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ext4_bitmap_matches_free_count() {
        let path = std::env::temp_dir().join(format!("msl05-ext4-{}.img", std::process::id()));
        let f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        f.set_len(32 * 1024 * 1024).unwrap();
        let out = std::process::Command::new("/usr/bin/mkfs.ext4")
            .args([
                "-q",
                "-E",
                "lazy_itable_init=0,lazy_journal_init=0,nodiscard",
            ])
            .arg(&path)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let bits = allocation(&f, 32 * 1024 * 1024, 512).unwrap();
        let mut sb = [0; 1024];
        f.read_exact_at(&mut sb, 1024).unwrap();
        let bs = 1024u64 << u32at(&sb, 24);
        let blocks = u32at(&sb, 4) as u64;
        let free = u32at(&sb, 12) as u64;
        let used_sectors: u64 = bits.iter().map(|b| b.count_ones() as u64).sum();
        assert_eq!(used_sectors * 512, (blocks - free) * bs);
        std::fs::remove_file(path).unwrap();
    }
}
