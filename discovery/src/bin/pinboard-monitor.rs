//! pinboard-monitor: Arduino pluggable monitor for the `pinboard` protocol.
//! Relays bytes between the TCP channel arduino-cli opens and the Pinboard pseudo-terminal,
//! opening it with a plain open(2): no TIOCMGET, no termios, so any monitor baud works.
#[cfg(unix)]
mod imp {
    use pinboard_discovery::monitor::{self, Command};
    use pinboard_discovery::protocol::{read_line, Input};
    use std::fs::OpenOptions;
    use std::io::{Read, Write};
    use std::net::{Shutdown, TcpStream};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    static OUT: Mutex<()> = Mutex::new(());

    fn emit(s: &str) {
        let _g = OUT.lock().unwrap_or_else(|e| e.into_inner());
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "{s}");
        let _ = o.flush();
    }

    struct Session {
        stop: Arc<AtomicBool>,
        sock: TcpStream,
        threads: Vec<std::thread::JoinHandle<()>>,
    }

    impl Session {
        fn close(self) {
            self.stop.store(true, Ordering::SeqCst);
            let _ = self.sock.shutdown(Shutdown::Both);
            for t in self.threads {
                let _ = t.join();
            }
        }
    }

    fn open(client: &str, port: &str) -> Result<Session, String> {
        let sock =
            TcpStream::connect(client).map_err(|e| format!("cannot connect to {client}: {e}"))?;
        let _ = sock.set_nodelay(true);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK)
            .open(port)
            .map_err(|e| format!("cannot open {port}: {e}"))?;
        let stop = Arc::new(AtomicBool::new(false));
        let mut rf = file.try_clone().map_err(|e| e.to_string())?;
        let mut wf = file;
        let mut s_out = sock.try_clone().map_err(|e| e.to_string())?;
        let mut s_in = sock.try_clone().map_err(|e| e.to_string())?;

        // pty -> client. poll with a timeout so CLOSE can stop the thread.
        let st1 = stop.clone();
        let t1 = std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            // Announce the close once, unless CLOSE/QUIT is what ended the session.
            let closed = |why: &str| {
                if !st1.load(Ordering::SeqCst) {
                    emit(&monitor::port_closed(why));
                }
            };
            while !st1.load(Ordering::SeqCst) {
                let mut p = libc::pollfd {
                    fd: rf.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                };
                // SAFETY: valid pollfd, count 1.
                let r = unsafe { libc::poll(&mut p, 1, 100) };
                if r <= 0 {
                    continue;
                }
                if p.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0 {
                    closed("port closed");
                    break;
                }
                match rf.read(&mut buf) {
                    // EOF: the pty master is gone.
                    Ok(0) => {
                        closed("port closed");
                        break;
                    }
                    Ok(n) => {
                        if s_out.write_all(&buf[..n]).is_err() {
                            closed("client connection lost");
                            break;
                        }
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                        ) => {}
                    Err(e) => {
                        closed(&format!("port read failed: {e}"));
                        break;
                    }
                }
            }
        });

        // client -> pty
        let st2 = stop.clone();
        let t2 = std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while !st2.load(Ordering::SeqCst) {
                match s_in.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let mut off = 0;
                        while off < n && !st2.load(Ordering::SeqCst) {
                            match wf.write(&buf[off..n]) {
                                Ok(k) => off += k,
                                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                    std::thread::sleep(Duration::from_millis(5));
                                }
                                Err(_) => return,
                            }
                        }
                    }
                }
            }
        });
        Ok(Session {
            stop,
            sock,
            threads: vec![t1, t2],
        })
    }

    pub fn run() {
        let mut baud = "9600".to_string();
        let mut session: Option<Session> = None;
        let mut r = std::io::BufReader::new(std::io::stdin().lock());
        loop {
            let l = match read_line(&mut r) {
                Ok(Input::Text(l)) => l,
                Ok(Input::TooLong) => {
                    emit(&monitor::error("command_error", "Line too long"));
                    continue;
                }
                Ok(Input::Eof) | Err(_) => break,
            };
            if l.trim().is_empty() {
                continue;
            }
            match monitor::parse_command(&l) {
                Err(m) => emit(&monitor::error("command_error", &m)),
                Ok(Command::Hello) => emit(&monitor::hello()),
                Ok(Command::Describe) => emit(&monitor::describe(&baud)),
                Ok(Command::Configure { name, value }) => {
                    if name != "baudrate" {
                        emit(&monitor::error(
                            "configure",
                            &format!("unknown parameter {name}"),
                        ));
                    } else if !monitor::valid_baud(&value) {
                        emit(&monitor::error(
                            "configure",
                            &format!("invalid baudrate {value}"),
                        ));
                    } else {
                        baud = value;
                        emit(&monitor::ok("configure"));
                    }
                }
                Ok(Command::Open { client, port }) => {
                    if session.is_some() {
                        emit(&monitor::error("open", "port already open"));
                        continue;
                    }
                    match open(&client, &port) {
                        Ok(s) => {
                            session = Some(s);
                            emit(&monitor::ok("open"));
                        }
                        Err(m) => emit(&monitor::error("open", &m)),
                    }
                }
                Ok(Command::Close) => match session.take() {
                    Some(s) => {
                        s.close();
                        emit(&monitor::ok("close"));
                    }
                    None => emit(&monitor::error("close", "port not open")),
                },
                Ok(Command::Quit) => {
                    if let Some(s) = session.take() {
                        s.close();
                    }
                    emit(&monitor::ok("quit"));
                    return;
                }
            }
        }
        if let Some(s) = session.take() {
            s.close();
        }
    }
}

#[cfg(unix)]
fn main() {
    imp::run()
}

#[cfg(not(unix))]
fn main() {
    eprintln!("pinboard-monitor is not implemented on this platform");
    std::process::exit(1);
}
