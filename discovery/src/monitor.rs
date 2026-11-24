//! Pluggable monitor protocol for the `pinboard` port protocol: command parsing and event
//! lines. The tool itself (`pinboard-monitor`) lives in `src/bin/pinboard-monitor.rs`.
//!
//! Why this exists: the Arduino IDE's built-in serial monitor validates a port with the
//! TIOCMGET ioctl on open, which macOS pseudo-terminals reject. This monitor opens the pty
//! with a plain open(2) and relays bytes over the TCP channel arduino-cli gives it.
use serde_json::json;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Hello,
    Describe,
    Configure { name: String, value: String },
    Open { client: String, port: String },
    Close,
    Quit,
}

pub fn parse_command(line: &str) -> Result<Command, String> {
    let line = line.trim();
    let mut it = line.splitn(2, char::is_whitespace);
    let word = it.next().unwrap_or("");
    let rest = it.next().unwrap_or("").trim();
    match word.to_ascii_uppercase().as_str() {
        "HELLO" => Ok(Command::Hello),
        "DESCRIBE" if rest.is_empty() => Ok(Command::Describe),
        "CONFIGURE" => {
            let (n, v) = rest
                .split_once(char::is_whitespace)
                .ok_or("CONFIGURE needs a name and a value")?;
            Ok(Command::Configure {
                name: n.to_string(),
                value: v.trim().to_string(),
            })
        }
        "OPEN" => {
            // OPEN <client ip:port> <board port address>; the address may contain spaces.
            let (c, p) = rest
                .split_once(char::is_whitespace)
                .ok_or("OPEN needs a client address and a port")?;
            if p.trim().is_empty() {
                return Err("OPEN needs a port".into());
            }
            Ok(Command::Open {
                client: c.to_string(),
                port: p.trim().to_string(),
            })
        }
        "CLOSE" if rest.is_empty() => Ok(Command::Close),
        "QUIT" if rest.is_empty() => Ok(Command::Quit),
        _ => Err(format!("Unknown command {line}")),
    }
}

pub const BAUDS: [&str; 17] = [
    "300", "600", "1200", "2400", "4800", "9600", "14400", "19200", "28800", "38400", "57600",
    "115200", "230400", "250000", "500000", "1000000", "2000000",
];

pub fn hello() -> String {
    json!({"eventType":"hello","protocolVersion":1,"message":"OK"}).to_string()
}
pub fn ok(event: &str) -> String {
    json!({"eventType":event,"message":"OK"}).to_string()
}
pub fn error(event: &str, message: &str) -> String {
    json!({"eventType":event,"error":true,"message":message}).to_string()
}
pub fn describe(selected_baud: &str) -> String {
    json!({
        "eventType":"describe","message":"OK",
        "port_description":{
            "protocol":"pinboard",
            "configuration_parameters":{
                "baudrate":{
                    "label":"Baudrate","type":"enum",
                    "value":BAUDS,"selected":selected_baud,
                }
            }
        }
    })
    .to_string()
}
pub fn port_closed(message: &str) -> String {
    json!({"eventType":"port_closed","message":message}).to_string()
}

/// True if `v` is an accepted value for the `baudrate` parameter.
pub fn valid_baud(v: &str) -> bool {
    BAUDS.contains(&v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn parses() {
        assert_eq!(
            parse_command("HELLO 1 \"arduino-cli 1.2.0\""),
            Ok(Command::Hello)
        );
        assert_eq!(parse_command("describe\r\n"), Ok(Command::Describe));
        assert_eq!(
            parse_command("CONFIGURE baudrate 9600"),
            Ok(Command::Configure {
                name: "baudrate".into(),
                value: "9600".into()
            })
        );
        assert_eq!(
            parse_command("OPEN 127.0.0.1:5000 /dev/ttys001"),
            Ok(Command::Open {
                client: "127.0.0.1:5000".into(),
                port: "/dev/ttys001".into()
            })
        );
        assert_eq!(parse_command("CLOSE"), Ok(Command::Close));
        assert_eq!(parse_command("QUIT"), Ok(Command::Quit));
        for bad in [
            "",
            "FOO",
            "OPEN",
            "OPEN 1.2.3.4:5",
            "CONFIGURE x",
            "CLOSE now",
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn describe_schema() {
        let v: Value = serde_json::from_str(&describe("9600")).unwrap();
        assert_eq!(v["port_description"]["protocol"], "pinboard");
        assert_eq!(
            v["port_description"]["configuration_parameters"]["baudrate"]["selected"],
            "9600"
        );
        assert!(valid_baud("115200") && !valid_baud("abc"));
    }
}
