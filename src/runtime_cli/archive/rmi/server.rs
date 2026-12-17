//! Loopback JRMP registry listener. Only wire values cross the Wasm store
//! boundary. Never hold the registry lock across network I/O.
use super::{LIMIT, encode_name, write_stub};
use std::{
    collections::{BTreeMap, HashMap},
    io,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet},
    time::timeout,
};
use wasmtime_wasi::runtime::in_tokio;

type Names = Arc<Mutex<Bindings>>;
#[derive(Default)]
struct Bindings {
    entries: BTreeMap<Vec<u16>, Option<Vec<u8>>>,
    // Only the latest mutation for a name needs to cross into Wasm.
    pending: BTreeMap<Vec<u16>, Option<Endpoint>>,
    writable: bool,
}
pub(super) type Endpoint = (Vec<u16>, i32, bool);
impl Bindings {
    fn change(&mut self, op: i32, name: Vec<u16>, wire: Option<Vec<u8>>) -> i32 {
        match op {
            0 if self.entries.contains_key(&name) => return super::DUPLICATE,
            0 | 3 => {
                self.entries.insert(name, wire);
            }
            4 if self.entries.remove(&name).is_some() => {}
            _ => return super::MISSING,
        }
        0
    }
}
struct Registry {
    names: Names,
    task: JoinHandle<()>,
}
impl Drop for Registry {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Default)]
pub(crate) struct Registries(HashMap<i32, Registry>);

impl Registries {
    pub(super) fn create(&mut self, port: i32, writable: bool) -> Option<i32> {
        let port = u16::try_from(port).ok()?;
        in_tokio(async {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await.ok()?;
            let port = i32::from(listener.local_addr().ok()?.port());
            let names = Arc::new(Mutex::new(Bindings {
                writable,
                ..Bindings::default()
            }));
            let task = tokio::spawn(serve(listener, names.clone()));
            self.0.insert(port, Registry { names, task });
            Some(port)
        })
    }

    pub(super) fn stop(&mut self, port: i32) {
        if let Some(mut registry) = self.0.remove(&port) {
            registry.task.abort();
            // Wait for the listening socket to drop before a re-export.
            let _ = in_tokio(&mut registry.task);
        }
    }

    pub(super) fn take_change(&self, port: i32) -> Option<(Vec<u16>, Option<Endpoint>)> {
        self.0
            .get(&port)?
            .names
            .lock()
            .expect("registry")
            .pending
            .pop_first()
    }

    pub(super) fn update(
        &self,
        port: i32,
        name: Vec<u16>,
        host: Option<Vec<u16>>,
        target: i32,
        tls: bool,
        op: i32,
    ) -> i32 {
        let Some(registry) = self.0.get(&port) else {
            return 0;
        };
        let host = host
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| "127.0.0.1".encode_utf16().collect());
        let mut stub = Vec::new();
        let wire = write_stub(&mut stub, host, target, tls, true)
            .ok()
            .map(|_| stub);
        let mut names = registry.names.lock().expect("registry");
        let status = names.change(op, name.clone(), wire);
        if status == 0 {
            names.pending.remove(&name);
        }
        status
    }
}

async fn serve(listener: TcpListener, names: Names) {
    let mut clients = JoinSet::new();
    loop {
        tokio::select! {
            Some(_) = clients.join_next(), if !clients.is_empty() => (),
            incoming = listener.accept(), if clients.len() < 64 => {
                let Ok((socket, _)) = incoming else { break };
                let names = names.clone();
                clients.spawn(async move {
                    let _ = timeout(Duration::from_secs(60), connection(socket, names)).await;
                });
            }
        }
    }
}

async fn connection(mut socket: TcpStream, names: Names) -> io::Result<()> {
    let mut header = [0; 7];
    socket.read_exact(&mut header).await?;
    if &header[..6] != b"JRMI\x00\x02" {
        return Ok(());
    }
    let stream = match header[6] {
        0x4c => false,
        0x4b => {
            let mut ack = b"\x4e\x00\x09127.0.0.1".to_vec();
            ack.extend(i32::from(socket.peer_addr()?.port()).to_be_bytes());
            socket.write_all(&ack).await?;
            let length = socket.read_u16().await?;
            socket.read_exact(&mut vec![0; length as usize + 4]).await?;
            true
        }
        _ => return Ok(()),
    };
    loop {
        match socket.read_u8().await? {
            0x52 => socket.write_all(&[0x53]).await?,
            0x54 => {
                socket.read_exact(&mut [0; 14]).await?;
            }
            0x50 => {
                let Some(response) = dispatch(&mut socket, &names).await? else {
                    return Ok(());
                };
                socket.write_all(&response).await?;
            }
            _ => return Ok(()),
        }
        if !stream {
            return Ok(());
        }
    }
}

async fn dispatch(socket: &mut TcpStream, names: &Names) -> io::Result<Option<Vec<u8>>> {
    let mut header = [0; 28];
    socket.read_exact(&mut header).await?;
    if &header[..6] != b"\xac\xed\x00\x05\x77\x22" || header[6..] != [0; 22] {
        return Ok(None);
    }
    let op = socket.read_i32().await?;
    if socket.read_i64().await? != 4905912898345647071 {
        return Ok(None);
    }
    let mut response = b"\x51\xac\xed\x00\x05\x77\x0f\x01".to_vec();
    // Registry references are well-known and require no temporary GC pin.
    response.extend([0; 14]);
    match op {
        1 => {
            let names = &names.lock().expect("registry").entries;
            response.extend(b"\x75\x72\x00\x13[Ljava.lang.String;");
            response.extend((-5921575005990323385_i64).to_be_bytes());
            response.extend(b"\x02\x00\x00\x70\x78\x70");
            response.extend((names.len() as u32).to_be_bytes());
            for name in names.keys() {
                response.extend(encode_name(name.clone()));
                if response.len() as u64 > LIMIT {
                    return Ok(None);
                }
            }
        }
        0 | 2 | 3 | 4 => {
            let length = match socket.read_u8().await? {
                0x74 => u64::from(socket.read_u16().await?),
                0x7c => socket.read_u64().await?,
                _ => return Ok(None),
            };
            if length > LIMIT {
                return Ok(None);
            }
            let mut data = vec![0; length as usize];
            socket.read_exact(&mut data).await?;
            let Ok(name) = javawc::java::modified_utf8(&data) else {
                return Ok(None);
            };
            if op == 2 {
                match names.lock().expect("registry").entries.get(&name) {
                    Some(Some(stub)) => response.extend(stub),
                    Some(None) => return Ok(None),
                    None => exception(&mut response, name, super::MISSING),
                }
            } else {
                if !names.lock().expect("registry").writable {
                    return Ok(None);
                }
                let (wire, endpoint) = if op == 4 {
                    (None, None)
                } else {
                    let Some((stub, endpoint)) = registry_argument(socket).await? else {
                        return Ok(None);
                    };
                    (Some(stub), Some(endpoint))
                };
                let mut bindings = names.lock().expect("registry");
                let status = bindings.change(op, name.clone(), wire);
                if status == 0 {
                    bindings.pending.insert(name, endpoint);
                } else {
                    exception(&mut response, name, status);
                }
            }
        }
        _ => return Ok(None),
    }
    Ok(Some(response))
}

// Accept only the fixed RegistryImpl_Stub hierarchy and the standard
// optional TLS factory. Never resolve class descriptors from the network.
async fn registry_argument(socket: &mut TcpStream) -> io::Result<Option<(Vec<u8>, Endpoint)>> {
    let mut desc = vec![0; super::REGISTRY_DESC.len() + super::STUB_BASE.len()];
    socket.read_exact(&mut desc).await?;
    if !desc.starts_with(super::REGISTRY_DESC) || !desc.ends_with(super::STUB_BASE) {
        return Ok(None);
    }
    let mut payload = Vec::new();
    loop {
        let tag = socket.read_u8().await?;
        payload.push(tag);
        let len = match tag {
            0x77 => {
                let n = socket.read_u8().await?;
                payload.push(n);
                n as usize
            }
            0x7a => {
                let n = socket.read_u32().await?;
                payload.extend(n.to_be_bytes());
                n as usize
            }
            0x73 => super::TLS_FACTORY.len() - 1,
            0x78 => break,
            _ => return Ok(None),
        };
        let start = payload.len();
        if len == 0 || len > 70000 || start + len > 70000 {
            return Ok(None);
        }
        payload.resize(start + len, 0);
        socket.read_exact(&mut payload[start..]).await?;
    }
    let Some((host, port, id, tls)) = super::reference_with_flag(&payload, 0) else {
        return Ok(None);
    };
    if id != [0; 22] {
        return Ok(None);
    }
    let mut stub = Vec::new();
    if write_stub(&mut stub, host.clone(), port, tls, true).is_err() {
        return Ok(None);
    }
    Ok(Some((stub, (host, port, tls))))
}

fn exception(response: &mut Vec<u8>, name: Vec<u16>, status: i32) {
    response[7] = 2;
    if status == super::DUPLICATE {
        response.extend(b"\x73\x72\x00\x1ejava.rmi.AlreadyBoundException");
        response.extend(9218657361741657110i64.to_be_bytes());
    } else {
        // Serialized exception with Throwable.detailMessage. Other fields
        // default to null under ObjectInputStream field evolution rules.
        response.extend(b"\x73\x72\x00\x1ajava.rmi.NotBoundException");
        response.extend((-1857741824849069317i64).to_be_bytes());
    }
    response.extend(b"\x02\x00\x00pxr\x00\x13java.lang.Exception");
    response.extend((-3387516993124229948i64).to_be_bytes());
    response.extend(b"\x02\x00\x00pxr\x00\x13java.lang.Throwable");
    response.extend((-3042686055658047285i64).to_be_bytes());
    response.extend(b"\x02\x00\x01L\x00\x0ddetailMessaget\x00\x12Ljava/lang/String;pxp");
    response.extend(encode_name(name));
}
