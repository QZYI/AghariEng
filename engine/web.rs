//! Play-session networking. Only the V8 thread touches script values.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    net::{TcpStream, ToSocketAddrs},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    time::Duration,
};
use tungstenite::{
    Message,
    protocol::{CloseFrame, WebSocketConfig},
    stream::MaybeTlsStream,
};
use ureq::http::{Request, Uri};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

const LIMIT: usize = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Default)]
pub struct Network {
    jobs: HashMap<u64, Job>,
}
struct Job {
    input: SyncSender<Message>,
    output: Receiver<Value>,
}
fn http(url: &str, options: &Value) -> Result<Value> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(TIMEOUT))
        .http_status_as_error(false)
        .build()
        .into();
    let mut request = Request::builder()
        .uri(url)
        .method(options["method"].as_str().unwrap_or("GET"));
    if let Some(headers) = options["headers"].as_object() {
        for (key, value) in headers {
            ensure!(
                !["host", "content-length", "transfer-encoding", "connection"]
                    .iter()
                    .any(|h| key.eq_ignore_ascii_case(h)),
                "Reserved HTTP header"
            );
            request = request.header(key, value.as_str().context("Expected string header")?);
        }
    }
    let body = options["body"].as_str().unwrap_or("");
    ensure!(body.len() <= LIMIT, "Body exceeds 1 MiB");
    let mut response = agent.run(request.body(body)?)?;
    let status = response.status();
    let headers: HashMap<_, _> = response
        .headers()
        .iter()
        .filter_map(|(k, v)| Some((k.as_str().to_owned(), v.to_str().ok()?.to_owned())))
        .collect();
    let bytes = response
        .body_mut()
        .with_config()
        .limit(LIMIT as u64)
        .read_to_vec()?;
    let data = match options["responseType"].as_str() {
        Some("Bytes") => json!(bytes),
        Some("Json") => serde_json::from_slice(&bytes)?,
        _ => json!(String::from_utf8(bytes)?),
    };
    Ok(
        json!(["response",{"status":status.as_u16(),"ok":status.is_success(),"headers":headers,"data":data}]),
    )
}

fn socket(url: &str, rx: Receiver<Message>, tx: &SyncSender<Value>) -> Result<Value> {
    let uri: Uri = url.parse()?;
    let host = uri
        .host()
        .context("Missing WebSocket hostname")?
        .trim_matches(['[', ']']);
    let port = uri
        .port_u16()
        .unwrap_or(if uri.scheme_str() == Some("wss") {
            443
        } else {
            80
        });
    let tcp = (host, port)
        .to_socket_addrs()?
        .find_map(|addr| TcpStream::connect_timeout(&addr, TIMEOUT).ok())
        .context("WebSocket connection failed")?;
    tcp.set_read_timeout(Some(TIMEOUT))?;
    tcp.set_write_timeout(Some(TIMEOUT))?;
    let config = WebSocketConfig::default()
        .max_message_size(Some(LIMIT))
        .max_frame_size(Some(LIMIT));
    let (mut ws, _) = tungstenite::client_tls_with_config(url, tcp, Some(config), None)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let tcp = match ws.get_ref() {
        MaybeTlsStream::Plain(s) => s,
        MaybeTlsStream::NativeTls(s) => s.get_ref(),
        _ => bail!("Unsupported socket transport"),
    };
    tcp.set_read_timeout(Some(Duration::from_millis(12)))?;
    tx.send(json!(["open"]))?;
    let mut closing = None;
    loop {
        match rx.try_recv() {
            Ok(msg) => {
                if msg.is_close() {
                    closing = Some(std::time::Instant::now());
                }
                ws.send(msg)?;
            }
            Err(TryRecvError::Disconnected) => {
                ws.close(None)?;
                break;
            }
            Err(TryRecvError::Empty) => {}
        }
        ensure!(
            closing.is_none_or(|t| t.elapsed() < TIMEOUT),
            "WebSocket close timed out"
        );
        match ws.read() {
            Ok(Message::Text(s)) => tx.send(json!(["message", s.as_str()]))?,
            Ok(Message::Binary(data)) => tx.send(json!(["message", data.as_ref()]))?,
            Ok(Message::Close(frame)) => {
                let _ = ws.flush();
                if let Some(f) = frame {
                    return Ok(json!(["close", u16::from(f.code), f.reason.as_str()]));
                }
                break;
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(json!(["close", 1005, ""]))
}

impl Network {
    fn command(&mut self, data: &str) -> Result<()> {
        let v: Value = serde_json::from_str(data)?;
        let id = v[1].as_u64().context("Missing network id")?;
        match v[0].as_str().context("Expected network operation")? {
            "cancel" => {
                self.jobs.remove(&id);
            }
            "send" | "close" => {
                let msg = if v[0] == "close" {
                    let code = v[2].as_u64().context("Close code")?;
                    let reason = v[3].as_str().context("Close reason")?;
                    ensure!(
                        (code == 1000 || (3000..=4999).contains(&code)) && reason.len() <= 123,
                        "Invalid close frame"
                    );
                    Message::Close(Some(CloseFrame {
                        code: (code as u16).into(),
                        reason: reason.into(),
                    }))
                } else if let Some(text) = v[2].as_str() {
                    Message::text(text)
                } else {
                    Message::binary(serde_json::from_value::<Vec<u8>>(v[2].clone())?)
                };
                ensure!(msg.len() <= LIMIT, "Message exceeds 1 MiB");
                self.jobs
                    .get(&id)
                    .context("Socket closed")?
                    .input
                    .try_send(msg)
                    .map_err(|_| anyhow::anyhow!("Socket closed or send queue full"))?;
            }
            op @ ("socket" | "request" | "open") => {
                let url = v[2].as_str().context("Missing URL")?.to_owned();
                let uri: Uri = url.parse()?;
                let ws = op == "socket";
                ensure!(
                    uri.host().is_some()
                        && match uri.scheme_str() {
                            Some("ws" | "wss") => ws,
                            Some("http" | "https") => !ws,
                            _ => false,
                        },
                    "Unexpected URL scheme or missing host"
                );
                if op == "open" {
                    return sdl3::url::open_url(&url).map_err(|e| anyhow::anyhow!("{e}"));
                }
                ensure!(
                    self.jobs.len() < 16 && !self.jobs.contains_key(&id),
                    "Network job limit reached"
                );
                let (input, rx) = mpsc::sync_channel(8);
                let (tx, output) = mpsc::sync_channel(4);
                std::thread::Builder::new()
                    .name("Aghari Web".into())
                    .spawn(move || {
                        let result = if ws {
                            socket(&url, rx, &tx)
                        } else {
                            http(&url, &v[3])
                        };
                        let _ =
                            tx.send(result.unwrap_or_else(|e| json!(["error", format!("{e:#}")])));
                    })?;
                self.jobs.insert(id, Job { input, output });
            }
            _ => bail!("Unknown network operation"),
        }
        Ok(())
    }
    pub fn poll(&mut self) -> Option<String> {
        let mut events = vec![];
        self.jobs.retain(|id, job| {
            let e = match job.output.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => json!(["error", "Network worker disconnected"]),
            };
            let done = matches!(e[0].as_str(), Some("close" | "error" | "response"));
            events.push(json!([id, e]));
            !done
        });
        (!events.is_empty()).then(|| Value::Array(events).to_string())
    }
}
pub fn command(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
    let data = args.get(0).to_rust_string_lossy(scope);
    let result = scope
        .get_slot_mut::<Network>()
        .context("Networking is only available in Play callbacks")
        .and_then(|n| n.command(&data));
    if let Err(e) = result
        && let Some(message) = v8::String::new(scope, &format!("{e:#}"))
    {
        let error = v8::Exception::error(scope, message);
        scope.throw_exception(error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::GameRuntime;
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    #[test]
    fn v8_socket_and_request_round_trip() -> Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/tests/ripple.ts");
        let (mut game, _) = GameRuntime::load(&path, &[])?;
        game.execute_console(&format!(r#"(()=>{{
          const socket=new Web.Socket('ws://{addr}/echo');
          const off = socket.OnOpen(()=>socket.Close());
          off();
          socket.OnOpen(()=>socket.Send('hello'));
          socket.OnMessage(data=>{{
            if(data==='hello')socket.Send(new Uint8Array([0,255]));
            else if(data instanceof Uint8Array && data[1]===255)socket.Close(3001,'done');
          }});
          socket.OnError(e=>Out.Error(e.message));
          socket.OnClose((code,reason)=>{{
            if(code===3001 && reason==='done')
              Web.Request('http://{addr}/state',{{responseType:'Json'}}).then(r=>Out.Log(r.data.result));
          }});
        }})()"#))?;
        let worker = std::thread::spawn(move || -> Result<()> {
            let (s, _) = listener.accept()?;
            s.set_read_timeout(Some(Duration::from_secs(3)))?;
            let mut socket = tungstenite::accept(s).map_err(|e| anyhow::anyhow!("{e}"))?;
            for _ in 0..2 {
                let m = socket.read()?;
                socket.send(m)?;
            }
            ensure!(socket.read()?.is_close());
            let _ = socket.flush();
            let (mut http, _) = listener.accept()?;
            let mut buf = [0; 512];
            let count = http.read(&mut buf)?;
            ensure!(buf[..count].starts_with(b"GET /state"));
            let body = r#"{"result":"round-trip-ok"}"#;
            write!(
                http,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )?;
            Ok(())
        });
        for _ in 0..400 {
            game.update_scripts(0.01)?;
            if game
                .debug_state()?
                .console_lines
                .iter()
                .any(|e| e.message == "round-trip-ok")
            {
                worker.join().unwrap()?;
                return game.shutdown();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        bail!(
            "Network test timed out: {:?}",
            game.debug_state()?.console_lines
        )
    }
    #[test]
    fn rejects_wrong_schemes() {
        let mut network = Network::default();
        for cmd in [
            r#"["socket",1,"http://example.org"]"#,
            r#"["open",2,"file:///abc"]"#,
            r#"["request",3,"ftp://example.org"]"#,
        ] {
            assert!(network.command(cmd).is_err());
        }
        assert!(network.jobs.is_empty());
    }
}
