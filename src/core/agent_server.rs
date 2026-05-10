// SPEC-HAL-317: Agent WebSocket Server
//
// Bridges crossbeam agent channels to external agents via JSON/WebSocket.
// One dedicated thread, sync only. No async runtime.
// INV-317-3: Never blocks the render loop.

use crate::core::agent::{AgentAction, AgentActionSender, AgentEventReceiver};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use tungstenite::Message;
use tungstenite::accept;

/// Handle for the running agent server. Drop to shut down.
pub struct AgentServerHandle {
    shutdown: Arc<AtomicBool>,
    _thread: thread::JoinHandle<()>,
}

impl Drop for AgentServerHandle {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
    }
}

/// Start the agent WebSocket server on a dedicated thread.
pub fn start_agent_server(
    port: u16,
    event_rx: AgentEventReceiver,
    action_tx: AgentActionSender,
    wake_fn: Arc<dyn Fn() + Send + Sync>,
) -> AgentServerHandle {
    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_clone = shutdown.clone();

    let thread = thread::Builder::new()
        .name("halcyon-agent-server".into())
        .spawn(move || {
            run_server(port, event_rx, action_tx, shutdown_clone, wake_fn);
        })
        .expect("failed to spawn agent server thread");

    eprintln!("[AgentServer] Listening on ws://localhost:{}", port);

    AgentServerHandle {
        shutdown,
        _thread: thread,
    }
}

fn run_server(
    port: u16,
    event_rx: AgentEventReceiver,
    action_tx: AgentActionSender,
    shutdown: Arc<AtomicBool>,
    wake_fn: Arc<dyn Fn() + Send + Sync>,
) {
    let listener = match TcpListener::bind(format!("127.0.0.1:{}", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[AgentServer] Failed to bind port {}: {}", port, e);
            return;
        }
    };

    listener
        .set_nonblocking(true)
        .expect("Cannot set non-blocking");

    while !shutdown.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, addr)) => {
                eprintln!("[AgentServer] Client connected: {}", addr);
                stream.set_nonblocking(false).ok();
                stream
                    .set_read_timeout(Some(Duration::from_millis(50)))
                    .ok();
                handle_client(stream, &event_rx, &action_tx, &shutdown, &wake_fn);
                eprintln!("[AgentServer] Client disconnected: {}", addr);
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                eprintln!("[AgentServer] Accept error: {}", e);
                thread::sleep(Duration::from_millis(100));
            }
        }
    }

    eprintln!("[AgentServer] Shut down.");
}

fn handle_client(
    stream: std::net::TcpStream,
    event_rx: &AgentEventReceiver,
    action_tx: &AgentActionSender,
    shutdown: &Arc<AtomicBool>,
    wake_fn: &Arc<dyn Fn() + Send + Sync>,
) {
    let mut ws = match accept(stream) {
        Ok(ws) => ws,
        Err(e) => {
            eprintln!("[AgentServer] Handshake failed: {}", e);
            return;
        }
    };

    ws.get_ref()
        .set_read_timeout(Some(Duration::from_millis(20)))
        .ok();

    while !shutdown.load(Ordering::Relaxed) {
        // Events → client
        while let Ok(event) = event_rx.try_recv() {
            if let Ok(json) = serde_json::to_string(&event) {
                if ws.send(Message::Text(json.into())).is_err() {
                    return;
                }
            }
        }

        // Client → actions
        match ws.read() {
            Ok(Message::Text(text)) => {
                eprintln!("[AgentServer] Received: {}", &text[..text.len().min(200)]);
                match serde_json::from_str::<AgentAction>(&text) {
                    Ok(action) => {
                        eprintln!(
                            "[AgentServer] Parsed action: {:?}",
                            std::mem::discriminant(&action)
                        );
                        if action_tx.try_send(action).is_ok() {
                            (wake_fn)();
                        }
                    }
                    Err(e) => {
                        eprintln!("[AgentServer] Parse FAILED: {}", e);
                        let err = format!(r#"{{"error":"{}"}}"#, e);
                        let _ = ws.send(Message::Text(err.into()));
                    }
                }
            }
            Ok(Message::Close(_)) => return,
            Ok(Message::Ping(data)) => {
                let _ = ws.send(Message::Pong(data));
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                // Normal timeout, continue loop
            }
            Err(_) => return,
        }
    }
}
