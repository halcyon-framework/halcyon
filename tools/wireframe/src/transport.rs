//! Bounded JSON lines with one request in flight between the worker and UI.

use std::{
    io::{self, BufRead, Write},
    sync::mpsc::{self, Receiver, SyncSender},
};

use halcyon::core::app::UiWakeHandle;
use halcyon_wireframe::{Command, LIMITS, LiveError, Outcome};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id:      u64,
    command: Command,
}

#[derive(Serialize)]
struct Reply {
    id:      Option<u64>,
    #[serde(flatten)]
    outcome: Response,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Response {
    Ok { result: Outcome },
    Error { error: Problem },
}

#[derive(Serialize)]
struct Problem {
    kind:    &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    key:     Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    field:   Option<String>,
    message: String,
}

impl Problem {
    fn message(kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            kind,
            field: None,
            key: None,
            message: message.into(),
        }
    }

    fn from_live(error: LiveError) -> Self {
        if let LiveError::Design(error) = error {
            Self {
                kind:    "validation",
                key:     Some(error.key.0),
                field:   Some(error.field),
                message: error.reason,
            }
        } else {
            Self::message("live", error.to_string())
        }
    }
}

pub(crate) struct Pending {
    id:      u64,
    command: Command,
    result:  SyncSender<Reply>,
}

impl Pending {
    /// Split the owned command from its one-shot completion channel.
    pub fn parts(self) -> (Command, Completion) {
        (
            self.command,
            Completion {
                id:     self.id,
                result: self.result,
            },
        )
    }
}

pub(crate) struct Completion {
    id:     u64,
    result: SyncSender<Reply>,
}

impl Completion {
    pub fn complete(self, outcome: Result<Outcome, LiveError>) {
        let outcome = match outcome {
            Ok(result) => Response::Ok { result },
            Err(error) => Response::Error {
                error: Problem::from_live(error),
            },
        };
        if let Err(error) = self.result.try_send(Reply { id: Some(self.id), outcome }) {
            eprintln!("Wireframe reply channel closed: {error}");
        }
    }

    pub fn refuse(self, message: String) {
        let outcome = Response::Error {
            error: Problem::message("intake", message),
        };
        if let Err(error) = self.result.try_send(Reply { id: Some(self.id), outcome }) {
            eprintln!("Wireframe reply channel closed: {error}");
        }
    }
}

pub(crate) fn start(wake: UiWakeHandle) -> Result<Receiver<Pending>, String> {
    let (send, receive) = mpsc::sync_channel(1);

    // SPEC-HAL-319A INV-319A-SETTLE and SPEC-HAL-409 INV-409-BOUNDED.
    // The blocking reader, backpressure and stdout writer are off the UI owner.
    // The thread is intentionally detached because stdin can remain open at exit.
    std::thread::Builder::new()
        .name("wireframe-stdio".into())
        .spawn(move || {
            let mut reader = io::stdin().lock();
            let mut writer = io::BufWriter::new(io::stdout());
            let result = serve(&mut reader, &mut writer, |request| {
                let (result, wait) = mpsc::sync_channel(1);
                send.send(Pending {
                    id: request.id,
                    command: request.command,
                    result,
                })
                .ok()?;
                wake.wake().ok()?;

                wait.recv().ok()
            });

            if let Err(error) = result {
                eprintln!("Wireframe stdio: {error}");
            }
        })
        .map_err(|error| error.to_string())?;

    Ok(receive)
}

enum Line {
    Bytes(Vec<u8>),
    TooLong,
}

fn line(reader: &mut impl BufRead, limit: usize) -> io::Result<Option<Line>> {
    let mut bytes = Vec::new();
    let mut too_long = false;

    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return Ok(if too_long {
                Some(Line::TooLong)
            } else if bytes.is_empty() {
                None
            } else {
                Some(Line::Bytes(bytes))
            });
        }

        let newline = available.iter().position(|byte| *byte == b'\n');
        let count = newline.unwrap_or(available.len());
        if !too_long {
            if count > limit - bytes.len() {
                too_long = true;
            } else {
                bytes.extend_from_slice(&available[..count]);
            }
        }
        reader.consume(count + usize::from(newline.is_some()));
        if newline.is_some() {
            return Ok(Some(if too_long { Line::TooLong } else { Line::Bytes(bytes) }));
        }
    }
}

fn decode(line: Line) -> Result<Request, Reply> {
    let Line::Bytes(bytes) = line else {
        return Err(Reply {
            id:      None,
            outcome: Response::Error {
                error: Problem::message("protocol", "line exceeds the byte limit"),
            },
        });
    };
    serde_json::from_slice::<Request>(&bytes).map_err(|error| {
        let id = serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()
            .and_then(|value| value.get("id").and_then(serde_json::Value::as_u64));
        Reply {
            id,
            outcome: Response::Error {
                error: Problem::message("protocol", error.to_string()),
            },
        }
    })
}

fn serve(reader: &mut impl BufRead, writer: &mut impl Write, mut deliver: impl FnMut(Request) -> Option<Reply>) -> io::Result<()> {
    while let Some(input) = line(reader, LIMITS.line_bytes)? {
        let reply = match decode(input) {
            Ok(request) => {
                let Some(reply) = deliver(request) else { break };
                reply
            }
            Err(error) => error,
        };

        serde_json::to_writer(&mut *writer, &reply)?;
        writer.write_all(b"\n")?;
        writer.flush()?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufReader, Cursor};

    #[test]
    fn duplicate_slot_lists_are_refused_before_compose_or_add_can_settle() {
        use halcyon_wireframe::{Design, Document};

        let repeated_slots = r#""slots":{"content":[{"key":"original","widget":{"kind":"Button","properties":{}}}],"content":[]}"#;
        let root = format!(r#"{{"key":"root","widget":{{"kind":"Flex","properties":{{}}}},{repeated_slots}}}"#);
        let bad_design = format!(r#"{{"version":1,"root":{root}}}"#);
        assert!(Design::from_json(bad_design.as_bytes()).unwrap_err().reason.contains("duplicate slot"));
        let bad_branch = format!(r#"{{"key":"group","widget":{{"kind":"Flex","properties":{{}}}},{repeated_slots}}}"#);
        let input = format!(
            "{{\"id\":1,\"command\":{{\"op\":\"compose\",\"design\":{bad_design}}}}}\n\
             {{\"id\":2,\"command\":{{\"op\":\"add_widget\",\"at\":{{\"parent\":\"root\"}},\"node\":{bad_branch}}}}}\n\
             {{\"id\":3,\"command\":{{\"op\":\"snapshot\"}}}}\n"
        );
        let baseline = crate::storage::Template::Settings.design().unwrap();
        let mut document = Document::new(baseline.clone()).unwrap();
        let mut output = Vec::new();
        serve(&mut Cursor::new(input), &mut output, |request| {
            assert_eq!(request.command, Command::Snapshot);
            let result = document.execute(request.command).unwrap();
            Some(Reply {
                id:      Some(request.id),
                outcome: Response::Ok { result },
            })
        })
        .unwrap();

        let replies: Vec<serde_json::Value> = std::str::from_utf8(&output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(replies.len(), 3);
        for (index, reply) in replies[..2].iter().enumerate() {
            assert_eq!(reply["id"], (index + 1) as u64);
            assert_eq!(reply["status"], "error");
            assert!(reply["error"]["message"].as_str().unwrap().contains("duplicate slot"));
        }
        assert_eq!(replies[2]["id"], 3);
        assert_eq!(replies[2]["result"]["design"], serde_json::to_value(baseline).unwrap());
        assert_eq!(document.history().undo, 0);
    }

    #[test]
    fn bounded_framing_keeps_order_and_recovers_after_a_long_line() {
        let mut bytes = vec![b'x'; LIMITS.line_bytes + 1];
        bytes.extend_from_slice(b"\n{bad\n{\"id\":12,\"command\":{\"op\":\"save\",\"path\":\"file\"}}\n{\"id\":13,\"command\":{\"op\":\"snapshot\"}}\n");
        let mut input = BufReader::with_capacity(19, Cursor::new(bytes));
        let mut output = Vec::new();
        serve(&mut input, &mut output, |request| {
            assert_eq!(request.command, Command::Snapshot);
            Some(Reply {
                id:      Some(request.id),
                outcome: Response::Ok {
                    result: Outcome::Snapshot {
                        design: halcyon_wireframe::Design::blank(),
                    },
                },
            })
        })
        .unwrap();

        let replies: Vec<serde_json::Value> = std::str::from_utf8(&output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(replies.len(), 4);
        assert!(replies[0]["id"].is_null());
        assert_eq!(replies[0]["error"]["kind"], "protocol");
        assert_eq!(replies[1]["status"], "error");
        assert_eq!(replies[2]["id"], 12);
        assert_eq!(replies[2]["status"], "error");
        assert_eq!(replies[3]["id"], 13);
        assert_eq!(replies[3]["result"]["design"]["version"], 1);
    }
}
