use std::{
    io::{self, Cursor, Read},
    net::Shutdown,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll, ready},
};

use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
    sync::{OwnedRwLockReadGuard, OwnedRwLockWriteGuard, RwLock},
};

pub(super) struct Transport {
    stream: TcpStream,
    plain: Arc<RwLock<()>>,
    read_eof: AtomicBool,
}

impl Transport {
    pub(super) fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            plain: Arc::new(RwLock::new(())),
            read_eof: AtomicBool::new(false),
        }
    }

    pub(super) fn open_plain(&self) -> Option<OwnedRwLockReadGuard<()>> {
        Arc::clone(&self.plain).try_read_owned().ok()
    }

    pub(super) fn open_layer(&self) -> Option<OwnedRwLockWriteGuard<()>> {
        Arc::clone(&self.plain).try_write_owned().ok()
    }

    pub(super) fn shutdown(&self) {
        let _ = self.shutdown_direction(Shutdown::Both);
    }

    pub(super) fn shutdown_direction(&self, direction: Shutdown) -> io::Result<()> {
        match socket2::SockRef::from(&self.stream).shutdown(direction) {
            Err(error) if error.kind() == io::ErrorKind::NotConnected => Ok(()),
            result => result,
        }
    }

    pub(super) fn read_eof(&self) -> bool {
        self.read_eof.load(Ordering::Relaxed)
    }

    pub(super) fn socket_ref(&self) -> socket2::SockRef<'_> {
        socket2::SockRef::from(&self.stream)
    }
}

pub(super) struct Wire {
    tcp: Arc<Transport>,
    consumed: Cursor<Vec<u8>>,
}

impl Wire {
    pub(super) fn new(tcp: Arc<Transport>, consumed: Vec<u8>) -> Self {
        Self {
            tcp,
            consumed: Cursor::new(consumed),
        }
    }
}

impl AsyncRead for Wire {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        target: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if target.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        if (self.consumed.position() as usize) < self.consumed.get_ref().len() {
            let count = self.consumed.read(target.initialize_unfilled())?;
            target.advance(count);
            if self.consumed.position() as usize == self.consumed.get_ref().len() {
                self.consumed = Cursor::default();
            }
            return Poll::Ready(Ok(()));
        }
        loop {
            ready!(self.tcp.stream.poll_read_ready(context))?;
            match self.tcp.stream.try_read_buf(target) {
                Ok(count) => {
                    if count == 0 {
                        self.tcp.read_eof.store(true, Ordering::Relaxed);
                    }
                    return Poll::Ready(Ok(()));
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(error) => return Poll::Ready(Err(error)),
            }
        }
    }
}

impl AsyncWrite for Wire {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        input: &[u8],
    ) -> Poll<io::Result<usize>> {
        loop {
            ready!(self.tcp.stream.poll_write_ready(context))?;
            match self.tcp.stream.try_write(input) {
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                result => return Poll::Ready(result),
            }
        }
    }

    fn poll_flush(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<io::Result<()>> {
        // Only Socket closes the TCP transport. TLS shutdown can leave it open.
        Poll::Ready(Ok(()))
    }
}
