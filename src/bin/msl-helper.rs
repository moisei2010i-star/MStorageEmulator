//! Minimal privileged boundary. All block paths are allocated here, never accepted from the GUI.
use serde::{Deserialize, Serialize};
use std::{
    fs::OpenOptions,
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{MetadataExt, OpenOptionsExt},
            net::UnixStream,
        },
    },
    path::PathBuf,
    process::Command,
    time::Duration,
};
type R<T> = Result<T, String>;
#[derive(Serialize, Deserialize)]
struct Request {
    sockets: Vec<String>,
    raid: bool,
    #[serde(default)]
    raid_level: Option<mstorage_emulator::RaidLevel>,
    stripe: u32,
    initialize: bool,
    #[serde(default)]
    attach_only: bool,
}
#[derive(Serialize, Deserialize, Clone)]
struct Device {
    index: u32,
    pid: i32,
}
#[derive(Serialize, Deserialize)]
struct State {
    devices: Vec<Device>,
    raid: Option<String>,
    mount: String,
    mounted: bool,
    #[serde(default)]
    useful: u64,
    #[serde(default)]
    mounts: Vec<String>,
    #[serde(default)]
    mount_error: String,
    #[serde(default)]
    filesystem_types: Vec<String>,
}
fn run(cmd: &str, args: &[&str]) -> R<String> {
    let o = Command::new(format!("/usr/bin/{cmd}"))
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(format!(
            "Системная команда {cmd} завершилась с ошибкой: {}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().into())
}
fn progress(message: &str) {
    println!("{}", serde_json::json!({"event":"stage","message":message}));
    let _ = std::io::stdout().flush();
}
fn ioctl(fd: i32, op: libc::c_ulong, arg: libc::c_ulong) -> R<()> {
    if unsafe { libc::ioctl(fd, op, arg) } < 0 {
        Err(std::io::Error::last_os_error().to_string())
    } else {
        Ok(())
    }
}
fn statepath(uid: u32, session: u32) -> PathBuf {
    format!("/run/msl05-{uid}-{session}.json").into()
}
fn save(p: &PathBuf, s: &State) -> R<()> {
    let mut f = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(p)
        .map_err(|e| e.to_string())?;
    f.write_all(&serde_json::to_vec(s).unwrap())
        .map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())
}
fn devpath(d: &Device) -> String {
    format!("/dev/nbd{}", d.index)
}
fn valid(d: &Device) -> R<()> {
    let p = devpath(d);
    let m = std::fs::metadata(&p).map_err(|e| e.to_string())?;
    if libc::major(m.rdev()) != 43 {
        return Err("Это не виртуальное устройство Linux NBD".into());
    }
    let pid = std::fs::read_to_string(format!("/sys/block/nbd{}/pid", d.index))
        .map_err(|e| e.to_string())?;
    if pid.trim() != d.pid.to_string() {
        return Err("Владелец NBD изменился: операция отменена".into());
    }
    Ok(())
}
fn attach(socket: &str, uid: u32, require_virgin: bool) -> R<Device> {
    let m = std::fs::symlink_metadata(socket).map_err(|e| e.to_string())?;
    use std::os::unix::fs::FileTypeExt;
    if !m.file_type().is_socket() || m.uid() != uid || m.mode() & 0o077 != 0 {
        return Err("Сокет должен быть закрытым и принадлежать текущему пользователю".into());
    }
    let mut stream = UnixStream::connect(socket).map_err(|e| e.to_string())?;
    let mut cred: libc::ucred = unsafe { std::mem::zeroed() };
    let mut sz = std::mem::size_of::<libc::ucred>() as u32;
    if unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            &mut cred as *mut _ as *mut _,
            &mut sz,
        )
    } != 0
        || cred.uid != uid
    {
        return Err("Неизвестный процесс на другом конце сокета".into());
    }
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    let mut h = [0; 24];
    stream.read_exact(&mut h).map_err(|e| e.to_string())?;
    if &h[..8] != b"MSL05R01" {
        return Err("Некорректный ответ движка".into());
    }
    let size = u64::from_be_bytes(h[8..16].try_into().unwrap());
    let sector = u32::from_be_bytes(h[16..20].try_into().unwrap());
    let capabilities = u32::from_be_bytes(h[20..24].try_into().unwrap());
    let virgin = capabilities & 1 != 0;
    if require_virgin && !virgin {
        return Err("Форматирование запрещено: образ уже содержит записанные сектора".into());
    }
    if size
        < if capabilities & 4 != 0 {
            1024 * 1024
        } else {
            8 * 1024 * 1024
        }
        || size > 1024u64.pow(5)
        || ![512, 4096].contains(&sector)
        || size % sector as u64 != 0
    {
        return Err("Некорректная геометрия виртуального накопителя".into());
    }
    stream.set_read_timeout(None).map_err(|e| e.to_string())?;
    for index in 0..configured_nbd_count() {
        if std::path::Path::new(&format!("/sys/block/nbd{index}/pid")).exists() {
            continue;
        }
        let Ok(f) = OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!("/dev/nbd{index}"))
        else {
            continue;
        };
        let fd = f.as_raw_fd();
        ignore_rule(&format!("nbd{index}"), true)?;
        if ioctl(fd, 0xab00, stream.as_raw_fd() as _).is_err() {
            continue;
        }
        let setup = (|| {
            ioctl(fd, 0xab01, sector as _)?;
            ioctl(fd, 0xab07, (size / sector as u64) as _)?;
            ioctl(
                fd,
                0xab0a,
                (1 | 4
                    | 8
                    | if capabilities & 4 == 0 { 16 } else { 0 }
                    | if capabilities & 2 != 0 { 32 } else { 0 }) as _,
            )?;
            // CachyOS defaults to BFQ, which can serialize synchronous file reads.
            // Our own controller schedules independent heads; do not gate it in
            // the host scheduler. This path is only our newly attached NBD.
            std::fs::write(format!("/sys/block/nbd{index}/queue/scheduler"), "none\n")
                .map_err(|e| format!("Не удалось настроить очередь виртуального NBD: {e}"))?;
            Ok::<_, String>(())
        })();
        if let Err(e) = setup {
            let _ = ioctl(fd, 0xab04, 0);
            return Err(e);
        }
        let pid = unsafe { libc::fork() };
        if pid < 0 {
            let _ = ioctl(fd, 0xab04, 0);
            return Err("Не удалось запустить обслуживающий процесс NBD".into());
        }
        if pid == 0 {
            unsafe {
                libc::setsid();
                let null = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR);
                for n in 0..3 {
                    libc::dup2(null, n);
                }
                libc::close(null);
            }
            let _ = ioctl(fd, 0xab03, 0);
            let _ = ioctl(fd, 0xab05, 0);
            let _ = ioctl(fd, 0xab04, 0);
            unsafe { libc::_exit(0) }
        }
        let d = Device {
            index: index as u32,
            pid,
        };
        for _ in 0..100 {
            if valid(&d).is_ok() && block_bytes(&devpath(&d)).ok() == Some(size) {
                return Ok(d);
            }
            std::thread::sleep(Duration::from_millis(10))
        }
        let _ = ioctl(fd, 0xab08, 0);
        return Err("NBD не перешёл в готовое состояние".into());
    }
    Err("Свободных NBD-устройств нет. Отключите ненужные виртуальные устройства".into())
}
// Resolve only an array whose complete component set belongs to this session.
// /dev/md/<name> is an optional udev alias, not a readiness signal.
fn owned_md(devices: &[String]) -> R<Option<String>> {
    let mut expected: Vec<String> = devices
        .iter()
        .filter_map(|p| {
            std::path::Path::new(p)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        })
        .collect();
    if expected.len() < 2 {
        return Ok(None);
    }
    expected.sort();
    for entry in std::fs::read_dir("/sys/class/block")
        .map_err(|e| format!("Не удалось проверить массивы ядра: {e}"))?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("md")
            || std::fs::read_to_string(entry.path().join("md/level"))
                .unwrap_or_default()
                .trim()
                != "raid0"
        {
            continue;
        }
        let mut members: Vec<String> = std::fs::read_dir(entry.path().join("slaves"))
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        members.sort();
        if members == expected {
            return Ok(Some(format!("/dev/{name}")));
        }
    }
    Ok(None)
}
fn disconnect(s: &mut State) -> R<()> {
    for d in &s.devices {
        if std::path::Path::new(&format!("/sys/block/nbd{}/pid", d.index)).exists() {
            valid(d)?;
        }
    }
    if let Some(md) = owned_md(&s.devices.iter().map(devpath).collect::<Vec<_>>())? {
        s.raid = Some(md);
    }
    if let Some(md) = s.raid.as_ref() {
        unmount_tree(md)?;
    }
    s.mounted = false;
    if let Some(md) = s.raid.as_ref() {
        let rule = std::fs::canonicalize(md)
            .ok()
            .and_then(|p| p.file_name().map(|v| v.to_string_lossy().into_owned()));
        stop_md(md)?;
        if let Some(name) = rule {
            ignore_rule(&name, false)?;
        }
        s.raid = None;
    }
    for d in &s.devices {
        unmount_tree(&devpath(d))?;
        release(d)?;
        ignore_rule(&format!("nbd{}", d.index), false)?;
    }
    s.devices.clear();
    for mount in s.mounts.iter().rev() {
        let _ = std::fs::remove_dir(mount);
    }
    s.mounts.clear();
    let _ = std::fs::remove_dir(&s.mount);
    Ok(())
}
fn connect(uid: u32, session: u32, r: Request) -> R<State> {
    if !r.attach_only && r.raid_level.is_some_and(|l| !l.supported()) {
        return Err(
            "Этот уровень RAID ещё не реализован. Используйте RAID0 или чистые устройства.".into(),
        );
    }
    if r.sockets.is_empty()
        || r.sockets.len() > mstorage_emulator::MAX_DISKS
        || r.raid && r.sockets.len() < 2
        || ![4, 8, 16, 32, 64, 128, 256, 512, 1024].contains(&r.stripe)
    {
        return Err("Некорректные параметры подключения (HDD 1–1920, RAID 0 от двух HDD)".into());
    }
    let p = statepath(uid, session);
    if p.exists() {
        return Err("Проект уже подключён. Сначала безопасно отключите устройства".into());
    }
    if r.attach_only && r.initialize {
        return Err("Выберите либо чистые устройства, либо создание файловой системы".into());
    }
    prepare_nbd(r.sockets.len())?;
    let mut s = State {
        devices: vec![],
        raid: None,
        mount: format!("/run/media/msl05-{uid}-{session}"),
        mounted: false,
        useful: 0,
        mounts: vec![],
        mount_error: String::new(),
        filesystem_types: vec![],
    };
    save(&p, &s)?;
    let result = (|| {
        progress("Подключение виртуальных накопителей через NBD…");
        for socket in &r.sockets {
            s.devices.push(attach(socket, uid, r.initialize)?);
            save(&p, &s)?;
        }
        let devs: Vec<String> = s.devices.iter().map(devpath).collect();
        if r.attach_only {
            s.useful = devs
                .iter()
                .map(|device| block_bytes(device))
                .collect::<R<Vec<_>>>()?
                .iter()
                .sum();
            progress("Блочные устройства подключены. Можно создавать разделы в KDE.");
            return Ok(());
        }
        let volume = if r.raid {
            progress("Подготовка RAID 0…");
            let md = format!("/dev/md/msl05{uid}_{session}");
            let mut args: Vec<String> = if r.initialize {
                vec![
                    "--create".into(),
                    md.clone(),
                    "--level=0".into(),
                    format!("--raid-devices={}", devs.len()),
                    format!("--chunk={}", r.stripe),
                    "--metadata=1.2".into(),
                    "--run".into(),
                    "--force".into(),
                ]
            } else {
                vec!["--assemble".into(), md.clone(), "--run".into()]
            };
            args.extend(devs.clone());
            run(
                "mdadm",
                &args.iter().map(String::as_str).collect::<Vec<_>>(),
            )?;
            let actual = owned_md(&devs)?
                .ok_or("mdadm завершился, но ядро не подтвердило RAID 0 из дисков этого проекта")?;
            s.raid = Some(actual.clone());
            save(&p, &s)?;
            ignore_rule(
                std::path::Path::new(&actual)
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap(),
                true,
            )?;
            actual
        } else {
            if devs.len() != 1 {
                return Err("Для общего тома из нескольких HDD выберите RAID 0".into());
            }
            devs[0].clone()
        };
        if r.initialize {
            progress("Создание ext4: запись служебных данных…");
            run(
                "mkfs.ext4",
                &[
                    "-q",
                    "-m",
                    "0",
                    "-E",
                    "lazy_itable_init=0,lazy_journal_init=0,nodiscard",
                    &volume,
                ],
            )?;
        }
        s.useful = block_bytes(&volume)?;
        if let Err(error) = mount_filesystems(&mut s, uid) {
            s.mount_error = error;
        }
        save(&p, &s)?;
        if r.initialize && s.mounted {
            let c = std::ffi::CString::new(s.mount.clone()).unwrap();
            if unsafe { libc::chown(c.as_ptr(), uid, uid) } != 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
        }
        Ok::<_, String>(())
    })();
    if let Err(e) = result {
        let clean = disconnect(&mut s);
        if clean.is_ok() {
            let _ = std::fs::remove_file(p);
        } else {
            let _ = save(&p, &s);
        }
        return Err(match clean {
            Ok(()) => format!("{e}. Созданные подключения безопасно отключены."),
            Err(clean_error) => format!("{e}. Не удалось полностью отключить устройства: {clean_error}. Повторите безопасное отключение."),
        });
    }
    save(&p, &s)?;
    Ok(s)
}
fn main() {
    let result: R<serde_json::Value> = (|| {
        if unsafe { libc::geteuid() } != 0 {
            return Err("Запускайте системный помощник через pkexec".into());
        }
        let uid = std::env::var("PKEXEC_UID")
            .map_err(|_| "Не указан пользователь polkit (PKEXEC_UID)")?
            .parse::<u32>()
            .map_err(|e| e.to_string())?;
        if uid == 0 {
            return Err("Графическое приложение должно работать от обычного пользователя".into());
        }
        let args: Vec<String> = std::env::args().collect();
        let cmd = args.get(1).ok_or("Не указана команда помощника")?;
        let session = args
            .get(2)
            .ok_or("Не указан сеанс приложения")?
            .parse::<u32>()
            .map_err(|e| e.to_string())?;
        let p = statepath(uid, session);
        if cmd == "agent" {
            agent(uid, session);
            std::process::exit(0)
        }
        if cmd == "connect" {
            let mut input = String::new();
            std::io::stdin()
                .take(1048576)
                .read_to_string(&mut input)
                .map_err(|e| e.to_string())?;
            let r: Request = serde_json::from_str(&input).map_err(|e| e.to_string())?;
            let s = connect(uid, session, r)?;
            Ok(serde_json::to_value(s).unwrap())
        } else if cmd == "disconnect" {
            let mut s: State =
                serde_json::from_slice(&std::fs::read(&p).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            disconnect(&mut s)?;
            std::fs::remove_file(p).map_err(|e| e.to_string())?;
            Ok(serde_json::json!({"disconnected":true}))
        } else {
            Err("Неизвестная команда системного помощника".into())
        }
    })();
    match result {
        Ok(v) => println!("{}", serde_json::json!({"ok":true,"data":v})),
        Err(e) => {
            println!("{}", serde_json::json!({"ok":false,"error":e}));
            std::process::exit(1)
        }
    }
}

fn action(uid: u32, session: u32, v: serde_json::Value) -> R<serde_json::Value> {
    match v["cmd"].as_str().unwrap_or("") {
        "cleanup" => {
            let dir = std::path::Path::new("/run/udev/rules.d");
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if let Some(name) = name
                        .strip_prefix("99-msl05-")
                        .and_then(|s| s.strip_suffix(".rules"))
                    {
                        let inactive = if name.starts_with("nbd") {
                            !std::path::Path::new(&format!("/sys/class/block/{name}/pid")).exists()
                        } else {
                            name.starts_with("md")
                                && !std::path::Path::new(&format!("/sys/class/block/{name}"))
                                    .exists()
                        };
                        if inactive {
                            ignore_rule(name, false)?;
                        }
                    }
                }
            }
            Ok(serde_json::json!({"cleaned":true}))
        }
        "recover" => {
            let devices: Vec<Device> =
                serde_json::from_value(v["devices"].clone()).map_err(|e| e.to_string())?;
            for d in devices {
                if !std::path::Path::new(&format!("/sys/block/nbd{}/pid", d.index)).exists() {
                    continue;
                }
                valid(&d)?;
                if std::path::Path::new(&format!("/proc/{}", d.pid)).exists() {
                    return Err("Восстановление запрещено: процесс NBD ещё работает".into());
                }
                release(&d)?;
            }
            Ok(serde_json::json!({"recovered":true}))
        }
        "connect" => {
            action(uid, session, serde_json::json!({"cmd":"cleanup"}))?;
            let r: Request = serde_json::from_value(v).map_err(|e| e.to_string())?;
            Ok(serde_json::to_value(connect(uid, session, r)?).unwrap())
        }
        "disconnect" => {
            let p = statepath(uid, session);
            let mut s: State =
                serde_json::from_slice(&std::fs::read(&p).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            let r = disconnect(&mut s);
            if let Err(e) = r {
                let _ = save(&p, &s);
                return Err(e);
            }
            std::fs::remove_file(p).map_err(|e| e.to_string())?;
            Ok(serde_json::json!({"disconnected":true}))
        }
        "mount" => {
            let path = statepath(uid, session);
            let mut state: State =
                serde_json::from_slice(&std::fs::read(&path).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            if !state.mounted {
                state.mount_error = String::new();
                if let Err(error) = mount_filesystems(&mut state, uid) {
                    state.mount_error = error;
                }
            }
            save(&path, &state)?;
            Ok(serde_json::to_value(state).unwrap())
        }
        _ => Err("Неизвестная команда помощника".into()),
    }
}
fn agent(uid: u32, session: u32) {
    use std::io::BufRead;
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    loop {
        let mut line = String::new();
        match input.by_ref().take(1048577).read_line(&mut line) {
            Ok(0) => break,
            Ok(n) if n <= 1048576 => {}
            _ => break,
        }
        let result = serde_json::from_str(&line)
            .map_err(|e| e.to_string())
            .and_then(|v| action(uid, session, v));
        let out = match result {
            Ok(v) => serde_json::json!({"ok":true,"data":v}),
            Err(e) => serde_json::json!({"ok":false,"error":e}),
        };
        println!("{out}");
        let _ = std::io::stdout().flush();
        unsafe { while libc::waitpid(-1, std::ptr::null_mut(), libc::WNOHANG) > 0 {} }
    }
    let p = statepath(uid, session);
    if p.exists() {
        let _ = action(uid, session, serde_json::json!({"cmd":"disconnect"}));
    }
}

fn unmount_device(path: &str) -> R<()> {
    let m = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let key = format!("{}:{}", libc::major(m.rdev()), libc::minor(m.rdev()));
    let text = std::fs::read_to_string("/proc/self/mountinfo").map_err(|e| e.to_string())?;
    let mut mounts = vec![];
    for line in text.lines() {
        let f: Vec<_> = line.split_whitespace().collect();
        if f.len() > 5 && f[2] == key {
            mounts.push(
                f[4].replace("\\040", " ")
                    .replace("\\011", "\t")
                    .replace("\\012", "\n")
                    .replace("\\134", "\\"),
            )
        }
    }
    mounts.sort_by_key(|s| std::cmp::Reverse(s.len()));
    for target in mounts {
        run("umount", &["--", &target])?;
    }
    Ok(())
}
fn stop_md(path: &str) -> R<()> {
    if !std::path::Path::new(path).exists() {
        return Ok(());
    }
    unmount_device(path)?;
    let mut last = String::new();
    for _ in 0..30 {
        match run("mdadm", &["--stop", path]) {
            Ok(_) => return Ok(()),
            Err(e) => last = e,
        }
        std::thread::sleep(Duration::from_millis(100))
    }
    Err(last)
}
fn release(d: &Device) -> R<()> {
    if !std::path::Path::new(&format!("/sys/block/nbd{}/pid", d.index)).exists() {
        return Ok(());
    }
    valid(d)?;
    let path = devpath(d);
    unmount_device(&path)?;
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    let _ = ioctl(f.as_raw_fd(), 0xab08, 0);
    // An open block fd itself holds a config reference and its sysfs PID alive.
    // Close it before waiting for teardown.
    drop(f);
    for _ in 0..100 {
        if !std::path::Path::new(&format!("/sys/block/nbd{}/pid", d.index)).exists() {
            return Ok(());
        }
        if !std::path::Path::new(&format!("/proc/{}", d.pid)).exists() {
            let f = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
                .map_err(|e| e.to_string())?;
            let _ = ioctl(f.as_raw_fd(), 0xab05, 0);
            ioctl(f.as_raw_fd(), 0xab04, 0)?;
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20))
    }
    Err(format!(
        "{} не отключился: проверьте открытые файлы и точки монтирования",
        path
    ))
}
fn ignore_rule(name: &str, enable: bool) -> R<()> {
    let dir = std::path::Path::new("/run/udev/rules.d");
    let p = dir.join(format!("99-msl05-{name}.rules"));
    if enable {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        std::fs::write(&p,format!("SUBSYSTEM==\"block\", KERNEL==\"{name}\", ENV{{UDISKS_IGNORE}}=\"1\", ENV{{UDISKS_AUTO}}=\"0\"\nSUBSYSTEM==\"block\", KERNEL==\"{name}p[0-9]*\", ENV{{UDISKS_IGNORE}}=\"1\", ENV{{UDISKS_AUTO}}=\"0\"\n")).map_err(|e|e.to_string())?;
    } else {
        let _ = std::fs::remove_file(p);
    }
    // The daemon reload acknowledgement does not wait for block probes. Never
    // wait for the GLOBAL udev queue: other/slow devices are unrelated to us.
    run("udevadm", &["control", "--reload-rules", "--ping"])?;
    // NBD setup already emits its own change events after the rule is loaded.
    // Only an existing md device needs a scoped visibility refresh. Removing a
    // rule from a disconnected device needs no synthetic probe at all.
    if enable && name.starts_with("md") {
        run(
            "udevadm",
            &["trigger", "--action=change", "--sysname-match", name],
        )?;
    }
    Ok(())
}

fn configured_nbd_count() -> usize {
    std::fs::read_to_string("/sys/module/nbd/parameters/nbds_max")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
}
fn prepare_nbd(requested: usize) -> R<()> {
    let target = requested.max(64).to_string();
    let arg = format!("nbds_max={target}");
    run("modprobe", &["nbd", &arg, "max_part=16"])
        .map_err(|e| format!("NBD unavailable. Local emulation still works. / NBD недоступен. Локальная эмуляция доступна. {e}"))?;
    let parts = std::fs::read_to_string("/sys/module/nbd/parameters/max_part")
        .map_err(|e| e.to_string())?;
    let active = std::fs::read_dir("/sys/class/block")
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| {
            e.file_name().to_string_lossy().starts_with("nbd") && e.path().join("pid").exists()
        })
        .count();
    if parts.trim() == "0" || configured_nbd_count().saturating_sub(active) < requested {
        if active > 0 {
            return Err(format!("Недостаточно свободных NBD или отключена поддержка разделов. Требуется {requested} устройств. Сначала отключите другие NBD, чтобы безопасно перенастроить модуль."));
        }
        progress("Настройка количества NBD и поддержки разделов…");
        run("modprobe", &["--remove", "nbd"])?;
        run("modprobe", &["nbd", &arg, "max_part=16"])?;
    }
    Ok(())
}
fn block_bytes(device: &str) -> R<u64> {
    let path = std::fs::canonicalize(device).map_err(|e| e.to_string())?;
    let name = path
        .file_name()
        .ok_or("Недопустимый путь блочного устройства")?
        .to_string_lossy();
    std::fs::read_to_string(format!("/sys/class/block/{name}/size"))
        .map_err(|e| e.to_string())?
        .trim()
        .parse::<u64>()
        .map(|sectors| sectors * 512)
        .map_err(|e| e.to_string())
}
fn partition_paths(device: &str) -> R<Vec<String>> {
    let real = std::fs::canonicalize(device).map_err(|e| e.to_string())?;
    let name = real
        .file_name()
        .ok_or("Недопустимый путь блочного устройства")?
        .to_string_lossy();
    let base = std::path::Path::new("/sys/class/block").join(name.as_ref());
    let mut parts = vec![];
    for entry in std::fs::read_dir(base)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        if entry.path().join("partition").exists() {
            parts.push(format!("/dev/{}", entry.file_name().to_string_lossy()));
        }
    }
    parts.sort();
    Ok(parts)
}
fn unmount_tree(device: &str) -> R<()> {
    for part in partition_paths(device)? {
        unmount_tree(&part)?;
    }
    unmount_device(device)?;
    let real = std::fs::canonicalize(device).map_err(|e| e.to_string())?;
    let name = real
        .file_name()
        .ok_or("Недопустимый путь блочного устройства")?
        .to_string_lossy();
    let holders = std::path::Path::new("/sys/class/block")
        .join(name.as_ref())
        .join("holders");
    if std::fs::read_dir(holders)
        .map_err(|e| e.to_string())?
        .next()
        .is_some()
    {
        return Err(format!(
            "{device} используется другим блочным устройством. Сначала отключите его."
        ));
    }
    Ok(())
}
fn mount_filesystems(state: &mut State, uid: u32) -> R<()> {
    for device in &state.devices {
        valid(device)?;
    }
    let roots = if let Some(md) = &state.raid {
        vec![md.clone()]
    } else {
        state.devices.iter().map(devpath).collect()
    };
    let mut found = vec![];
    progress("Определение файловых систем и разделов…");
    for root in roots {
        let mut candidates = vec![root.clone()];
        candidates.extend(partition_paths(&root)?);
        for device in candidates {
            if let Ok(kind) = run("blkid", &["-p", "-s", "TYPE", "-o", "value", &device]) {
                if !kind.is_empty()
                    && !matches!(
                        kind.as_str(),
                        "swap"
                            | "crypto_LUKS"
                            | "LVM2_member"
                            | "linux_raid_member"
                            | "zfs_member"
                            | "bcache"
                    )
                {
                    found.push((device, kind));
                }
            }
        }
    }
    if found.is_empty() {
        return Err(
            "Файловая система не найдена. Устройства подключены для разметки в KDE.".into(),
        );
    }
    std::fs::create_dir_all(&state.mount).map_err(|e| e.to_string())?;
    let multiple = found.len() > 1;
    let mut failures = vec![];
    for (device, kind) in found {
        let target = if multiple {
            format!(
                "{}/{}",
                state.mount,
                std::path::Path::new(&device)
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
            )
        } else {
            state.mount.clone()
        };
        std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        let mut options = "nosuid,nodev,noexec".to_string();
        if matches!(kind.as_str(), "vfat" | "exfat" | "ntfs") {
            options += &format!(",uid={uid},gid={uid}");
        }
        progress(&format!("Монтирование {kind} на {device}…"));
        let result = if kind == "ntfs" {
            run("mount", &["-t", "ntfs3", "-o", &options, &device, &target])
                .or_else(|_| run("mount", &["-t", "ntfs", "-o", &options, &device, &target]))
        } else {
            run("mount", &["-t", &kind, "-o", &options, &device, &target])
        };
        match result {
            Ok(_) => {
                state.mounts.push(target);
                state.filesystem_types.push(kind);
                state.mounted = true;
            }
            Err(error) => failures.push(error),
        }
    }
    if !failures.is_empty() {
        return Err(failures.join("\n"));
    }
    Ok(())
}
