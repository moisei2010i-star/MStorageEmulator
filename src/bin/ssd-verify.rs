//! Only fresh temporary SSDs. Never opens existing projects or VM images.
use mstorage_emulator::{
    block::BlockDevice,
    ssd::{Config, Ssd},
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    ffi::{CStr, CString},
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};
fn call(v: Value) -> Value {
    let input = CString::new(v.to_string()).unwrap();
    unsafe {
        let ptr = mstorage_emulator::msl_command(input.as_ptr());
        let out: Value = serde_json::from_slice(CStr::from_ptr(ptr).to_bytes()).unwrap();
        mstorage_emulator::msl_free(ptr);
        assert_eq!(out["ok"], true, "{out}");
        out["data"].clone()
    }
}
fn request(
    s: &mut UnixStream,
    cmd: u32,
    off: u64,
    len: usize,
    data: &[u8],
    expected_errno: u32,
) -> Vec<u8> {
    let mut h = vec![];
    h.extend(0x25609513u32.to_be_bytes());
    h.extend(cmd.to_be_bytes());
    h.extend(17u64.to_be_bytes());
    h.extend(off.to_be_bytes());
    h.extend((len as u32).to_be_bytes());
    s.write_all(&h).unwrap();
    if cmd & 0xffff == 1 {
        s.write_all(data).unwrap();
    }
    let mut reply = [0; 16];
    s.read_exact(&mut reply).unwrap();
    assert_eq!(&reply[..4], &0x67446698u32.to_be_bytes());
    assert_eq!(
        u32::from_be_bytes(reply[4..8].try_into().unwrap()),
        expected_errno
    );
    assert_eq!(&reply[8..], &17u64.to_be_bytes());
    let mut out = vec![];
    if cmd == 0 && expected_errno == 0 {
        out.resize(len, 0);
        s.read_exact(&mut out).unwrap();
    }
    out
}
fn active() -> BTreeMap<String, String> {
    std::fs::read_dir("/sys/class/block")
        .unwrap()
        .flatten()
        .filter_map(|d| {
            let n = d.file_name().to_string_lossy().into_owned();
            if !n.starts_with("nbd") {
                return None;
            }
            std::fs::read_to_string(d.path().join("pid"))
                .ok()
                .map(|p| (n, p))
        })
        .collect()
}
struct Agent {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}
impl Agent {
    fn new() -> Self {
        let exe = std::env::current_exe()
            .unwrap()
            .with_file_name("mstorage-helper");
        let mut child = Command::new("pkexec")
            .arg(exe)
            .arg("agent")
            .arg(std::process::id().to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            input,
            output,
        }
    }
    fn ask(&mut self, v: Value) -> Value {
        writeln!(self.input.as_mut().unwrap(), "{v}").unwrap();
        loop {
            let mut line = String::new();
            assert!(
                self.output.read_line(&mut line).unwrap() > 0,
                "helper closed (polkit?)"
            );
            let out: Value = serde_json::from_str(&line).unwrap();
            if out["event"] == "stage" {
                println!("{}", out["message"]);
                continue;
            }
            assert_eq!(out["ok"], true, "{out}");
            return out["data"].clone();
        }
    }
}
impl Drop for Agent {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}
fn raw(root: &Path) {
    let path = root.join("raw");
    std::fs::create_dir(&path).unwrap();
    let cfg = Config {
        capacity: 8 * 1048576,
        blocks: 12,
        page: 4096,
        pages_per_block: 256,
        ..Config::default()
    };
    let d = Ssd::open(&path, 0, cfg.clone(), true).unwrap();
    let mut s = UnixStream::connect(&d.socket).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut hello = [0; 24];
    s.read_exact(&mut hello).unwrap();
    assert_eq!(&hello[..8], b"MSL05R01");
    assert_eq!(u32::from_be_bytes(hello[20..].try_into().unwrap()) & 3, 3);
    let data: Vec<u8> = (0..8192).map(|i| (i * 19 % 251) as u8).collect();
    request(&mut s, 0x10001, 0, data.len(), &data, 0);
    request(&mut s, 3, 0, 0, &[], 0);
    assert_eq!(request(&mut s, 0, 0, data.len(), &[], 0), data);
    request(&mut s, 4, 4096, 4096, &[], 0);
    assert_eq!(request(&mut s, 0, 4096, 4096, &[], 0), vec![0; 4096]);
    assert_eq!(request(&mut s, 0, 0, 4096, &[], 0), data[..4096]);
    request(&mut s, 0, cfg.capacity, 512, &[], libc::EIO as u32);
    assert_eq!(request(&mut s, 0, 0, 4096, &[], 0), data[..4096]);
    drop(s);
    let until = Instant::now() + Duration::from_secs(2);
    while d.snapshot()["connected"] == true {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(d);
    let d = Ssd::open(&path, 0, cfg, false).unwrap();
    assert_eq!(d.execute(0, 0, 4096, None).unwrap(), data[..4096]);
    assert_eq!(d.execute(0, 4096, 4096, None).unwrap(), vec![0; 4096]);
    println!(
        "PASS: SSD wire READ WRITE/FUA FLUSH DISCARD, error+healthy request, durable FTL reopen"
    );
}
fn kernel(root: &Path) {
    let protected = active();
    let mut agent = Agent::new();
    for count in [1, 2] {
        let path = root.join(format!("kernel-{count}"));
        let cfg = Config {
            capacity: 32 * 1048576,
            blocks: 40,
            sector: if count == 1 { 512 } else { 4096 },
            ..Config::default()
        };
        let spec = json!({"cmd":"create_ssd","path":path,"manifest":{"version":5,"kind":"ssd","name":"SSD kernel test","disks":vec![cfg;count],"raid":count>1,"stripe":64}});
        let mut snapshot = call(spec);
        let mut expected = vec![0; 256 * 1024];
        for (i, b) in expected.iter_mut().enumerate() {
            *b = (i * 31 % 251) as u8;
        }
        for reopen in [false, true] {
            if reopen {
                call(json!({"cmd":"close"}));
                snapshot = call(json!({"cmd":"open","path":path}));
            }
            let sockets: Vec<_> = snapshot["disks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| d["socket"].as_str().unwrap().to_owned())
                .collect();
            let mounted=agent.ask(json!({"cmd":"connect","sockets":sockets,"raid":count>1,"raid_level":if count>1{"raid0"}else{"single"},"stripe":64,"initialize":!reopen,"attach_only":false}));
            assert_eq!(mounted["mounted"], true, "{mounted}");
            for device in mounted["devices"].as_array().unwrap() {
                let index = device["index"].as_u64().unwrap();
                assert_eq!(
                    std::fs::read_to_string(format!("/sys/block/nbd{index}/queue/rotational"))
                        .unwrap()
                        .trim(),
                    "0",
                    "SSD must be non-rotational to Linux"
                );
            }
            for (n, p) in &protected {
                assert_eq!(
                    std::fs::read_to_string(format!("/sys/class/block/{n}/pid")).unwrap(),
                    *p,
                    "Existing 0.1 NBD must remain attached"
                );
            }
            let file = PathBuf::from(mounted["mount"].as_str().unwrap()).join("integrity.bin");
            if !reopen {
                let mut f = std::fs::File::create(&file).unwrap();
                f.write_all(&expected).unwrap();
                f.sync_all().unwrap();
            }
            assert_eq!(std::fs::read(&file).unwrap(), expected);
            agent.ask(json!({"cmd":"disconnect"}));
        }
        let final_state = call(json!({"cmd":"snapshot"}));
        assert!(final_state["disks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["stats"]["nand_write"].as_u64().unwrap() > 0));
        call(json!({"cmd":"close"}));
        println!("PASS: SSD count={count} ext4/kernel NBD, file fsync/read, disconnect, FTL reopen, reassemble/remount/read");
    }
    assert_eq!(
        active(),
        protected,
        "Test must leave all original NBD devices unchanged"
    );
}
fn main() {
    let root = std::env::temp_dir().join(format!("msl05-ssd-verify-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    println!("Test directory: {}", root.display());
    raw(&root);
    if std::env::args().any(|a| a == "--kernel") {
        kernel(&root)
    }
    println!(
        "PASS: SSD verification; own images retained at {}",
        root.display()
    );
}
