//! Isolated OS peer-credential FFI boundary for `G-SEAL` (§26.4, ADR-SCOPE-04).
//!
//! This module contains the **single** audited FFI call in `fdcare-sealer`:
//! - Linux (`target_os = "linux"`): `getsockopt(fd, SOL_SOCKET, SO_PEERCRED, ...)`
//! - macOS (`target_os = "macos"`): `getpeereid(fd, &mut euid, &mut egid)`
//!
//! No other module in `fdcare-sealer` uses `unsafe`.

use std::io;
use std::os::unix::net::UnixStream;

/// Kernel-verified credentials of the connected peer on a Unix domain stream socket.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct PeerCred {
    pub uid: u32,
    pub gid: u32,
    pub pid: Option<i32>,
}

/// Query kernel-verified peer `(uid, gid, pid)` for a connected Unix stream socket
/// through one audited FFI call (`SO_PEERCRED` on Linux, `getpeereid` on macOS).
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
pub fn peer_credentials(stream: &UnixStream) -> io::Result<PeerCred> {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::os::fd::AsRawFd;

    // Linux asm-generic socket constants (`include/uapi/asm-generic/socket.h`).
    const SOL_SOCKET: i32 = 1;
    const SO_PEERCRED: i32 = 17;

    #[repr(C)]
    struct LinuxUCred {
        pid: i32,
        uid: u32,
        gid: u32,
    }

    unsafe extern "C" {
        fn getsockopt(
            sockfd: i32,
            level: i32,
            optname: i32,
            optval: *mut c_void,
            optlen: *mut u32,
        ) -> i32;
    }

    let fd = stream.as_raw_fd();
    let mut cred = LinuxUCred {
        pid: 0,
        uid: u32::MAX,
        gid: u32::MAX,
    };
    let expected_len = u32::try_from(size_of::<LinuxUCred>()).unwrap_or(12);
    let mut len = expected_len;

    // SAFETY:
    // - `fd` is a live open `AF_UNIX` stream socket borrowed from `stream`.
    // - `&raw mut cred` points to a fully initialized, properly aligned, writable
    //   `LinuxUCred` buffer of exactly `size_of::<LinuxUCred>()` bytes matching Linux
    //   `struct ucred`.
    // - `len` is initialized to `size_of::<LinuxUCred>()` and written by the kernel.
    // - We check `rc == 0 && len == expected_len` before returning the credentials.
    let rc = unsafe {
        getsockopt(
            fd,
            SOL_SOCKET,
            SO_PEERCRED,
            (&raw mut cred).cast::<c_void>(),
            &mut len,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    if len != expected_len {
        return Err(io::Error::other(format!(
            "SO_PEERCRED returned unexpected length {len} (expected {expected_len})"
        )));
    }
    Ok(PeerCred {
        uid: cred.uid,
        gid: cred.gid,
        pid: Some(cred.pid),
    })
}

/// Query kernel-verified peer `(uid, gid)` for a connected Unix stream socket
/// through one audited FFI call (`getpeereid` on macOS).
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub fn peer_credentials(stream: &UnixStream) -> io::Result<PeerCred> {
    use std::os::fd::AsRawFd;

    unsafe extern "C" {
        fn getpeereid(fildes: i32, euid: *mut u32, egid: *mut u32) -> i32;
    }

    let fd = stream.as_raw_fd();
    let mut euid: u32 = u32::MAX;
    let mut egid: u32 = u32::MAX;

    // SAFETY:
    // - `fd` is a live open `AF_UNIX` stream socket borrowed from `stream`.
    // - `&mut euid` and `&mut egid` are valid, aligned, non-null writable pointers
    //   matching Darwin `uid_t *` (`u32`) and `gid_t *` (`u32`).
    let rc = unsafe { getpeereid(fd, &mut euid, &mut egid) };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(PeerCred {
        uid: euid,
        gid: egid,
        pid: None,
    })
}

/// Fail closed on unsupported Unix targets so G-SEAL refuses `618`.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn peer_credentials(_stream: &UnixStream) -> io::Result<PeerCred> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "peer credentials require Linux SO_PEERCRED or macOS getpeereid",
    ))
}

/// Query the current process's kernel-verified effective `(uid, gid)` using an
/// ephemeral `UnixStream::pair()` through the same audited [`peer_credentials`] FFI call.
pub fn current_credentials() -> io::Result<PeerCred> {
    let (a, _b) = UnixStream::pair()?;
    peer_credentials(&a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socketpair_peer_credentials_matches_current_process() {
        let (a, b) = UnixStream::pair().expect("UnixStream::pair");
        let ca = peer_credentials(&a).expect("peer_credentials(a)");
        let cb = peer_credentials(&b).expect("peer_credentials(b)");
        assert_eq!(ca.uid, cb.uid);
        assert_eq!(ca.gid, cb.gid);
        let cur = current_credentials().expect("current_credentials");
        assert_eq!(cur.uid, ca.uid);
        assert_eq!(cur.gid, ca.gid);
    }
}
