//! pinboard-discovery: pluggable discovery over stdin/stdout.
//! Extra modes: `--install <sketchbook>` / `--uninstall <sketchbook>`.
use pinboard_discovery::protocol::{self, Command};
use pinboard_discovery::state::{self, PortEntry};
use pinboard_discovery::{install, sys};
use std::io::Write;
use std::sync::mpsc;
use std::time::Duration;

fn emit(s: &str) {
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{s}");
    let _ = o.flush();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(mode) = args
        .get(1)
        .map(String::as_str)
        .filter(|m| *m == "--install" || *m == "--uninstall")
    {
        let Some(sk) = args.get(2) else {
            eprintln!("usage: pinboard-discovery {mode} <sketchbook>");
            std::process::exit(2);
        };
        let sk = std::path::Path::new(sk);
        let r = if mode == "--install" {
            let exe = std::env::current_exe().expect("current exe");
            install::install(sk, &exe, &exe.with_file_name("pinboard-monitor"))
                .map(|p| format!("installed {}", p.display()))
        } else {
            install::uninstall(sk).map(|_| "uninstalled".to_string())
        };
        match r {
            Ok(m) => println!("{m}"),
            Err(e) => {
                eprintln!("{mode} failed: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let env = std::env::var("PINBOARD_PORTS_DIR").ok();
    let xdg = std::env::var("XDG_CONFIG_HOME").ok();
    let appdata = std::env::var("APPDATA").ok();
    let home = std::env::var("HOME").ok();
    let dir = state::default_dir(
        env.as_deref(),
        xdg.as_deref(),
        appdata.as_deref(),
        home.as_deref(),
    );
    if dir.is_none() {
        eprintln!("pinboard-discovery: no ports dir (HOME unset); reporting no ports");
    }
    let snapshot = || {
        dir.as_deref()
            .map(|d| state::read_ports(d, &sys::pid_alive))
            .unwrap_or_default()
    };

    let (tx, rx) = mpsc::channel::<Option<Result<String, String>>>();
    std::thread::spawn(move || {
        let mut r = std::io::BufReader::new(std::io::stdin().lock());
        loop {
            let msg = match protocol::read_line(&mut r) {
                Ok(protocol::Input::Text(l)) => Ok(l),
                Ok(protocol::Input::TooLong) => Err("Line too long".to_string()),
                Ok(protocol::Input::Eof) | Err(_) => break,
            };
            if tx.send(Some(msg)).is_err() {
                return;
            }
        }
        let _ = tx.send(None);
    });

    let mut sync = false;
    let mut known: Vec<PortEntry> = Vec::new();
    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Ok(Some(Err(m))) => emit(&protocol::command_error(&m)),
            Ok(Some(Ok(l))) => {
                if l.trim().is_empty() {
                    continue;
                }
                match protocol::parse_command(&l) {
                    Err(m) => emit(&protocol::command_error(&m)),
                    Ok(Command::Hello { .. }) => emit(&protocol::hello()),
                    Ok(Command::Start) => {
                        emit(&protocol::ok("start"));
                    }
                    Ok(Command::Stop) => {
                        sync = false;
                        emit(&protocol::ok("stop"));
                    }
                    Ok(Command::Quit) => {
                        emit(&protocol::ok("quit"));
                        return;
                    }
                    // arduino-cli sends START_SYNC straight after HELLO, so LIST and
                    // START_SYNC implicitly start the discovery (the tool is stateless).
                    Ok(Command::List) => emit(&protocol::list(&snapshot())),
                    Ok(Command::StartSync) => {
                        sync = true;
                        emit(&protocol::ok("start_sync"));
                        known = snapshot();
                        for p in &known {
                            emit(&protocol::add(p));
                        }
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if sync {
                    let now = snapshot();
                    for ev in protocol::diff(&known, &now) {
                        emit(&ev);
                    }
                    known = now;
                }
            }
        }
    }
}
