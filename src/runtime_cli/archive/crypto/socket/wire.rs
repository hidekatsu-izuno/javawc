use std::{
    io::{self, Cursor, Read},
    net::Shutdown,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicI32, Ordering},
    },
    task::{Context, Poll, ready},
};

use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::{TcpStream, UdpSocket},
    sync::{OwnedRwLockReadGuard, OwnedRwLockWriteGuard, RwLock},
};

use tokio_openssl::SslStream;

// Tokio splits the channel after the handshake. Sample SSL_pending while the
// read half has exclusive access so available() never blocks on another read.
pub(super) struct TlsChannel {
    pub(super) stream: SslStream<Wire>,
    pub(super) pending: Arc<AtomicI32>,
}

impl AsyncRead for TlsChannel {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let result = ready!(Pin::new(&mut self.stream).poll_read(cx, buf));
        let remaining = if result.is_ok() {
            self.stream.ssl().pending() as i32
        } else {
            0
        };
        self.pending.store(remaining, Ordering::Relaxed);
        Poll::Ready(result)
    }
}

impl AsyncWrite for TlsChannel {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

// The deprecated Socket(..., false) exposes a connected UDP socket
// through InputStream and OutputStream up to the Java 21 target.
enum Stream {
    Tcp(TcpStream),
    Datagram(UdpSocket),
}

pub(super) struct Transport {
    stream: Stream,
    plain: Arc<RwLock<()>>,
    read_eof: AtomicBool,
}

impl Transport {
    pub(super) fn new(stream: TcpStream) -> Self {
        Self::from_stream(Stream::Tcp(stream))
    }

    pub(super) fn datagram(socket: UdpSocket) -> Self {
        Self::from_stream(Stream::Datagram(socket))
    }

    fn from_stream(stream: Stream) -> Self {
        Self {
            stream,
            plain: Arc::new(RwLock::new(())),
            read_eof: AtomicBool::new(false),
        }
    }

    pub(super) fn is_datagram(&self) -> bool {
        matches!(self.stream, Stream::Datagram(_))
    }

    pub(super) fn open_plain(&self) -> Option<OwnedRwLockReadGuard<()>> {
        Arc::clone(&self.plain).try_read_owned().ok()
    }

    pub(super) fn open_layer(&self) -> Option<OwnedRwLockWriteGuard<()>> {
        if self.is_datagram() {
            return None;
        }
        Arc::clone(&self.plain).try_write_owned().ok()
    }

    pub(super) fn shutdown(&self) {
        let _ = self.shutdown_direction(Shutdown::Both);
    }

    pub(super) fn shutdown_direction(&self, direction: Shutdown) -> io::Result<()> {
        match self.socket_ref().shutdown(direction) {
            Err(error) if error.kind() == io::ErrorKind::NotConnected => Ok(()),
            result => result,
        }
    }

    pub(super) async fn send_urgent(&self, byte: u8) -> io::Result<()> {
        let Stream::Tcp(stream) = &self.stream else {
            return Err(io::ErrorKind::Unsupported.into());
        };
        stream
            .async_io(tokio::io::Interest::WRITABLE, || {
                match self.socket_ref().send_out_of_band(&[byte])? {
                    1 => Ok(()),
                    _ => Err(io::ErrorKind::WriteZero.into()),
                }
            })
            .await
    }

    #[cfg(unix)]
    pub(super) fn available(&self) -> io::Result<i32> {
        use std::os::fd::AsRawFd;
        let mut count = 0i32;
        // SAFETY: self owns the socket and FIONREAD writes one int.
        let status =
            unsafe { libc::ioctl(self.socket_ref().as_raw_fd(), libc::FIONREAD, &mut count) };
        if status == 0 {
            Ok(count)
        } else {
            Err(io::Error::last_os_error())
        }
    }

    #[cfg(windows)]
    pub(super) fn available(&self) -> io::Result<i32> {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Networking::WinSock::{FIONREAD, ioctlsocket};
        let mut count = 0u32;
        // SAFETY: the socket remains live and count is a writable u_long.
        let status =
            unsafe { ioctlsocket(self.socket_ref().as_raw_socket() as _, FIONREAD, &mut count) };
        if status == 0 {
            Ok(i32::try_from(count).unwrap_or(i32::MAX))
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub(super) fn read_eof(&self) -> bool {
        self.read_eof.load(Ordering::Relaxed)
    }

    pub(super) fn socket_ref(&self) -> socket2::SockRef<'_> {
        match &self.stream {
            Stream::Tcp(stream) => socket2::SockRef::from(stream),
            Stream::Datagram(socket) => socket2::SockRef::from(socket),
        }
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
        let stream = match &self.tcp.stream {
            Stream::Datagram(socket) => return socket.poll_recv(context, target),
            Stream::Tcp(stream) => stream,
        };
        loop {
            ready!(stream.poll_read_ready(context))?;
            match stream.try_read_buf(target) {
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
        let stream = match &self.tcp.stream {
            Stream::Datagram(socket) => return socket.poll_send(context, input),
            Stream::Tcp(stream) => stream,
        };
        loop {
            ready!(stream.poll_write_ready(context))?;
            match stream.try_write(input) {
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
