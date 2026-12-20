//! The line itself: a WebSocket on this computer only, as a Photoshop plugin
//! can call out but not be called.

use std::{
    io::ErrorKind,
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        mpsc::{TryRecvError, channel},
    },
    thread,
    time::Duration,
};

use serde_json::{Value, json};
use tungstenite::{
    Error, Message, WebSocket,
    handshake::server::{ErrorResponse, Request, Response},
    http::StatusCode,
    protocol::WebSocketConfig,
};

use super::Photoshop;

/// How long a caller may take to say who it is.
const HELLO: Duration = Duration::from_secs(2);
/// How long to listen before looking whether there is something to send.
const TURN: Duration = Duration::from_millis(15);
/// The longest message: a step with a picture.
const LONGEST: usize = 32 * 1024 * 1024;

pub fn listen(photoshop: Arc<Photoshop>, port: u16) -> Result<u16, String> {
    let why = "I cannot listen for Photoshop: another program uses my place. Close other copies of \
               Mikuda and try again.";
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|_| why)?;
    let port = listener.local_addr().map_err(|_| why)?.port();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let photoshop = photoshop.clone();
            thread::spawn(move || serve(&photoshop, stream));
        }
    });
    Ok(port)
}

/// A web page always says where it is from. The plugin is not one.
#[allow(clippy::result_large_err)]
fn no_web_page(asked: &Request, answer: Response) -> Result<Response, ErrorResponse> {
    let from_page = asked.headers().get("origin").is_some_and(|origin| {
        origin.to_str().map_or(true, |origin| {
            origin.to_ascii_lowercase().starts_with("http")
        })
    });
    if !from_page {
        return Ok(answer);
    }
    let mut no = ErrorResponse::new(None);
    *no.status_mut() = StatusCode::FORBIDDEN;
    Err(no)
}

fn say(socket: &mut WebSocket<TcpStream>, what: &Value) -> bool {
    socket.send(Message::text(what.to_string())).is_ok()
}

fn serve(photoshop: &Arc<Photoshop>, stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(HELLO));
    let config = WebSocketConfig::default()
        .max_message_size(Some(LONGEST))
        .max_frame_size(Some(LONGEST));
    let Ok(mut socket) = tungstenite::accept_hdr_with_config(stream, no_web_page, Some(config))
    else {
        return;
    };
    let Ok(Message::Text(hello)) = socket.read() else {
        return;
    };
    let hello = serde_json::from_str::<Value>(&hello).unwrap_or_default();
    let secret = match photoshop.greet(&hello) {
        Ok(secret) => secret,
        Err(why) => {
            say(&mut socket, &json!({"no": why}));
            let _ = socket.close(None);
            let _ = socket.flush();
            return;
        }
    };
    let (send, messages) = channel::<Value>();
    let Some(line) = photoshop.join(move |message| {
        let _ = send.send(message);
    }) else {
        say(&mut socket, &json!({"no": "taken"}));
        return;
    };
    let mut welcome = json!({"welcome": true});
    if let Some(secret) = secret {
        welcome["secret"] = secret.into();
    }
    let _ = socket.get_ref().set_read_timeout(Some(TURN));
    let mut going = say(&mut socket, &welcome);
    while going {
        loop {
            match messages.try_recv() {
                Ok(message) => going &= say(&mut socket, &message),
                Err(TryRecvError::Empty) => break,
                // Forgotten: what was sent before is out already.
                Err(TryRecvError::Disconnected) => {
                    going = false;
                    break;
                }
            }
        }
        if !going {
            break;
        }
        match socket.read() {
            Ok(Message::Text(text)) => {
                if let Ok(said) = serde_json::from_str(&text) {
                    photoshop.heard(said);
                }
            }
            Ok(Message::Close(_)) => going = false,
            Ok(_) => {}
            Err(Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => going = false,
        }
    }
    photoshop.leave(line);
    let _ = socket.close(None);
    let _ = socket.flush();
}
