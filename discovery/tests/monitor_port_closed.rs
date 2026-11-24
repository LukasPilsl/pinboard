//! pinboard-monitor must announce `port_closed` when the pty master goes away.
#![cfg(unix)]
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::os::fd::{FromRawFd, OwnedFd};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// A scratch pty pair: the master is ours, the slave path goes to the monitor.
fn open_pty() -> (OwnedFd, String) {
    // SAFETY: plain libc pty calls; the master fd is wrapped in OwnedFd right away.
    unsafe {
        let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
        assert!(m >= 0, "posix_openpt failed");
        // Not inherited by the monitor child, or the slave would never hang up.
        assert_eq!(libc::fcntl(m, libc::F_SETFD, libc::FD_CLOEXEC), 0);
        assert_eq!(libc::grantpt(m), 0);
        assert_eq!(libc::unlockpt(m), 0);
        let path = std::ffi::CStr::from_ptr(libc::ptsname(m))
            .to_string_lossy()
            .into_owned();
        (OwnedFd::from_raw_fd(m), path)
    }
}

#[test]
fn master_close_emits_port_closed_once() {
    let (master, slave) = open_pty();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_pinboard-monitor"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());

    writeln!(stdin, "OPEN {addr} {slave}").unwrap();
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    assert!(line.contains("\"eventType\":\"open\""), "{line}");
    let (_client, _) = listener.accept().unwrap();

    // The pty host goes away: closing the master hangs up the slave the monitor holds.
    drop(master);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut l = String::new();
        let _ = out.read_line(&mut l);
        let _ = tx.send(l);
    });
    let t0 = Instant::now();
    let got = rx
        .recv_timeout(Duration::from_secs(3))
        .expect("no event after the pty master closed");
    assert!(got.contains("\"eventType\":\"port_closed\""), "{got}");
    assert!(
        t0.elapsed() < Duration::from_secs(2),
        "late: {:?}",
        t0.elapsed()
    );

    writeln!(stdin, "QUIT").unwrap();
    drop(stdin);
    assert!(child.wait().unwrap().success());
}
