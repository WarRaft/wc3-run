//! The host's sockets, each system's own way behind one face (for
//! wsock32): BSD sockets on Unix, Winsock on Windows. Addresses are IPv4
//! (`ip` and `port` in network order, as the guest keeps them); options
//! and errors are Windows' numbers (the guest's), turned into the host's
//! here.

use std::io;

/// An IPv4 address and port, both in network order.
#[derive(Clone, Copy, Default)]
pub struct Addr {
    pub ip: u32,
    pub port: u16,
}

impl Addr {
    pub fn show(&self) -> String {
        format!("{}:{}", std::net::Ipv4Addr::from(self.ip.to_ne_bytes()), u16::from_be(self.port))
    }
}

/// What a wait is for.
#[derive(Clone, Copy, PartialEq)]
pub enum Ready {
    Read,
    Write,
}

/// One socket's readiness, as `select` reports it (Winsock's sets:
/// readable, writable, exceptional).
#[derive(Clone, Copy, Default)]
pub struct Polled {
    pub read: bool,
    pub write: bool,
    pub except: bool,
    /// Not a socket (closed under the wait).
    pub invalid: bool,
}

pub use sys::{local_addresses, Raw};

#[cfg(unix)]
mod sys {
    use super::{Addr, Polled, Ready};
    use std::io;

    pub type Raw = i32;

    fn sockaddr(a: &Addr) -> libc::sockaddr_in {
        let mut s: libc::sockaddr_in = unsafe { std::mem::zeroed() };
        #[cfg(target_os = "macos")]
        {
            s.sin_len = std::mem::size_of::<libc::sockaddr_in>() as u8;
        }
        s.sin_family = libc::AF_INET as _;
        s.sin_port = a.port;
        s.sin_addr.s_addr = a.ip;
        s
    }

    fn addr(s: &libc::sockaddr_in) -> Addr {
        Addr { ip: s.sin_addr.s_addr, port: s.sin_port }
    }

    const LEN: libc::socklen_t = std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;

    fn ok(r: isize) -> io::Result<usize> {
        if r < 0 { Err(io::Error::last_os_error()) } else { Ok(r as usize) }
    }

    /// No SIGPIPE on a closed peer: Windows gives an error (macOS: the
    /// socket's option; Linux: each send's flag).
    fn quiet(f: Raw) {
        #[cfg(target_os = "macos")]
        unsafe {
            let one: i32 = 1;
            libc::setsockopt(f, libc::SOL_SOCKET, libc::SO_NOSIGPIPE, &one as *const _ as *const _, 4);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = f;
    }

    #[cfg(target_os = "linux")]
    const NOSIGNAL: i32 = libc::MSG_NOSIGNAL;
    #[cfg(not(target_os = "linux"))]
    const NOSIGNAL: i32 = 0;

    pub fn socket(af: i32, ty: i32, proto: i32) -> io::Result<Raw> {
        let f = unsafe { libc::socket(af, ty, proto) };
        ok(f as isize)?;
        quiet(f);
        Ok(f)
    }

    pub fn close(f: Raw) -> io::Result<()> {
        ok(unsafe { libc::close(f) } as isize).map(|_| ())
    }

    pub fn shutdown(f: Raw, how: i32) -> io::Result<()> {
        ok(unsafe { libc::shutdown(f, how) } as isize).map(|_| ())
    }

    pub fn bind(f: Raw, a: &Addr) -> io::Result<()> {
        let s = sockaddr(a);
        ok(unsafe { libc::bind(f, &s as *const _ as *const _, LEN) } as isize).map(|_| ())
    }

    pub fn connect(f: Raw, a: &Addr) -> io::Result<()> {
        let s = sockaddr(a);
        ok(unsafe { libc::connect(f, &s as *const _ as *const _, LEN) } as isize).map(|_| ())
    }

    pub fn listen(f: Raw, backlog: i32) -> io::Result<()> {
        ok(unsafe { libc::listen(f, backlog) } as isize).map(|_| ())
    }

    pub fn accept(f: Raw) -> io::Result<(Raw, Addr)> {
        let mut s: libc::sockaddr_in = unsafe { std::mem::zeroed() };
        let mut len = LEN;
        let n = unsafe { libc::accept(f, &mut s as *mut _ as *mut _, &mut len) };
        ok(n as isize)?;
        quiet(n);
        Ok((n, addr(&s)))
    }

    pub fn name(f: Raw, peer: bool) -> io::Result<Addr> {
        let mut s: libc::sockaddr_in = unsafe { std::mem::zeroed() };
        let mut len = LEN;
        let p = &mut s as *mut _ as *mut _;
        ok(unsafe { if peer { libc::getpeername(f, p, &mut len) } else { libc::getsockname(f, p, &mut len) } } as isize)?;
        Ok(addr(&s))
    }

    pub fn send(f: Raw, buf: &[u8], flags: i32, to: Option<&Addr>) -> io::Result<usize> {
        let (p, n, flags) = (buf.as_ptr() as *const _, buf.len(), flags | NOSIGNAL);
        ok(unsafe {
            match to {
                Some(a) => libc::sendto(f, p, n, flags, &sockaddr(a) as *const _ as *const _, LEN),
                None => libc::send(f, p, n, flags),
            }
        })
    }

    pub fn recv(f: Raw, buf: &mut [u8], flags: i32) -> io::Result<(usize, Addr)> {
        let mut s: libc::sockaddr_in = unsafe { std::mem::zeroed() };
        let mut len = LEN;
        let n = ok(unsafe { libc::recvfrom(f, buf.as_mut_ptr() as *mut _, buf.len(), flags, &mut s as *mut _ as *mut _, &mut len) })?;
        Ok((n, addr(&s)))
    }

    pub fn set_nonblocking(f: Raw, on: bool) -> io::Result<()> {
        let fl = unsafe { libc::fcntl(f, libc::F_GETFL) };
        let fl = if on { fl | libc::O_NONBLOCK } else { fl & !libc::O_NONBLOCK };
        ok(unsafe { libc::fcntl(f, libc::F_SETFL, fl) } as isize).map(|_| ())
    }

    pub fn available(f: Raw) -> io::Result<u32> {
        let mut n: libc::c_int = 0;
        ok(unsafe { libc::ioctl(f, libc::FIONREAD, &mut n) } as isize)?;
        Ok(n as u32)
    }

    /// Windows' SOL_SOCKET options (the same numbers as BSD's, not
    /// Linux's) as the host's.
    fn option(level: i32, opt: i32) -> (i32, i32) {
        if level != 0xFFFF {
            return (level, opt);
        }
        let o = match opt {
            0x0004 => libc::SO_REUSEADDR,
            0x0008 => libc::SO_KEEPALIVE,
            0x0010 => libc::SO_DONTROUTE,
            0x0020 => libc::SO_BROADCAST,
            0x0080 => libc::SO_LINGER,
            0x0100 => libc::SO_OOBINLINE,
            0x1001 => libc::SO_SNDBUF,
            0x1002 => libc::SO_RCVBUF,
            0x1005 => libc::SO_SNDTIMEO,
            0x1006 => libc::SO_RCVTIMEO,
            0x1007 => libc::SO_ERROR,
            0x1008 => libc::SO_TYPE,
            o => o,
        };
        (libc::SOL_SOCKET, o)
    }

    pub fn set_int(f: Raw, level: i32, opt: i32, v: i32) -> io::Result<()> {
        let (level, opt) = option(level, opt);
        let r = if level == libc::SOL_SOCKET && (opt == libc::SO_SNDTIMEO || opt == libc::SO_RCVTIMEO) {
            // Windows: milliseconds; here a timeval.
            let t = libc::timeval { tv_sec: (v / 1000) as _, tv_usec: ((v % 1000) * 1000) as _ };
            unsafe { libc::setsockopt(f, level, opt, &t as *const _ as *const _, std::mem::size_of::<libc::timeval>() as _) }
        } else {
            unsafe { libc::setsockopt(f, level, opt, &v as *const _ as *const _, 4) }
        };
        ok(r as isize)?;
        // Windows' SO_REUSEADDR shares a port between processes; BSD's
        // needs SO_REUSEPORT too.
        if level == libc::SOL_SOCKET && opt == libc::SO_REUSEADDR {
            unsafe { libc::setsockopt(f, level, libc::SO_REUSEPORT, &v as *const _ as *const _, 4) };
        }
        Ok(())
    }

    pub fn get_int(f: Raw, level: i32, opt: i32) -> io::Result<i32> {
        let (level, opt) = option(level, opt);
        let mut v: i32 = 0;
        let mut l: libc::socklen_t = 4;
        ok(unsafe { libc::getsockopt(f, level, opt, &mut v as *mut _ as *mut _, &mut l) } as isize)?;
        Ok(v)
    }

    pub fn set_linger(f: Raw, on: bool, secs: u16) -> io::Result<()> {
        let l = libc::linger { l_onoff: on as i32, l_linger: secs as i32 };
        ok(unsafe { libc::setsockopt(f, libc::SOL_SOCKET, libc::SO_LINGER, &l as *const _ as *const _, std::mem::size_of::<libc::linger>() as _) } as isize).map(|_| ())
    }

    pub fn poll(fs: &[(Raw, Ready)], ms: i32) -> io::Result<Vec<Polled>> {
        let mut p: Vec<libc::pollfd> = fs
            .iter()
            .map(|&(fd, r)| libc::pollfd { fd, events: if r == Ready::Read { libc::POLLIN } else { libc::POLLOUT } | libc::POLLPRI, revents: 0 })
            .collect();
        ok(unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, ms) } as isize)?;
        Ok(p.iter()
            .map(|p| {
                let (r, gone) = (p.revents, libc::POLLERR | libc::POLLHUP);
                Polled {
                    read: r & (libc::POLLIN | gone) != 0,
                    write: r & (libc::POLLOUT | gone) != 0,
                    except: r & libc::POLLPRI != 0,
                    invalid: r & libc::POLLNVAL != 0,
                }
            })
            .collect())
    }

    /// The WSA error of the host's errno.
    pub fn wsa_error(e: &io::Error) -> u32 {
        match e.raw_os_error().unwrap_or(0) {
            libc::EWOULDBLOCK | libc::EINPROGRESS => 10035, // WSAEWOULDBLOCK (Windows says so for connect too)
            libc::EALREADY => 10037,
            libc::ENOTSOCK | libc::EBADF => 10038,
            libc::EDESTADDRREQ => 10039,
            libc::EMSGSIZE => 10040,
            libc::EPROTOTYPE => 10041,
            libc::ENOPROTOOPT => 10042,
            libc::EPROTONOSUPPORT => 10043,
            libc::EOPNOTSUPP => 10045,
            libc::EAFNOSUPPORT => 10047,
            libc::EADDRINUSE => 10048,
            libc::EADDRNOTAVAIL => 10049,
            libc::ENETDOWN => 10050,
            libc::ENETUNREACH => 10051,
            libc::ECONNABORTED => 10053,
            libc::ECONNRESET => 10054,
            libc::ENOBUFS => 10055,
            libc::EISCONN => 10056,
            libc::ENOTCONN => 10057,
            libc::ETIMEDOUT => 10060,
            libc::ECONNREFUSED => 10061,
            libc::EHOSTUNREACH => 10065,
            libc::EACCES => 10013,
            libc::EFAULT => 10014,
            libc::EINTR => 10004,
            _ => 10022, // WSAEINVAL
        }
    }

    pub fn host_name() -> String {
        let mut b = [0u8; 256];
        unsafe { libc::gethostname(b.as_mut_ptr() as *mut _, b.len()) };
        let n = b.iter().position(|&c| c == 0).unwrap_or(0);
        String::from_utf8_lossy(&b[..n]).into_owned()
    }

    /// The host's IPv4 addresses (network order), the ones on a network
    /// first.
    pub fn local_addresses() -> Vec<u32> {
        let mut out = Vec::new();
        let mut loopback = Vec::new();
        unsafe {
            let mut ifs: *mut libc::ifaddrs = std::ptr::null_mut();
            if libc::getifaddrs(&mut ifs) == 0 {
                let mut p = ifs;
                while !p.is_null() {
                    let a = (*p).ifa_addr;
                    if !a.is_null() && (*a).sa_family as i32 == libc::AF_INET && (*p).ifa_flags & libc::IFF_UP as u32 != 0 {
                        let ip = (*(a as *const libc::sockaddr_in)).sin_addr.s_addr;
                        if (*p).ifa_flags & libc::IFF_LOOPBACK as u32 != 0 { loopback.push(ip) } else { out.push(ip) }
                    }
                    p = (*p).ifa_next;
                }
                libc::freeifaddrs(ifs);
            }
        }
        out.extend(loopback);
        out
    }
}

#[cfg(windows)]
mod sys {
    use super::{Addr, Polled, Ready};
    use std::io;
    use windows_sys::Win32::Networking::WinSock as ws;
    use ws::{AF_INET, FIONBIO, FIONREAD, INVALID_SOCKET, LINGER, POLLERR, POLLHUP, POLLNVAL, POLLRDBAND, POLLRDNORM, POLLWRNORM, SOCKADDR_IN, SOCKET_ERROR, SOL_SOCKET, SO_LINGER, WSADATA, WSAPOLLFD};

    pub type Raw = usize;

    /// Winsock started (once).
    fn started() {
        static S: std::sync::Once = std::sync::Once::new();
        S.call_once(|| unsafe {
            let mut d: WSADATA = std::mem::zeroed();
            ws::WSAStartup(0x0202, &mut d);
        });
    }

    fn sockaddr(a: &Addr) -> SOCKADDR_IN {
        let mut s: SOCKADDR_IN = unsafe { std::mem::zeroed() };
        s.sin_family = AF_INET;
        s.sin_port = a.port;
        s.sin_addr.S_un.S_addr = a.ip;
        s
    }

    fn addr(s: &SOCKADDR_IN) -> Addr {
        Addr { ip: unsafe { s.sin_addr.S_un.S_addr }, port: s.sin_port }
    }

    const LEN: i32 = std::mem::size_of::<SOCKADDR_IN>() as i32;

    fn err() -> io::Error {
        io::Error::from_raw_os_error(unsafe { ws::WSAGetLastError() })
    }

    fn ok(r: i32) -> io::Result<usize> {
        if r == SOCKET_ERROR { Err(err()) } else { Ok(r as usize) }
    }

    pub fn socket(af: i32, ty: i32, proto: i32) -> io::Result<Raw> {
        started();
        let s = unsafe { ws::socket(af, ty, proto) };
        if s == INVALID_SOCKET { Err(err()) } else { Ok(s) }
    }

    pub fn close(f: Raw) -> io::Result<()> {
        ok(unsafe { ws::closesocket(f) }).map(|_| ())
    }

    pub fn shutdown(f: Raw, how: i32) -> io::Result<()> {
        ok(unsafe { ws::shutdown(f, how as _) }).map(|_| ())
    }

    pub fn bind(f: Raw, a: &Addr) -> io::Result<()> {
        let s = sockaddr(a);
        ok(unsafe { ws::bind(f, &s as *const _ as *const _, LEN) }).map(|_| ())
    }

    pub fn connect(f: Raw, a: &Addr) -> io::Result<()> {
        let s = sockaddr(a);
        ok(unsafe { ws::connect(f, &s as *const _ as *const _, LEN) }).map(|_| ())
    }

    pub fn listen(f: Raw, backlog: i32) -> io::Result<()> {
        ok(unsafe { ws::listen(f, backlog) }).map(|_| ())
    }

    pub fn accept(f: Raw) -> io::Result<(Raw, Addr)> {
        let mut s: SOCKADDR_IN = unsafe { std::mem::zeroed() };
        let mut len = LEN;
        let n = unsafe { ws::accept(f, &mut s as *mut _ as *mut _, &mut len) };
        if n == INVALID_SOCKET { Err(err()) } else { Ok((n, addr(&s))) }
    }

    pub fn name(f: Raw, peer: bool) -> io::Result<Addr> {
        let mut s: SOCKADDR_IN = unsafe { std::mem::zeroed() };
        let mut len = LEN;
        let p = &mut s as *mut _ as *mut _;
        ok(unsafe { if peer { ws::getpeername(f, p, &mut len) } else { ws::getsockname(f, p, &mut len) } })?;
        Ok(addr(&s))
    }

    pub fn send(f: Raw, buf: &[u8], flags: i32, to: Option<&Addr>) -> io::Result<usize> {
        let n = buf.len().min(i32::MAX as usize) as i32;
        ok(unsafe {
            match to {
                Some(a) => ws::sendto(f, buf.as_ptr(), n, flags, &sockaddr(a) as *const _ as *const _, LEN),
                None => ws::send(f, buf.as_ptr(), n, flags as _),
            }
        })
    }

    pub fn recv(f: Raw, buf: &mut [u8], flags: i32) -> io::Result<(usize, Addr)> {
        let mut s: SOCKADDR_IN = unsafe { std::mem::zeroed() };
        let mut len = LEN;
        let n = buf.len().min(i32::MAX as usize) as i32;
        let r = ok(unsafe { ws::recvfrom(f, buf.as_mut_ptr(), n, flags, &mut s as *mut _ as *mut _, &mut len) })?;
        Ok((r, addr(&s)))
    }

    pub fn set_nonblocking(f: Raw, on: bool) -> io::Result<()> {
        let mut v: u32 = on as u32;
        ok(unsafe { ws::ioctlsocket(f, FIONBIO, &mut v) }).map(|_| ())
    }

    pub fn available(f: Raw) -> io::Result<u32> {
        let mut v: u32 = 0;
        ok(unsafe { ws::ioctlsocket(f, FIONREAD as _, &mut v) })?;
        Ok(v)
    }

    pub fn set_int(f: Raw, level: i32, opt: i32, v: i32) -> io::Result<()> {
        ok(unsafe { ws::setsockopt(f, level, opt, &v as *const _ as *const u8, 4) }).map(|_| ())
    }

    pub fn get_int(f: Raw, level: i32, opt: i32) -> io::Result<i32> {
        let mut v: i32 = 0;
        let mut l = 4;
        ok(unsafe { ws::getsockopt(f, level, opt, &mut v as *mut _ as *mut u8, &mut l) })?;
        Ok(v)
    }

    pub fn set_linger(f: Raw, on: bool, secs: u16) -> io::Result<()> {
        let l = LINGER { l_onoff: on as u16, l_linger: secs };
        ok(unsafe { ws::setsockopt(f, SOL_SOCKET, SO_LINGER, &l as *const _ as *const u8, std::mem::size_of::<LINGER>() as i32) }).map(|_| ())
    }

    pub fn poll(fs: &[(Raw, Ready)], ms: i32) -> io::Result<Vec<Polled>> {
        let mut p: Vec<WSAPOLLFD> = fs.iter().map(|&(fd, r)| WSAPOLLFD { fd, events: if r == Ready::Read { POLLRDNORM } else { POLLWRNORM }, revents: 0 }).collect();
        ok(unsafe { ws::WSAPoll(p.as_mut_ptr(), p.len() as u32, ms) })?;
        Ok(p.iter()
            .map(|p| {
                let (r, gone) = (p.revents, POLLERR | POLLHUP);
                Polled {
                    read: r & (POLLRDNORM | gone) != 0,
                    write: r & (POLLWRNORM | gone) != 0,
                    except: r & POLLRDBAND != 0,
                    invalid: r & POLLNVAL != 0,
                }
            })
            .collect())
    }

    /// Winsock's errors are the guest's.
    pub fn wsa_error(e: &io::Error) -> u32 {
        e.raw_os_error().unwrap_or(10022) as u32
    }

    pub fn host_name() -> String {
        started();
        let mut b = [0u8; 256];
        unsafe { ws::gethostname(b.as_mut_ptr(), b.len() as i32) };
        let n = b.iter().position(|&c| c == 0).unwrap_or(0);
        String::from_utf8_lossy(&b[..n]).into_owned()
    }

    /// The host's IPv4 addresses (network order): its own name's, as
    /// Windows gives them; then the loopback.
    pub fn local_addresses() -> Vec<u32> {
        use std::net::ToSocketAddrs;
        let mut out: Vec<u32> = (host_name().as_str(), 0)
            .to_socket_addrs()
            .map(|a| a.filter_map(|a| if let std::net::SocketAddr::V4(v) = a { Some(u32::from_ne_bytes(v.ip().octets())) } else { None }).collect())
            .unwrap_or_default();
        out.push(u32::from_ne_bytes([127, 0, 0, 1]));
        out
    }
}

pub fn socket(af: i32, ty: i32, proto: i32) -> io::Result<Raw> {
    sys::socket(af, ty, proto)
}
pub fn close(f: Raw) -> io::Result<()> {
    sys::close(f)
}
pub fn shutdown(f: Raw, how: i32) -> io::Result<()> {
    sys::shutdown(f, how)
}
pub fn bind(f: Raw, a: &Addr) -> io::Result<()> {
    sys::bind(f, a)
}
pub fn connect(f: Raw, a: &Addr) -> io::Result<()> {
    sys::connect(f, a)
}
pub fn listen(f: Raw, backlog: i32) -> io::Result<()> {
    sys::listen(f, backlog)
}
pub fn accept(f: Raw) -> io::Result<(Raw, Addr)> {
    sys::accept(f)
}
/// The socket's own address, or (`peer`) the other end's.
pub fn name(f: Raw, peer: bool) -> io::Result<Addr> {
    sys::name(f, peer)
}
/// `send`, or `sendto` with `to`.
pub fn send(f: Raw, buf: &[u8], flags: i32, to: Option<&Addr>) -> io::Result<usize> {
    sys::send(f, buf, flags, to)
}
/// `recvfrom`: the bytes and who sent them.
pub fn recv(f: Raw, buf: &mut [u8], flags: i32) -> io::Result<(usize, Addr)> {
    sys::recv(f, buf, flags)
}
pub fn set_nonblocking(f: Raw, on: bool) -> io::Result<()> {
    sys::set_nonblocking(f, on)
}
/// Bytes waiting to be read (FIONREAD).
pub fn available(f: Raw) -> io::Result<u32> {
    sys::available(f)
}
/// An int option, Windows' level and number.
pub fn set_int(f: Raw, level: i32, opt: i32, v: i32) -> io::Result<()> {
    sys::set_int(f, level, opt, v)
}
pub fn get_int(f: Raw, level: i32, opt: i32) -> io::Result<i32> {
    sys::get_int(f, level, opt)
}
pub fn set_linger(f: Raw, on: bool, secs: u16) -> io::Result<()> {
    sys::set_linger(f, on, secs)
}
/// Waits up to `ms` (-1: no end) until one of `fs` is ready.
pub fn poll(fs: &[(Raw, Ready)], ms: i32) -> io::Result<Vec<Polled>> {
    sys::poll(fs, ms)
}
/// The WSA error (the guest's number) of a host error.
pub fn wsa_error(e: &io::Error) -> u32 {
    sys::wsa_error(e)
}
pub fn host_name() -> String {
    sys::host_name()
}
/// Whether an error says the call would block.
pub fn would_block(e: &io::Error) -> bool {
    wsa_error(e) == 10035
}
