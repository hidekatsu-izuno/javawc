//! RFC 6455 framing for a direct WebSocket client.

use std::{io, str};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub(super) const CONTINUATION: u8 = 0;
pub(super) const TEXT: u8 = 1;
pub(super) const BINARY: u8 = 2;
pub(super) const CLOSE: u8 = 8;
pub(super) const PING: u8 = 9;
pub(super) const PONG: u8 = 10;
pub(super) const NO_STATUS: u16 = 1005;
pub(super) const ABNORMAL: u16 = 1006;
const RECEIVE_CHUNK: u64 = 16 * 1024;

#[derive(Default)]
pub(super) struct Decoder {
    current: Option<Header>,
    message: Option<u8>,
    incomplete_text: Vec<u8>,
    invalid_text: bool,
}

struct Header {
    opcode: u8,
    continuation: bool,
    remaining: u64,
    last: bool,
}

pub(super) enum Incoming {
    Text(String, bool),
    Binary(Vec<u8>, bool),
    Ping(Vec<u8>),
    Pong(Vec<u8>),
    Close(u16, String),
}

impl Decoder {
    pub(super) fn failure_status(&self) -> u16 {
        if self.invalid_text { 1007 } else { 1002 }
    }

    pub(super) async fn next(
        &mut self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> io::Result<Option<Incoming>> {
        loop {
            if self.current.is_none() {
                let Some(mut header) = read_header(reader).await? else {
                    return Ok(None);
                };
                match header.opcode {
                    CONTINUATION => {
                        header.opcode = self.message.ok_or_else(|| {
                            invalid(&format!(
                                "Unexpected frame CONTINUATION (fin={})",
                                header.last
                            ))
                        })?;
                        if header.last {
                            self.message = None;
                        }
                    }
                    TEXT | BINARY => {
                        if self.message.is_some() {
                            return Err(invalid("New data frame inside a fragmented message"));
                        }
                        if !header.last {
                            self.message = Some(header.opcode);
                        }
                    }
                    _ => {}
                }
                self.current = Some(header);
            }
            let header = self.current.as_mut().expect("frame header");
            let length = header.remaining.min(RECEIVE_CHUNK) as usize;
            let mut payload = vec![0; length];
            reader.read_exact(&mut payload).await?;
            header.remaining -= length as u64;
            let opcode = header.opcode;
            let continuation = header.continuation;
            let last = header.last && header.remaining == 0;
            if header.remaining == 0 {
                self.current = None;
            }
            match opcode {
                TEXT => {
                    let text = self.text(payload, last, continuation).inspect_err(|_| {
                        self.invalid_text = true;
                    })?;
                    if let Some(text) = text {
                        return Ok(Some(Incoming::Text(text, last)));
                    }
                }
                BINARY => return Ok(Some(Incoming::Binary(payload, last))),
                PING => return Ok(Some(Incoming::Ping(payload))),
                PONG => return Ok(Some(Incoming::Pong(payload))),
                CLOSE => return close(&payload).map(Some),
                _ => unreachable!("validated frame opcode"),
            }
        }
    }

    fn text(
        &mut self,
        data: Vec<u8>,
        last: bool,
        continuation: bool,
    ) -> io::Result<Option<String>> {
        let malformed = || {
            invalid(if continuation {
                "Invalid UTF-8 in frame CONTINUATION"
            } else {
                "Invalid UTF-8 in frame TEXT"
            })
        };
        let bytes = if self.incomplete_text.is_empty() {
            data
        } else {
            let mut bytes = std::mem::take(&mut self.incomplete_text);
            bytes.extend(data);
            bytes
        };
        match String::from_utf8(bytes) {
            Ok(text) => Ok(Some(text)),
            Err(error) => {
                let failure = error.utf8_error();
                if last || failure.error_len().is_some() {
                    return Err(malformed());
                }
                let mut valid = error.into_bytes();
                self.incomplete_text = valid.split_off(failure.valid_up_to());
                if valid.is_empty() {
                    Ok(None)
                } else {
                    String::from_utf8(valid).map(Some).map_err(|_| malformed())
                }
            }
        }
    }
}

async fn read_header(reader: &mut (impl AsyncRead + Unpin)) -> io::Result<Option<Header>> {
    let first = match reader.read_u8().await {
        Ok(byte) => byte,
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    };
    let second = reader.read_u8().await?;
    let opcode = first & 0x0f;
    let last = first & 0x80 != 0;
    if first & 0x70 != 0 {
        return Err(invalid("Unexpected WebSocket extension bits"));
    }
    if second & 0x80 != 0 {
        return Err(invalid("A WebSocket server must not mask frames"));
    }
    if !matches!(opcode, CONTINUATION | TEXT | BINARY | CLOSE | PING | PONG) {
        return Err(invalid("Unknown WebSocket opcode"));
    }
    let length = second & 0x7f;
    if opcode >= CLOSE && (!last || length > 125) {
        return Err(invalid("Fragmented or oversized WebSocket control frame"));
    }
    let remaining = match length {
        126 => {
            let value = u64::from(reader.read_u16().await?);
            if value < 126 {
                return Err(invalid("Non-minimal WebSocket frame length"));
            }
            value
        }
        127 => {
            let value = reader.read_u64().await?;
            if !(65_536..=i64::MAX as u64).contains(&value) {
                return Err(invalid("Invalid 64-bit WebSocket frame length"));
            }
            value
        }
        length => u64::from(length),
    };
    Ok(Some(Header {
        opcode,
        continuation: opcode == CONTINUATION,
        remaining,
        last,
    }))
}

fn close(payload: &[u8]) -> io::Result<Incoming> {
    match payload {
        [] => Ok(Incoming::Close(NO_STATUS, String::new())),
        [high, low, text @ ..] => {
            let code = u16::from_be_bytes([*high, *low]);
            if !legal(code) || code == 1010 {
                return Err(invalid("Invalid WebSocket close status"));
            }
            let text = str::from_utf8(text)
                .map_err(|_| invalid("Invalid UTF-8 in a WebSocket close reason"))?;
            Ok(Incoming::Close(code, text.to_owned()))
        }
        _ => Err(invalid("Incomplete WebSocket close status")),
    }
}

fn legal(code: u16) -> bool {
    code >= 1000 && !matches!(code, 1004..=1006 | 1015..=2999)
}

pub(super) fn legal_client_close(code: u16) -> bool {
    legal(code) && code <= 4999 && !matches!(code, 1002 | 1003 | 1007 | 1009 | 1010 | 1012..=1014)
}

pub(super) fn close_payload(code: u16, reason: &[u8]) -> Vec<u8> {
    if code == NO_STATUS {
        return Vec::new();
    }
    let mut bytes = Vec::with_capacity(2 + reason.len());
    bytes.extend_from_slice(&code.to_be_bytes());
    bytes.extend_from_slice(reason);
    bytes
}

pub(super) async fn write(
    writer: &mut (impl AsyncWrite + Unpin),
    opcode: u8,
    last: bool,
    payload: &mut [u8],
) -> io::Result<()> {
    let mut mask = [0; 4];
    openssl::rand::rand_bytes(&mut mask).map_err(io::Error::other)?;
    let mut header = [0; 14];
    header[0] = (u8::from(last) << 7) | opcode;
    let mask_at = match payload.len() {
        len @ 0..=125 => {
            header[1] = 0x80 | len as u8;
            2
        }
        len @ 126..=65_535 => {
            header[1] = 0x80 | 126;
            header[2..4].copy_from_slice(&(len as u16).to_be_bytes());
            4
        }
        len => {
            header[1] = 0x80 | 127;
            header[2..10].copy_from_slice(&(len as u64).to_be_bytes());
            10
        }
    };
    header[mask_at..mask_at + 4].copy_from_slice(&mask);
    for (index, byte) in payload.iter_mut().enumerate() {
        *byte ^= mask[index % mask.len()];
    }
    writer.write_all(&header[..mask_at + 4]).await?;
    writer.write_all(payload).await?;
    writer.flush().await
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
