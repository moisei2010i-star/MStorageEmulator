//! Exact, bounded logical-sector inspection. One returned flag is one LBA.
use crate::{disk::Access, Disk};
use serde_json::{json, Value};
use std::time::Instant;

pub fn window(disk: &Disk, allocation: Option<&[u8]>, request: &Value) -> Value {
    let g = &disk.geometry;
    let first = request["first"].as_u64().unwrap_or(0).min(g.sectors - 1);
    let count = request["count"]
        .as_u64()
        .unwrap_or(512)
        .clamp(1, 8192)
        .min(g.sectors - first);
    let end = first + count;
    let mut flags: Vec<u8> = {
        let bits = disk.bits.lock().unwrap();
        (first..end)
            .map(|l| {
                let written = (bits[(l / 8) as usize] >> (l % 8)) & 1;
                let allocated =
                    allocation.map_or(0, |b| ((b[(l / 8) as usize] >> (l % 8)) & 1) * 2);
                written | allocated
            })
            .collect()
    };
    let now = Instant::now();
    let lifetime = request["seconds"].as_f64().unwrap_or(10.).clamp(1., 30.);
    let (mut events, sector_bytes) = {
        let state = disk.state.lock().unwrap();
        let mut events: Vec<_> = state
            .recent
            .iter()
            .rev()
            .filter(|e| {
                now.saturating_duration_since(e.started).as_secs_f64() < e.seconds + lifetime
            })
            .cloned()
            .collect();
        events.reverse();
        if matches!(state.phase.as_str(), "read" | "write") && state.count > 0 {
            events.push(Access {
                head: 0,
                lba: state.active,
                sectors: state.count,
                write: state.phase == "write",
                started: state.phase_start,
                seconds: state
                    .phase_end
                    .duration_since(state.phase_start)
                    .as_secs_f64(),
            });
        }
        (events, state.config.sector)
    };
    events.extend(disk.active_accesses());
    for event in events.drain(..) {
        let (expired, completed) = event.visible_sectors(now, lifetime);
        let from = (event.lba + expired).max(first);
        let to = (event.lba + completed).min(end);
        for l in from..to {
            flags[(l - first) as usize] =
                (flags[(l - first) as usize] & 3) | if event.write { 8 } else { 4 };
        }
    }
    let (t0, _, _) = g.locate(first);
    let (t1, _, _) = g.locate(end - 1);
    let tracks: Vec<_> = (t0..=t1)
        .map(|t| json!({"track":t,"first":g.starts[t],"count":g.counts[t],"radius":g.radii[t]}))
        .collect();
    let health = disk.health.lock().unwrap();
    let damage: Vec<_> = (first..end).map(|l| health.severity(l)).collect();
    let rewrites: Vec<_> = (first..end).map(|l| health.cycles(l)).collect();
    json!({"damage":damage,"rewrites":rewrites,"first":first,"total":g.sectors,"bytes":sector_bytes,"flags":flags,"tracks":tracks,"filesystemAvailable":allocation.is_some()})
}
fn scan(bits: &[u8], first: u64, end: u64) -> Option<u64> {
    if first >= end {
        return None;
    }
    let byte = (first / 8) as usize;
    for (i, &b) in bits[byte..((end + 7) / 8) as usize].iter().enumerate() {
        let b = if i == 0 {
            b & (0xffu8 << (first % 8))
        } else {
            b
        };
        if b != 0 {
            let l = (byte + i) as u64 * 8 + b.trailing_zeros() as u64;
            if l < end {
                return Some(l);
            }
        }
    }
    None
}
pub fn next_written(disk: &Disk, from: u64) -> Value {
    let bits = disk.bits.lock().unwrap();
    let total = disk.geometry.sectors;
    let from = from.min(total);
    let found = scan(&bits, from, total).or_else(|| scan(&bits, 0, from));
    json!({"found":found.is_some(),"lba":found,"wrapped":found.is_some_and(|l|l<from)})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_written_sector_is_individually_visible_at_every_address() {
        for bytes in [512, 4096] {
            let root = std::env::temp_dir().join(format!(
                "msl05-sector-inspection-{}-{bytes}",
                std::process::id()
            ));
            std::fs::create_dir(&root).unwrap();
            let disk = Disk::open(
                &root,
                0,
                crate::Config {
                    capacity: 8 * 1048576,
                    sector: bytes,
                    density: 1e9,
                    ..crate::Config::default()
                },
                true,
            )
            .unwrap();
            let total = disk.geometry.sectors;
            let written = [0, 7, 8, 1023, total - 1];
            for &l in &written {
                disk.submit(
                    l * bytes,
                    bytes as usize,
                    Some(vec![0x6d; bytes as usize]),
                    false,
                )
                .unwrap();
            }
            for first in (0..total).step_by(1024) {
                let view = window(&disk, None, &json!({"first":first,"count":1024}));
                for (i, flag) in view["flags"].as_array().unwrap().iter().enumerate() {
                    assert_eq!(
                        flag.as_u64().unwrap() & 1,
                        if written.contains(&(first + i as u64)) {
                            1
                        } else {
                            0
                        },
                        "sector {first}+{i}"
                    );
                }
            }
            let mut allocation = vec![0; ((total + 7) / 8) as usize];
            allocation[1] = 1;
            let separate = window(&disk, Some(&allocation), &json!({"first":7,"count":3}));
            assert_eq!(
                separate["flags"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_u64().unwrap() & 3)
                    .collect::<Vec<_>>(),
                vec![1, 3, 0]
            );
            assert_eq!(next_written(&disk, 9)["lba"], 1023);
            assert_eq!(next_written(&disk, total)["lba"], 0);
            let last = window(&disk, None, &json!({"first":total-1,"count":8192}));
            assert_eq!(last["flags"].as_array().unwrap().len(), 1);
            assert_eq!(last["tracks"][0]["first"], 0);
            drop(disk);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
}
