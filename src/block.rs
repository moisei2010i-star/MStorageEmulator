//! Common block contract. The existing HDD transport remains intact; SSD uses
//! this transport. Both adapters acknowledge only after their engine completes.
use std::{
    io::{Read, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};
pub type Result<T> = std::result::Result<T, String>;
pub trait BlockDevice: Send + Sync {
    fn capacity(&self) -> u64;
    fn sector(&self) -> u32;
    fn virgin(&self) -> bool;
    fn rotational(&self) -> bool {
        true
    }
    fn discard_supported(&self) -> bool {
        false
    }
    fn execute(&self, cmd: u32, offset: u64, len: usize, data: Option<Vec<u8>>) -> Result<Vec<u8>>;
    fn set_connected(&self, connected: bool);
}
impl BlockDevice for crate::Disk {
    fn capacity(&self) -> u64 {
        self.state.lock().unwrap().config.capacity
    }
    fn sector(&self) -> u32 {
        self.state.lock().unwrap().config.sector as u32
    }
    fn virgin(&self) -> bool {
        self.bits.lock().unwrap().iter().all(|b| *b == 0)
    }
    fn execute(&self, cmd: u32, offset: u64, len: usize, data: Option<Vec<u8>>) -> Result<Vec<u8>> {
        if cmd == 4 {
            return Err("DISCARD HDD пока не реализован".into());
        }
        self.submit(offset, len, data, cmd == 3)
    }
    fn set_connected(&self, v: bool) {
        self.state.lock().unwrap().connected = v;
    }
}
pub fn listen<D: BlockDevice + 'static>(device: &Arc<D>, socket: &Path) -> Result<()> {
    let listener = UnixListener::bind(socket).map_err(|e| e.to_string())?;
    std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| e.to_string())?;
    let listener = Ports::bind(listener, socket)?;
    let weak: Weak<D> = Arc::downgrade(device);
    let cleanup = PathBuf::from(socket);
    std::thread::Builder::new()
        .name("msl05-ssd-nbd".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            while weak.strong_count() > 0 {
                match listener.accept() {
                    Ok((mut stream, rootless)) => {
                        if let Some(d) = weak.upgrade() {
                            d.set_connected(true);
                            crate::diagnostics::log(if rootless {
                                "ssd rootless connected"
                            } else {
                                "ssd native connected"
                            });
                            let result = serve(&*d, &mut stream, rootless);
                            crate::diagnostics::log(if result.is_ok() {
                                "ssd disconnected"
                            } else {
                                "ssd transport error"
                            });
                            if d.execute(3, 0, 0, None).is_err() {
                                crate::diagnostics::log("ssd flush failed");
                            }
                            d.set_connected(false);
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
            }
            let _ = std::fs::remove_file(cleanup);
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}
pub fn serve<D: BlockDevice>(d: &D, s: &mut UnixStream, rootless: bool) -> Result<()> {
    let io = |e: std::io::Error| e.to_string();
    if rootless {
        greeting(s, d.capacity(), d.discard_supported())?;
    } else {
        s.write_all(b"MSL05R01").map_err(io)?;
        s.write_all(&d.capacity().to_be_bytes()).map_err(io)?;
        s.write_all(&d.sector().to_be_bytes()).map_err(io)?;
        let caps = (d.virgin() as u32)
            | if d.discard_supported() { 2 } else { 0 }
            | if d.rotational() { 0 } else { 4 };
        s.write_all(&caps.to_be_bytes()).map_err(io)?;
    }
    loop {
        let mut h = [0u8; 28];
        match s.read_exact(&mut h) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(e) => return Err(io(e)),
        }
        if u32::from_be_bytes(h[..4].try_into().unwrap()) != 0x25609513 {
            return Err("Неверный запрос NBD".into());
        }
        let flags = u32::from_be_bytes(h[4..8].try_into().unwrap());
        let cmd = flags & 0xffff;
        if cmd == 2 {
            return Ok(());
        }
        let offset = u64::from_be_bytes(h[16..24].try_into().unwrap());
        let len = u32::from_be_bytes(h[24..].try_into().unwrap()) as usize;
        if len > 32 * 1024 * 1024 {
            return Err("Запрос NBD превышает 32 МиБ".into());
        }
        let data = if cmd == 1 {
            let mut b = vec![0; len];
            s.read_exact(&mut b).map_err(io)?;
            Some(b)
        } else {
            None
        };
        let result = if flags & !(0xffff | 0x10000) != 0 || !matches!(cmd, 0 | 1 | 3 | 4) {
            Err("Команда NBD не поддерживается".into())
        } else {
            d.execute(cmd, offset, len, data)
        };
        let errno = match &result {
            Ok(_) => 0,
            Err(e) if e.starts_with("EROFS") => libc::EROFS,
            Err(e) if e.starts_with("ENOSPC") => libc::ENOSPC,
            Err(_) => libc::EIO,
        };
        if errno != 0 {
            crate::diagnostics::log(&format!("ssd cmd={cmd} errno={errno}"));
        }
        s.write_all(&0x67446698u32.to_be_bytes()).map_err(io)?;
        s.write_all(&(errno as u32).to_be_bytes()).map_err(io)?;
        s.write_all(&h[8..16]).map_err(io)?;
        if cmd == 0 {
            if let Ok(b) = result {
                s.write_all(&b).map_err(io)?;
            }
        }
    }
}
// One accept loop per disk serializes ownership across Native and Rootless.
// poll wakes immediately for either client, including on idle projects.
pub(crate) struct Ports {
    native: UnixListener,
    public: UnixListener,
    path: PathBuf,
}

impl Ports {
    pub fn bind(native: UnixListener, socket: &Path) -> Result<Self> {
        let path = socket.with_extension("nbd");
        let public = UnixListener::bind(&path).map_err(|e| e.to_string())?;
        let ports = Self {
            native,
            public,
            path,
        };
        std::fs::set_permissions(&ports.path, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
        for listener in [&ports.native, &ports.public] {
            listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        }
        Ok(ports)
    }

    pub fn accept(&self) -> std::io::Result<(UnixStream, bool)> {
        use std::os::fd::AsRawFd;
        let mut fds = [&self.native, &self.public].map(|s| libc::pollfd {
            fd: s.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        });
        // SAFETY: both descriptors and the writable array live across poll.
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, 250) };
        if n < 0 {
            return Err(std::io::Error::last_os_error());
        }
        if n == 0 {
            return Err(std::io::ErrorKind::WouldBlock.into());
        }
        let rootless = fds[1].revents & libc::POLLIN != 0;
        let listener = if rootless { &self.public } else { &self.native };
        let (stream, _) = listener.accept()?;
        if rootless {
            let mut peer = libc::ucred {
                pid: 0,
                uid: 0,
                gid: 0,
            };
            let mut len = std::mem::size_of_val(&peer) as libc::socklen_t;
            // SAFETY: peer and len are live writable buffers of the indicated size.
            let authorized = unsafe {
                libc::getsockopt(
                    stream.as_raw_fd(),
                    libc::SOL_SOCKET,
                    libc::SO_PEERCRED,
                    (&mut peer as *mut libc::ucred).cast(),
                    &mut len,
                ) == 0
                    && peer.uid == libc::geteuid()
            };
            if !authorized {
                return Err(std::io::ErrorKind::WouldBlock.into());
            }
        }
        Ok((stream, rootless))
    }
}
impl Drop for Ports {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

// NBD oldstyle, single unnamed export. Advertise FLUSH but never FUA.
pub(crate) fn greeting(s: &mut UnixStream, size: u64, trim: bool) -> Result<()> {
    let mut hello = [0u8; 152];
    hello[..8].copy_from_slice(b"NBDMAGIC");
    hello[8..16].copy_from_slice(&0x420281861253u64.to_be_bytes());
    hello[16..24].copy_from_slice(&size.to_be_bytes());
    let flags = 1u32 | 4 | if trim { 32 } else { 0 };
    hello[24..28].copy_from_slice(&flags.to_be_bytes());
    s.write_all(&hello).map_err(|e| e.to_string())
}
