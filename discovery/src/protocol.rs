//! Pluggable discovery protocol: command parsing and event serialization.
use crate::state::PortEntry;
use serde_json::{json, Value};

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Hello { version: u32, user_agent: String },
    Start,
    Stop,
    Quit,
    List,
    StartSync,
}

/// Parse one input line. `Err` carries the text for a `command_error` message.
pub fn parse_command(line: &str) -> Result<Command, String> {
    let line = line.trim();
    let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim();
    match word.to_ascii_uppercase().as_str() {
        "HELLO" => {
            let (v, ua) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            let version: u32 = v
                .parse()
                .map_err(|_| format!("Invalid HELLO version: {v:?}"))?;
            let ua = ua.trim();
            if ua.len() < 2
                || !ua.starts_with('"')
                || !ua.ends_with('"')
                || ua[1..ua.len() - 1].contains('"')
            {
                return Err("Invalid HELLO user agent".into());
            }
            Ok(Command::Hello {
                version,
                user_agent: ua[1..ua.len() - 1].to_string(),
            })
        }
        "START" if rest.is_empty() => Ok(Command::Start),
        "STOP" if rest.is_empty() => Ok(Command::Stop),
        "QUIT" if rest.is_empty() => Ok(Command::Quit),
        "LIST" if rest.is_empty() => Ok(Command::List),
        "START_SYNC" if rest.is_empty() => Ok(Command::StartSync),
        _ => Err(format!("Unknown command {line}")),
    }
}

/// Longest accepted input line, in bytes.
pub const MAX_LINE: usize = 8 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Input {
    Text(String),
    TooLong,
    Eof,
}

/// Read one line with bounded memory. Over-long lines are discarded up to the next
/// newline; invalid UTF-8 is replaced lossily (so it yields a command error later).
pub fn read_line<R: std::io::BufRead>(r: &mut R) -> std::io::Result<Input> {
    use std::io::{BufRead, Read};
    let mut buf = Vec::new();
    let n = r
        .by_ref()
        .take(MAX_LINE as u64 + 1)
        .read_until(b'\n', &mut buf)?;
    if n == 0 {
        return Ok(Input::Eof);
    }
    if buf.len() > MAX_LINE && !buf.ends_with(b"\n") {
        loop {
            let (done, used) = {
                let b = r.fill_buf()?;
                match b.iter().position(|&c| c == b'\n') {
                    _ if b.is_empty() => (true, 0),
                    Some(i) => (true, i + 1),
                    None => (false, b.len()),
                }
            };
            r.consume(used);
            if done {
                break;
            }
        }
        return Ok(Input::TooLong);
    }
    Ok(Input::Text(String::from_utf8_lossy(&buf).into_owned()))
}

fn line(v: Value) -> String {
    v.to_string()
}

pub fn hello() -> String {
    line(json!({"eventType":"hello","protocolVersion":1,"message":"OK"}))
}
pub fn ok(event: &str) -> String {
    line(json!({"eventType":event,"message":"OK"}))
}
pub fn error(event: &str, message: &str) -> String {
    line(json!({"eventType":event,"error":true,"message":message}))
}
pub fn command_error(message: &str) -> String {
    error("command_error", message)
}

pub fn port_json(p: &PortEntry) -> Value {
    let mut v = json!({
        "address": p.address,
        "label": p.address,
        "protocol": "pinboard",
        "protocolLabel": "Pinboard virtual serial port",
        "hardwareId": p.id,
        "properties": {
            "serialNumber": p.id,
            "name": p.address,
        },
    });
    // Arduino's USB IDs only on explicit opt-in (default off): the IDE then picks the board.
    if p.identify_as_arduino {
        v["properties"]["vid"] = json!(p.board.vid());
        v["properties"]["pid"] = json!(p.board.pid());
    }
    v
}

pub fn list(ports: &[PortEntry]) -> String {
    line(json!({"eventType":"list","ports":ports.iter().map(port_json).collect::<Vec<_>>()}))
}
pub fn add(p: &PortEntry) -> String {
    line(json!({"eventType":"add","port":port_json(p)}))
}
pub fn remove(address: &str) -> String {
    line(json!({"eventType":"remove","port":{"address":address,"protocol":"pinboard"}}))
}

/// Diff two snapshots into add/remove event lines (changed entries are re-added).
pub fn diff(old: &[PortEntry], new: &[PortEntry]) -> Vec<String> {
    let mut out = Vec::new();
    for o in old {
        if !new.iter().any(|n| n.address == o.address) {
            out.push(remove(&o.address));
        }
    }
    for n in new {
        if old.iter().find(|o| o.address == n.address) != Some(n) {
            out.push(add(n));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Board;

    fn p(addr: &str, b: Board) -> PortEntry {
        PortEntry {
            id: "i1".into(),
            address: addr.into(),
            board: b,
            pid: 1,
            identify_as_arduino: false,
        }
    }

    fn on(addr: &str, b: Board) -> PortEntry {
        PortEntry {
            identify_as_arduino: true,
            ..p(addr, b)
        }
    }

    #[test]
    fn parses_commands() {
        assert_eq!(
            parse_command("HELLO 1 \"arduino-cli 1.2.0\"\n"),
            Ok(Command::Hello {
                version: 1,
                user_agent: "arduino-cli 1.2.0".into()
            })
        );
        assert_eq!(parse_command("START"), Ok(Command::Start));
        assert_eq!(parse_command("list\r\n"), Ok(Command::List));
        assert_eq!(parse_command("START_SYNC"), Ok(Command::StartSync));
        assert_eq!(parse_command("STOP"), Ok(Command::Stop));
        assert_eq!(parse_command("QUIT"), Ok(Command::Quit));
    }

    #[test]
    fn rejects_malformed() {
        for bad in [
            "",
            "FOO",
            "HELLO",
            "HELLO x \"a\"",
            "HELLO 1 noquotes",
            "HELLO 1 \"a\"b\"",
            "START now",
            "LIST 1",
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
        let e: Value = serde_json::from_str(&command_error("Unknown command FOO")).unwrap();
        assert_eq!(e["eventType"], "command_error");
        assert_eq!(e["error"], true);
    }

    #[test]
    fn simple_replies() {
        let h: Value = serde_json::from_str(&hello()).unwrap();
        assert_eq!(h["eventType"], "hello");
        assert_eq!(h["protocolVersion"], 1);
        let s: Value = serde_json::from_str(&ok("start_sync")).unwrap();
        assert_eq!(s["eventType"], "start_sync");
        assert_eq!(s["message"], "OK");
    }

    #[test]
    fn port_schema() {
        let v: Value = serde_json::from_str(&add(&on("/tmp/pty", Board::Uno))).unwrap();
        assert_eq!(v["eventType"], "add");
        let port = &v["port"];
        assert_eq!(port["address"], "/tmp/pty");
        assert_eq!(port["label"], "/tmp/pty");
        assert_eq!(port["protocol"], "pinboard");
        assert_eq!(port["properties"]["vid"], "0x2341");
        assert_eq!(port["properties"]["pid"], "0x0043");
        assert_eq!(port["properties"]["serialNumber"], "i1");
        let m: Value = serde_json::from_str(&list(&[on("/a", Board::Mega2560)])).unwrap();
        assert_eq!(m["ports"][0]["properties"]["pid"], "0x0042");
        let r: Value = serde_json::from_str(&remove("/a")).unwrap();
        assert_eq!(r["port"]["address"], "/a");
        assert_eq!(r["port"]["protocol"], "pinboard");
        assert!(r["port"].get("properties").is_none());
    }

    /// Captured from `main` before the opt-in existed: ON must reproduce it byte for byte.
    const GOLDEN_ADD_UNO: &str = r#"{"eventType":"add","port":{"address":"/tmp/pty","hardwareId":"i1","label":"/tmp/pty","properties":{"name":"/tmp/pty","pid":"0x0043","serialNumber":"i1","vid":"0x2341"},"protocol":"pinboard","protocolLabel":"Pinboard virtual serial port"}}"#;
    const GOLDEN_LIST_MEGA: &str = r#"{"eventType":"list","ports":[{"address":"/a","hardwareId":"i1","label":"/a","properties":{"name":"/a","pid":"0x0042","serialNumber":"i1","vid":"0x2341"},"protocol":"pinboard","protocolLabel":"Pinboard virtual serial port"}]}"#;

    #[test]
    fn on_matches_the_old_golden_output() {
        assert_eq!(add(&on("/tmp/pty", Board::Uno)), GOLDEN_ADD_UNO);
        assert_eq!(list(&[on("/a", Board::Mega2560)]), GOLDEN_LIST_MEGA);
    }

    #[test]
    fn off_has_no_vid_pid_or_2341_but_keeps_other_properties() {
        for b in [Board::Uno, Board::Mega2560] {
            let out = add(&p("/tmp/pty", b));
            assert!(
                !out.contains("2341") && !out.contains("vid") && !out.contains("\"pid\""),
                "{out}"
            );
            let v: Value = serde_json::from_str(&out).unwrap();
            let props = &v["port"]["properties"];
            assert_eq!(props["serialNumber"], "i1");
            assert_eq!(props["name"], "/tmp/pty");
            assert!(props.get("vid").is_none() && props.get("pid").is_none());
            let l = list(&[p("/a", b)]);
            assert!(!l.contains("2341") && !l.contains("0x004"), "{l}");
        }
    }

    #[test]
    fn toggling_the_flag_re_adds_the_port() {
        let off = p("/a", Board::Uno);
        let on = on("/a", Board::Uno);
        assert_eq!(
            diff(std::slice::from_ref(&off), std::slice::from_ref(&on)),
            vec![add(&on)]
        );
        assert_eq!(diff(&[on], std::slice::from_ref(&off)), vec![add(&off)]);
    }

    #[test]
    fn diffs() {
        let a = p("/a", Board::Uno);
        let b = p("/b", Board::Uno);
        assert_eq!(diff(&[], std::slice::from_ref(&a)).len(), 1);
        assert!(diff(std::slice::from_ref(&a), std::slice::from_ref(&a)).is_empty());
        let ev = diff(std::slice::from_ref(&a), std::slice::from_ref(&b));
        assert!(ev[0].contains("remove") && ev[1].contains("add"));
        let mut a2 = a.clone();
        a2.board = Board::Mega2560;
        assert!(diff(&[a], &[a2])[0].contains("add"));
    }

    #[test]
    fn bounded_reader() {
        let mut data = vec![b'A'; 1 << 20];
        data.extend_from_slice(b"\n\xff\xfe\x00garbage\nLIST\nQUIT");
        let mut r = std::io::BufReader::with_capacity(64, std::io::Cursor::new(data));
        assert_eq!(read_line(&mut r).unwrap(), Input::TooLong);
        let Input::Text(g) = read_line(&mut r).unwrap() else {
            panic!()
        };
        assert!(parse_command(&g).is_err());
        assert_eq!(read_line(&mut r).unwrap(), Input::Text("LIST\n".into()));
        assert_eq!(read_line(&mut r).unwrap(), Input::Text("QUIT".into()));
        assert_eq!(read_line(&mut r).unwrap(), Input::Eof);
        // 1 MB with no newline at all
        let mut r = std::io::BufReader::new(std::io::Cursor::new(vec![b'x'; 1 << 20]));
        assert_eq!(read_line(&mut r).unwrap(), Input::TooLong);
        assert_eq!(read_line(&mut r).unwrap(), Input::Eof);
    }
}
