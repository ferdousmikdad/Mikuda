//! The straight way to the phone when both are in the same network. What
//! goes over it is locked just as over the cloud, so a stranger in that
//! network can neither read nor say anything.

use std::{
    io::{ErrorKind, Read, Write},
    net::{IpAddr, SocketAddr, TcpListener, TcpStream},
    time::Duration,
};

use super::{LOST, Line};

/// The phone never sends more at once.
const WORD_MOST: usize = 2000;
const WRITE_TIME: Duration = Duration::from_secs(3);

/// Open only during a look.
pub struct Door {
    listener: TcpListener,
    pub address: SocketAddr,
}

impl Door {
    pub fn open(own: IpAddr) -> Option<Self> {
        let listener = TcpListener::bind((own, 0)).ok()?;
        listener.set_nonblocking(true).ok()?;
        let address = listener.local_addr().ok()?;
        Some(Self { listener, address })
    }

    /// Who came to the door, if anyone. It is a stranger until it shows that
    /// it has the key.
    pub fn knock(&self) -> Option<Near> {
        let (stream, _) = self.listener.accept().ok()?;
        stream.set_nodelay(true).ok()?;
        stream.set_write_timeout(Some(WRITE_TIME)).ok()?;
        Some(Near {
            stream,
            got: Vec::new(),
            most: WORD_MOST,
        })
    }
}

pub struct Near {
    stream: TcpStream,
    got: Vec<u8>,
    most: usize,
}

impl Near {
    /// To a door in the home network, and to no other place.
    pub fn to(address: SocketAddr, wait: Duration) -> Option<Self> {
        let IpAddr::V4(own) = address.ip() else {
            return None;
        };
        if !(own.is_private() || (cfg!(test) && own.is_loopback())) {
            return None;
        }
        let stream = TcpStream::connect_timeout(&address, wait).ok()?;
        stream.set_nodelay(true).ok()?;
        stream.set_write_timeout(Some(WRITE_TIME)).ok()?;
        Some(Self {
            stream,
            got: Vec::new(),
            most: WORD_MOST,
        })
    }

    /// Pieces of files are longer than words.
    pub fn up_to(mut self, most: usize) -> Self {
        self.most = most;
        self
    }
}

impl Line for Near {
    /// Four bytes that say how long it is, then the message.
    fn send(&mut self, message: Vec<u8>) -> Result<(), String> {
        let long = u32::try_from(message.len()).map_err(|_| LOST)?;
        let all = [long.to_be_bytes().as_slice(), &message].concat();
        let sent = self
            .stream
            .set_nonblocking(false)
            .and_then(|()| self.stream.write_all(&all));
        sent.map_err(|_| LOST.into())
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, String> {
        self.stream.set_nonblocking(true).map_err(|_| LOST)?;
        loop {
            if let Some((long, rest)) = self.got.split_first_chunk::<4>() {
                let long = u32::from_be_bytes(*long) as usize;
                if long > self.most {
                    return Err(LOST.into());
                }
                if rest.len() >= long {
                    let message = rest[..long].to_vec();
                    self.got.drain(..4 + long);
                    return Ok(Some(message));
                }
            }
            let mut some = [0; 32 * 1024];
            match self.stream.read(&mut some) {
                Ok(0) => return Err(LOST.into()),
                Ok(read) => self.got.extend_from_slice(&some[..read]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => return Ok(None),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => return Err(LOST.into()),
            }
        }
    }
}
