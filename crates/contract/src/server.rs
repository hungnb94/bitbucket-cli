use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const LONGER_THAN_ANY_CLIENT_TIMEOUT: Duration = Duration::from_secs(40);

#[derive(Clone, Debug)]
pub enum Reply {
    Json(u16, Value),
    Text(String),
    Bytes(Vec<u8>),
    Redirect(String),
    Hang,
}

#[derive(Clone, Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub authorization: Option<String>,
    pub content_length: Option<String>,
    pub body: Option<Value>,
}

impl Request {
    pub fn line(&self) -> String {
        format!("{} {}", self.method, self.path)
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Default)]
struct State {
    replies: HashMap<String, VecDeque<Reply>>,
    requests: Vec<Request>,
}

pub struct FakeBitbucket {
    address: SocketAddr,
    state: Arc<Mutex<State>>,
}

impl FakeBitbucket {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let state = Arc::new(Mutex::new(State::default()));
        let shared = state.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let state = shared.clone();
                std::thread::spawn(move || serve(stream, &state));
            }
        });
        Self { address, state }
    }

    pub fn url(&self) -> String {
        format!("http://{}/2.0", self.address)
    }

    /// Queues a reply for `"<METHOD> <path>"`. The last queued reply repeats.
    pub fn on(&self, line: &str, reply: Reply) -> &Self {
        let mut state = self.state.lock().unwrap();
        state
            .replies
            .entry(line.to_owned())
            .or_default()
            .push_back(reply);
        self
    }

    pub fn requests(&self) -> Vec<Request> {
        self.state.lock().unwrap().requests.clone()
    }

    pub fn request_lines(&self) -> Vec<String> {
        self.requests().iter().map(Request::line).collect()
    }
}

fn serve(stream: TcpStream, state: &Mutex<State>) {
    let Some(request) = read_request(&stream) else {
        return;
    };
    let reply = {
        let mut state = state.lock().unwrap();
        let reply = match state.replies.get_mut(&request.line()) {
            Some(queue) if queue.len() > 1 => queue.pop_front().unwrap(),
            Some(queue) => queue[0].clone(),
            None => Reply::Json(
                500,
                json!({"error": {"message": format!("unexpected {}", request.line())}}),
            ),
        };
        state.requests.push(request);
        reply
    };
    write_reply(stream, reply);
}

fn read_request(stream: &TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream);
    let mut start = String::new();
    reader.read_line(&mut start).ok()?;
    let mut parts = start.split_whitespace();
    let method = parts.next()?.to_owned();
    let target = parts.next()?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));

    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim_end().split_once(':') else {
            break;
        };
        headers.insert(name.to_lowercase(), value.trim().to_owned());
    }
    let length = headers
        .get("content-length")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;

    Some(Request {
        method,
        path: path.trim_start_matches("/2.0").to_owned(),
        query: query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .map(|(key, value)| (decode(key), decode(value)))
            .collect(),
        authorization: headers.remove("authorization"),
        content_length: headers.remove("content-length"),
        body: serde_json::from_slice(&body).ok(),
    })
}

fn decode(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        rest = tail;
        match byte {
            b'+' => bytes.push(b' '),
            b'%' => {
                let hex = std::str::from_utf8(&rest[..2]).unwrap();
                bytes.push(u8::from_str_radix(hex, 16).unwrap());
                rest = &rest[2..];
            }
            other => bytes.push(other),
        }
    }
    String::from_utf8(bytes).unwrap()
}

fn write_reply(mut stream: TcpStream, reply: Reply) {
    let (status, header, body) = match reply {
        Reply::Json(status, value) => (
            status,
            "content-type: application/json".to_owned(),
            value.to_string().into_bytes(),
        ),
        Reply::Text(text) => (
            200,
            "content-type: text/plain".to_owned(),
            text.into_bytes(),
        ),
        Reply::Bytes(bytes) => (200, "content-type: text/plain".to_owned(), bytes),
        Reply::Redirect(location) => (302, format!("location: {location}"), Vec::new()),
        Reply::Hang => {
            std::thread::sleep(LONGER_THAN_ANY_CLIENT_TIMEOUT);
            return;
        }
    };
    let head = format!(
        "HTTP/1.1 {status} Status\r\n{header}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&body);
}
