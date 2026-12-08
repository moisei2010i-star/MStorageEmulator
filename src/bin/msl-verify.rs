//! Short real-data integration checks, using only freshly created temporary images.
use mstorage_emulator::{Config, Manifest, Project};
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
fn request(s: &mut UnixStream, cmd: u32, offset: u64, data: &[u8], length: usize) -> Vec<u8> {
    let mut h = vec![];
    h.extend(0x25609513u32.to_be_bytes());
    h.extend(cmd.to_be_bytes());
    h.extend(0x1234567890abcdefu64.to_be_bytes());
    h.extend(offset.to_be_bytes());
    h.extend((length as u32).to_be_bytes());
    s.write_all(&h).unwrap();
    if cmd & 0xffff == 1 {
        s.write_all(data).unwrap()
    }
    let mut reply = [0; 16];
    s.read_exact(&mut reply).unwrap();
    assert_eq!(&reply[..4], &0x67446698u32.to_be_bytes());
    assert_eq!(&reply[4..8], &0u32.to_be_bytes());
    assert_eq!(&reply[8..], &0x1234567890abcdefu64.to_be_bytes());
    let mut out = vec![];
    if cmd == 0 {
        out.resize(length, 0);
        s.read_exact(&mut out).unwrap()
    }
    out
}
fn project(path: PathBuf, count: usize) -> Project {
    Project::create(
        path,
        Manifest {
            version: 1,
            name: "Integration test".into(),
            disks: vec![
                Config {
                    capacity: 32 * 1024 * 1024,
                    sector: if std::env::args().any(|a| a == "--sector4k") {
                        4096
                    } else {
                        512
                    },
                    wear_enabled: std::env::args().any(|a| a == "--wear-model"),
                    wear_limit: 100000,
                    heads: if std::env::args().any(|a| a == "--heads8") {
                        8
                    } else {
                        1
                    },
                    rpm: if std::env::args().any(|a| a == "--kernel-slow") {
                        300.
                    } else {
                        7200.
                    },
                    ..Config::default()
                };
                count
            ],
            raid: count > 1,
            raid_level: None,
            stripe: 64,
        },
    )
    .unwrap()
}
struct Agent {
    child: std::process::Child,
    reader: std::io::BufReader<std::process::ChildStdout>,
    session: u32,
}
static AGENT: std::sync::OnceLock<std::sync::Mutex<Agent>> = std::sync::OnceLock::new();
fn helper(p: &Project, cmd: &str, initialize: bool) {
    helper_mode(p, cmd, initialize, false)
}
fn helper_mode(p: &Project, cmd: &str, initialize: bool, raw: bool) {
    use std::io::BufRead;
    let agent = AGENT.get_or_init(|| {
        let exe = std::env::current_exe()
            .unwrap()
            .with_file_name("mstorage-helper");
        let session = std::process::id();
        let mut child = Command::new("pkexec")
            .arg(exe)
            .arg("agent")
            .arg(session.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let reader = std::io::BufReader::new(child.stdout.take().unwrap());
        std::sync::Mutex::new(Agent {
            child,
            reader,
            session,
        })
    });
    let mut agent = agent.lock().unwrap();
    let input = serde_json::json!({"cmd":cmd,"sockets":p.disks.iter().map(|d|d.socket.to_str().unwrap()).collect::<Vec<_>>(),"raid":p.manifest.raid,"stripe":64,"initialize":initialize,"attach_only":raw});
    writeln!(agent.child.stdin.as_mut().unwrap(), "{input}").unwrap();
    let mut line = String::new();
    loop {
        line.clear();
        agent.reader.read_line(&mut line).unwrap();
        if line.is_empty() {
            break;
        }
        let event: serde_json::Value = serde_json::from_str(&line).unwrap();
        if event["event"] == "stage" {
            println!("{}", event["message"]);
            continue;
        }
        break;
    }
    println!("helper {cmd}: {line}");
    assert!(!line.is_empty(), "polkit authentication failed");
    assert!(
        serde_json::from_str::<serde_json::Value>(&line).unwrap()["ok"]
            .as_bool()
            .unwrap(),
        "helper failed"
    );
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--creation-failure-check") {
        let root = std::env::temp_dir().join(format!("msl05-rollback-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let existing = root.join("existing");
        std::fs::create_dir(&existing).unwrap();
        std::fs::write(existing.join("keep.bin"), b"user data").unwrap();
        let m = Manifest {
            version: 1,
            name: "Rollback".into(),
            disks: vec![Config::default()],
            raid: false,
            raid_level: None,
            stripe: 64,
        };
        assert!(Project::create(existing.clone(), m.clone()).is_err());
        assert_eq!(
            std::fs::read(existing.join("keep.bin")).unwrap(),
            b"user data"
        );
        // Inject an actual OS write failure in this disposable process only.
        unsafe {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            let limit = libc::rlimit {
                rlim_cur: 1048576,
                rlim_max: 1048576,
            };
            assert_eq!(libc::setrlimit(libc::RLIMIT_FSIZE, &limit), 0);
        }
        let new = root.join("failed");
        assert!(Project::create(new.clone(), m).is_err());
        assert!(
            !new.exists(),
            "A failed creation must remove its own partial images"
        );
        assert_eq!(
            std::fs::read(existing.join("keep.bin")).unwrap(),
            b"user data"
        );
        println!("PASS: injected image-creation failure rolls back; existing user directory and data preserved");
        std::fs::remove_dir_all(root).unwrap();
        return;
    }
    if let Some(at) = args.iter().position(|a| a == "--reopen-check") {
        let p = Project::open(PathBuf::from(&args[at + 1])).unwrap();
        helper(&p, "connect", false);
        let mount = PathBuf::from(format!(
            "/run/media/msl05-{}-{}",
            unsafe { libc::getuid() },
            std::process::id()
        ));
        let expected: Vec<u8> = (0..256 * 1024)
            .map(|i| ((i * 37 + 11) % 253) as u8)
            .collect();
        assert_eq!(
            std::fs::read(mount.join("integrity-test.bin")).unwrap(),
            expected
        );
        helper(&p, "disconnect", false);
        println!("PASS: {} HDD RAID project reopened, assembled without udev alias wait, original file preserved, safely disconnected",p.disks.len());
        return;
    }
    if args.iter().any(|a| a == "--udev-check") {
        let path = std::env::temp_dir().join(format!("msl05-udev-{}", std::process::id()));
        let p = Project::create(
            path.clone(),
            Manifest {
                version: 1,
                name: "Slow HDD udev regression".into(),
                disks: vec![
                    Config {
                        capacity: 8 * 1048576,
                        rpm: 300.,
                        ..Config::default()
                    };
                    50
                ],
                raid: true,
                raid_level: None,
                stripe: 64,
            },
        )
        .unwrap();
        let started = Instant::now();
        helper_mode(&p, "connect", false, true);
        println!(
            "50 HDD at300RPM attached in {:.2}s without waiting for global udev probes",
            started.elapsed().as_secs_f64()
        );
        let workers: Vec<_> = p
            .disks
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let d = d.clone();
                std::thread::spawn(move || {
                    let bytes = vec![i as u8; 512];
                    d.submit(0, 512, Some(bytes.clone()), false).unwrap();
                    assert_eq!(d.submit(0, 512, None, false).unwrap(), bytes);
                })
            })
            .collect();
        for worker in workers {
            worker.join().unwrap();
        }
        helper_mode(&p, "disconnect", false, true);
        println!("PASS: 50 slow HDD attach, actual write/read and safe detach; no global udev settle. {}",path.display());
        return;
    }
    if let Some(at) = args.iter().position(|arg| arg == "--raw-server") {
        let path = PathBuf::from(args.get(at + 1).expect("temporary project path"));
        let p = project(path.clone(), 1);
        let request = serde_json::json!({"cmd":"connect","sockets":[p.disks[0].socket],"raid":false,"stripe":64,"initialize":false,"attach_only":true});
        std::fs::write(path.join("connection.json"), request.to_string()).unwrap();
        println!("Raw NBD test server: {}", path.display());
        while !path.join("done").exists() {
            std::thread::sleep(Duration::from_millis(100));
        }
        return;
    }
    if let Some(at) = args
        .iter()
        .position(|s| s == "--allocation" || s == "--allocation-cycle")
    {
        let path = PathBuf::from(args.get(at + 1).expect("project path"));
        let manifest: Manifest =
            serde_json::from_slice(&std::fs::read(path.join("project.json")).unwrap()).unwrap();
        let storage: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path.join("volume.json")).unwrap()).unwrap();
        let storage = &storage["data"];
        let files: Vec<_> = (0..manifest.disks.len())
            .map(|i| std::fs::File::open(path.join(format!("disk-{i}.img"))).unwrap())
            .collect();
        let refs: Vec<_> = files.iter().collect();
        let capture = || {
            let maps =
                mstorage_emulator::fsmap::capture_files(&refs, &manifest.disks, storage)
                    .unwrap();
            let used: Vec<u64> = maps
                .iter()
                .zip(&manifest.disks)
                .map(|(map, c)| map.iter().map(|b| b.count_ones() as u64).sum::<u64>() * c.sector)
                .collect();
            println!(
                "Allocated bytes per HDD: {used:?}; total={}",
                used.iter().sum::<u64>()
            );
            used.iter().sum::<u64>()
        };
        let before = capture();
        if args[at] == "--allocation-cycle" {
            let test = PathBuf::from(storage["mount"].as_str().unwrap())
                .join(format!(".msl-allocation-test-{}", std::process::id()));
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&test)
                .unwrap();
            f.write_all(&vec![0x5a; 2 * 1024 * 1024]).unwrap();
            f.sync_all().unwrap();
            drop(f);
            let after_write = capture();
            std::fs::remove_file(&test).unwrap();
            let after_delete = capture();
            assert!(after_write >= before + 2 * 1024 * 1024);
            assert!(after_delete + 2 * 1024 * 1024 <= after_write);
            println!("PASS: mounted RAID ext4 allocation grows on actual write and shrinks on deletion; no user files modified");
        }
        return;
    }
    let wide = args.iter().any(|a| a == "--kernel-wide");
    let slow = args.iter().any(|a| a == "--kernel-slow");
    let kernel = wide || slow || args.iter().any(|a| a == "--kernel");
    let root = std::env::temp_dir().join(format!("msl05-05-verify-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    if std::env::args().any(|a| a == "--scale") {
        for count in [41, 64] {
            let p = project(root.join(format!("scale-{count}")), count);
            let workers: Vec<_> = p
                .disks
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    let d = d.clone();
                    std::thread::spawn(move || {
                        let bytes = vec![i as u8; 512];
                        d.submit(0, 512, Some(bytes.clone()), false).unwrap();
                        assert_eq!(d.submit(0, 512, None, false).unwrap(), bytes);
                    })
                })
                .collect();
            for w in workers {
                w.join().unwrap();
            }
            assert!(p.disks.iter().all(|d| d.state.lock().unwrap().ops == 2));
            let reopen_path = p.path.clone();
            drop(p);
            let p = Project::open(reopen_path).unwrap();
            for (i, d) in p.disks.iter().enumerate() {
                assert_eq!(d.submit(0, 512, None, false).unwrap(), vec![i as u8; 512]);
            }
            println!(
                "PASS: {count} independent HDD workers, images, queues and real write/read. {}
{}",
                p.path.display(),
                std::fs::read_to_string("/proc/self/status")
                    .unwrap()
                    .lines()
                    .filter(|l| l.starts_with("VmRSS:") || l.starts_with("Threads:"))
                    .collect::<Vec<_>>()
                    .join("; ")
            );
        }
        return;
    }
    let path = root.join("single");
    let p = project(path.clone(), 1);
    let disk = &p.disks[0];
    let mut s = UnixStream::connect(&disk.socket).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let mut handshake = [0; 24];
    s.read_exact(&mut handshake).unwrap();
    assert_eq!(&handshake[..8], b"MSL05R01");
    assert_eq!(
        u64::from_be_bytes(handshake[8..16].try_into().unwrap()),
        32 * 1024 * 1024
    );
    let bytes: Vec<u8> = (0..16384).map(|i| ((i * 31 + 17) % 251) as u8).collect();
    let start = Instant::now();
    request(&mut s, 0x10001, 1024 * 1024, &bytes, bytes.len());
    assert!(start.elapsed().as_secs_f64() >= 0.001);
    assert_eq!(request(&mut s, 0, 1024 * 1024, &[], bytes.len()), bytes);
    request(&mut s, 3, 0, &[], 0);
    assert!(disk.bits.lock().unwrap().iter().any(|v| *v != 0));
    let snap = disk.snapshot();
    assert_eq!(snap["written"], bytes.len());
    assert_eq!(snap["read"], bytes.len());
    assert_eq!(snap["ops"], 2);
    drop(s);
    std::thread::sleep(Duration::from_millis(120));
    drop(p);
    let p = Project::open(path.clone()).unwrap();
    assert_eq!(
        p.disks[0]
            .submit(1024 * 1024, bytes.len(), None, false)
            .unwrap(),
        bytes
    );
    assert!(p.disks[0].bits.lock().unwrap().iter().any(|v| *v != 0));
    assert!(
        Project::open(path).is_err(),
        "Image locking must prevent concurrent opens"
    );
    println!("PASS: raw NBD READ, WRITE/FUA, FLUSH; physical completion delay; bitmap, image and project persistence; exclusive locking.");
    drop(p);
    if kernel {
        for count in if wide {
            vec![65]
        } else if slow {
            vec![50]
        } else {
            vec![1, 2]
        } {
            let path = root.join(format!("kernel-{count}"));
            let p = project(path.clone(), count);
            helper(&p, "connect", true);
            let mount = PathBuf::from(format!(
                "/run/media/msl05-{}-{}",
                unsafe { libc::getuid() },
                AGENT.get().unwrap().lock().unwrap().session
            ));
            let target = mount.join("integrity-test.bin");
            let data: Vec<u8> = (0..256 * 1024)
                .map(|i| ((i * 37 + 11) % 253) as u8)
                .collect();
            let mut f = std::fs::File::create(&target).unwrap();
            f.write_all(&data).unwrap();
            f.sync_all().unwrap();
            drop(f);
            assert_eq!(std::fs::read(&target).unwrap(), data);
            helper(&p, "disconnect", false);
            assert!(p.disks.iter().all(|d| d.state.lock().unwrap().written > 0));
            drop(p);
            let p = Project::open(path).unwrap();
            helper(&p, "connect", false);
            assert_eq!(std::fs::read(&target).unwrap(), data);
            helper(&p, "disconnect", false);
            println!("PASS: kernel NBD, ext4 mount, file copy/read, disconnect, project reopen, remount; HDD count={count}");
        }
    }
    println!("Test images retained at {}", root.display());
}
