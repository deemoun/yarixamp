//! Blocking API 1 client. No player dependency, background threads or implicit I/O.
pub use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};

pub const API: u64 = 1;
pub const MAX_LINE: usize = 1 << 20;

/// Shared desktop commands. Use Host::send for capability-specific extensions.
#[derive(Debug, Clone, Copy)]
pub enum Command<'a> {
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    Get,
    Seek(f64),
    Volume(u8),
    Balance(i8),
    Status(&'a str),
}

pub struct Host<'a> {
    output: &'a mut dyn Write,
    supports: Option<Value>,
    settings: Value,
    offline: bool,
}

impl Host<'_> {
    pub fn supports(&self, capability: &str) -> bool {
        self.supports
            .as_ref()
            .and_then(Value::as_array)
            .is_some_and(|a| a.iter().any(|v| v == capability))
    }
    pub fn offline(&self) -> bool {
        self.offline
    }
    pub fn setting(&self, key: &str) -> &Value {
        &self.settings[key]
    }

    pub fn command(&mut self, command: Command<'_>) -> io::Result<()> {
        use Command::*;
        let value = match command {
            Play => json!({"cmd":"play"}),
            Pause => json!({"cmd":"pause"}),
            Stop => json!({"cmd":"stop"}),
            Next => json!({"cmd":"next"}),
            Previous => json!({"cmd":"previous"}),
            Get => json!({"cmd":"get"}),
            Seek(n) if n.is_finite() && n >= 0. => json!({"cmd":"seek","seconds":n}),
            Volume(n) if n <= 100 => json!({"cmd":"volume","value":n}),
            Balance(n) if (-100..=100).contains(&n) => json!({"cmd":"balance","value":n}),
            Status(text) if !text.is_empty() => {
                json!({"cmd":"status","text":text.chars().take(200).collect::<String>()})
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Invalid command value",
                ));
            }
        };
        self.send(value)
    }

    /// Extension commands and request IDs. Check supports() and the contract first.
    pub fn send(&mut self, value: Value) -> io::Result<()> {
        if value["cmd"].as_str().is_none_or(str::is_empty) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Expected a command",
            ));
        }
        let mut bytes = serde_json::to_vec(&value)?;
        if bytes.len() > MAX_LINE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Command too large",
            ));
        }
        bytes.push(b'\n');
        self.output.write_all(&bytes)?;
        self.output.flush()
    }
}

pub fn run(handler: impl FnMut(&mut Host<'_>, &str, &Value) -> io::Result<()>) -> io::Result<()> {
    serve(io::stdin().lock(), io::stdout().lock(), handler)
}

/// Use explicit streams for offline tests. Only API 1 hello starts a session.
pub fn serve(
    mut input: impl BufRead,
    mut output: impl Write,
    mut handler: impl FnMut(&mut Host<'_>, &str, &Value) -> io::Result<()>,
) -> io::Result<()> {
    let mut host = Host {
        output: &mut output,
        supports: None,
        settings: Value::Null,
        offline: true,
    };
    let mut line = Vec::new();
    loop {
        line.clear();
        if input
            .by_ref()
            .take(MAX_LINE as u64 + 2)
            .read_until(b'\n', &mut line)?
            == 0
        {
            return Ok(());
        }
        if line.last() == Some(&b'\n') {
            line.pop();
        }
        if line.len() > MAX_LINE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Event too large",
            ));
        }
        let Ok(event) = serde_json::from_slice::<Value>(&line) else {
            continue;
        };
        let Some(kind) = event["event"].as_str() else {
            continue;
        };
        match kind {
            "quit" => return Ok(()),
            "hello" if event["api"] != API || host.supports.is_some() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Unexpected API handshake",
                ));
            }
            "hello" => host.supports = Some(event["supports"].clone()),
            _ if host.supports.is_none() => continue,
            _ => {}
        }
        if matches!(kind, "hello" | "settings") {
            host.offline = event["offline"] != false;
            host.settings = event["settings"].clone();
        }
        handler(&mut host, kind, &event)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Command::*;

    #[test]
    fn lifecycle() {
        let mut output = Vec::new();
        let input = br#"{"event":"track"}
broken JSON
{"event":"hello","api":1,"supports":["player"],"settings":{"title":"A"}}
{"event":"future"}
{"event":"settings","offline":false,"settings":{"title":"B"}}
{"event":"settings","offline":true,"settings":{}}
{"event":"error","code":"denied"}
{"event":"quit"}
{"event":"track"}
"#;
        serve(&input[..], &mut output, |host, kind, event| {
            assert!(host.supports("player") && !host.supports("audio.process"));
            match kind {
                "hello" => assert!(host.offline() && host.setting("title") == "A"),
                "settings" if !host.offline() => assert_eq!(host.setting("title"), "B"),
                "settings" => assert!(host.setting("title").is_null()),
                "error" => return host.command(Status(event["code"].as_str().unwrap())),
                "future" => (),
                _ => panic!("Unexpected callback: {kind}"),
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&output).unwrap(),
            json!({"cmd":"status","text":"denied"})
        );
    }

    #[test]
    fn bounds_and_eof() {
        let mut output = Vec::new();
        serve(
            &br#"{"event":"hello","api":1}"#[..],
            &mut output,
            |host, _, _| {
                for invalid in [
                    Seek(-1.),
                    Seek(f64::NAN),
                    Volume(101),
                    Balance(-101),
                    Status(""),
                ] {
                    assert!(host.command(invalid).is_err());
                }
                assert!(
                    host.send(json!({"cmd":"status","text":"x".repeat(MAX_LINE)}))
                        .is_err()
                );
                for cmd in [
                    Play,
                    Pause,
                    Stop,
                    Next,
                    Previous,
                    Get,
                    Volume(100),
                    Balance(-100),
                    Seek(0.),
                    Status(&"я".repeat(201)),
                ] {
                    host.command(cmd)?;
                }
                Ok(())
            },
        )
        .unwrap();
        let lines: Vec<Value> = output
            .lines()
            .map(|v| serde_json::from_str(&v.unwrap()).unwrap())
            .collect();
        assert_eq!(lines.len(), 10);
        assert_eq!(lines[9]["text"].as_str().unwrap().chars().count(), 200);
        for bad in [
            br#"{"event":"hello","api":2}"#.to_vec(),
            vec![b'x'; MAX_LINE + 1],
        ] {
            assert!(serve(&bad[..], io::sink(), |_, _, _| Ok(())).is_err());
        }
    }
}
