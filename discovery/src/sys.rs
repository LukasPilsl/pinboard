//! The only `unsafe` in this crate: process liveness check.

#[cfg(unix)]
extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

/// True if a process with this pid exists (EPERM counts as alive).
#[cfg(unix)]
pub fn pid_alive(pid: u32) -> bool {
    if pid == 0 || pid > i32::MAX as u32 {
        return false;
    }
    // SAFETY: signal 0 only checks existence; no signal is delivered.
    let r = unsafe { kill(pid as i32, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(1)
}

/// Windows is not implemented in the prototype: assume alive.
#[cfg(not(unix))]
pub fn pid_alive(_pid: u32) -> bool {
    true
}
