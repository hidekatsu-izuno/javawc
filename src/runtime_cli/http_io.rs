//! Body frame ownership and byte transfers for the binary Servlet and HTTP runtime.

use std::{
    future::poll_fn,
    ops::Range,
    pin::Pin,
    task::{Context, Poll, ready},
};

use hyper::{
    HeaderMap,
    body::{Body, Bytes},
};
use wasmtime::{
    ArrayRef, ArrayRefPre, AsContext, AsContextMut, Result, Rooted, StorageType, ensure,
};
use wasmtime_wasi_http::{Error, WasiBody};

#[derive(Default)]
pub(super) struct BodyFrames {
    stream: Option<WasiBody>,
    pending: Bytes,
    trailers: Option<HeaderMap>,
    aborted: bool,
}

impl BodyFrames {
    pub(super) fn new(stream: WasiBody) -> Self {
        Self {
            stream: Some(stream),
            ..Self::default()
        }
    }

    pub(super) fn available(&self) -> usize {
        self.pending.len()
    }

    pub(super) fn at_end(&self) -> bool {
        self.pending.is_empty() && self.stream.as_ref().is_none_or(Body::is_end_stream)
    }

    pub(super) fn completed(&self) -> bool {
        !self.aborted && self.at_end()
    }

    pub(super) fn trailers(&self) -> Option<&HeaderMap> {
        self.trailers.as_ref()
    }

    pub(super) fn discard(&mut self) {
        self.aborted = !self.completed();
        self.stream = None;
        self.pending = Bytes::new();
    }

    pub(super) async fn read(&mut self, limit: usize) -> std::result::Result<Bytes, Error> {
        if limit == 0 {
            return Ok(Bytes::new());
        }
        self.fill().await?;
        Ok(self.take(limit))
    }

    pub(super) async fn fill(&mut self) -> std::result::Result<(), Error> {
        poll_fn(|cx| self.poll_fill(cx)).await
    }

    pub(super) fn take(&mut self, limit: usize) -> Bytes {
        self.pending.split_to(limit.min(self.pending.len()))
    }

    pub(super) fn poll_fill(
        &mut self,
        cx: &mut Context<'_>,
    ) -> Poll<std::result::Result<(), Error>> {
        while self.pending.is_empty() {
            let Some(stream) = &mut self.stream else {
                break;
            };
            match ready!(Pin::new(stream).poll_frame(cx)) {
                Some(Ok(frame)) => match frame.into_data() {
                    Ok(data) => self.pending = data,
                    Err(frame) => {
                        if let Ok(trailers) = frame.into_trailers() {
                            self.trailers = Some(trailers);
                        }
                    }
                },
                Some(Err(error)) => {
                    self.aborted = true;
                    self.stream = None;
                    return Poll::Ready(Err(error));
                }
                None => self.stream = None,
            }
        }
        Poll::Ready(Ok(()))
    }
}

pub(super) struct GuestBytes<'a> {
    array: &'a Rooted<ArrayRef>,
    range: Range<u32>,
}

impl<'a> GuestBytes<'a> {
    pub(super) fn new(
        store: impl AsContext,
        array: &'a Rooted<ArrayRef>,
        start: i32,
        length: i32,
    ) -> Result<Self> {
        ensure!(
            matches!(
                array.ty(store.as_context())?.element_type(),
                StorageType::I8
            ),
            "expected a guest byte array"
        );
        let start = u32::try_from(start)?;
        let length = u32::try_from(length)?;
        let capacity = array.len(store)?;
        ensure!(
            start <= capacity && length <= capacity - start,
            "guest byte array range is out of bounds"
        );
        Ok(Self {
            array,
            range: start..start + length,
        })
    }

    pub(super) fn len(&self) -> usize {
        self.range.len()
    }

    /// Borrow a checked subrange only until the next call into the guest.
    pub(super) fn with_range<R>(
        &self,
        store: impl AsContextMut,
        offset: usize,
        length: usize,
        read: impl FnOnce(&[u8]) -> R,
    ) -> Result<R> {
        let start = self.chunk_start(offset, length)?;
        self.array.with_i8_range(store, start, length, read)
    }

    pub(super) fn copy_to(
        &self,
        store: impl AsContextMut,
        offset: usize,
        output: &mut [u8],
    ) -> Result<()> {
        let start = self.chunk_start(offset, output.len())?;
        self.array.copy_i8_range_to_slice(store, start, output)
    }

    pub(super) fn copy_from(
        &self,
        store: impl AsContextMut,
        offset: usize,
        input: &[u8],
    ) -> Result<()> {
        let start = self.chunk_start(offset, input.len())?;
        self.array.copy_i8_range_from_slice(store, start, input)
    }

    fn chunk_start(&self, offset: usize, length: usize) -> Result<u32> {
        ensure!(
            offset <= self.len() && length <= self.len() - offset,
            "byte transfer exceeds the guest array range"
        );
        Ok(self.range.start + offset as u32)
    }
}

pub(super) fn bytes_array(
    mut store: impl AsContextMut,
    template: &Rooted<ArrayRef>,
    bytes: &[u8],
) -> Result<Rooted<ArrayRef>> {
    let ty = template.ty(store.as_context())?;
    let allocator = ArrayRefPre::new(store.as_context_mut(), ty);
    ArrayRef::new_from_i8_slice(store, &allocator, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::VecDeque;

    use http_body_util::{BodyExt, Full};
    use hyper::body::Frame;
    use wasmtime::{ArrayType, Config, Engine, FieldType, Mutability, Store};

    #[tokio::test]
    async fn splitting_a_frame_keeps_its_remaining_bytes_owned() {
        let payload = Bytes::from_static(b"abcdef");
        let mut body = BodyFrames::new(
            Full::new(payload.clone())
                .map_err(|never| match never {})
                .boxed_unsync(),
        );
        let first = body.read(2).await.unwrap();
        assert_eq!(first.as_ptr(), payload.as_ptr());
        assert_eq!(first, "ab");
        assert_eq!(body.available(), 4);
        assert!(!body.at_end());

        let rest = body.read(16).await.unwrap();
        assert_eq!(rest, "cdef");
        assert!(body.at_end());
        assert!(body.read(1).await.unwrap().is_empty());
        assert_eq!(first, "ab");
    }

    #[tokio::test]
    async fn trailers_follow_all_body_bytes_and_survive_close_after_eof() {
        struct Frames(VecDeque<Result<Frame<Bytes>, Error>>);

        impl Body for Frames {
            type Data = Bytes;
            type Error = Error;

            fn poll_frame(
                mut self: Pin<&mut Self>,
                _: &mut Context<'_>,
            ) -> Poll<Option<Result<Frame<Bytes>, Error>>> {
                Poll::Ready(self.0.pop_front())
            }
        }

        let mut trailers = HeaderMap::new();
        trailers.insert("x-digest", "done".parse().unwrap());
        let mut body = BodyFrames::new(
            Frames(VecDeque::from([
                Ok(Frame::data(Bytes::from_static(b"abc"))),
                Ok(Frame::trailers(trailers)),
            ]))
            .boxed_unsync(),
        );
        assert_eq!(body.read(16).await.unwrap(), "abc");
        assert!(!body.completed());
        assert!(body.trailers().is_none());
        assert!(body.read(16).await.unwrap().is_empty());
        assert!(body.completed());
        body.discard();
        assert!(body.completed());
        assert_eq!(body.trailers().unwrap()["x-digest"], "done");

        let mut aborted = BodyFrames::new(
            Frames(VecDeque::from([
                Ok(Frame::data(Bytes::from_static(b"abc"))),
                Err(Error::ConnectionTerminated),
            ]))
            .boxed_unsync(),
        );
        assert_eq!(aborted.read(16).await.unwrap(), "abc");
        assert!(aborted.read(16).await.is_err());
        assert!(!aborted.completed());
        aborted.discard();
        assert!(!aborted.completed());
    }

    #[test]
    fn guest_byte_array_fill_preserves_packed_values_across_gc() -> Result<()> {
        use wasmtime::{Collector, Val};

        for collector in [Collector::Auto, Collector::DeferredReferenceCounting] {
            let engine = Engine::new(Config::new().wasm_gc(true).collector(collector))?;
            let mut store = Store::new(&engine, ());
            for mutability in [Mutability::Var, Mutability::Const] {
                let ty = ArrayType::new(&engine, FieldType::new(mutability, StorageType::I8));
                let pre = ArrayRefPre::new(&mut store, ty);
                for (len, value) in [(0, 0), (1, -1), (513, 0x1ab), (262_145, 0)] {
                    let array = ArrayRef::new(&mut store, &pre, &Val::I32(value), len)?;
                    store.gc(None)?;
                    let mut bytes = vec![42; len as usize];
                    array.copy_to_i8_slice(&mut store, &mut bytes)?;
                    assert!(bytes.iter().all(|&byte| byte == value as u8));
                    if len != 0 {
                        let write = array.copy_i8_range_from_slice(&mut store, len - 1, &[7]);
                        assert_eq!(write.is_ok(), mutability == Mutability::Var);
                    }
                }
                assert!(ArrayRef::new(&mut store, &pre, &Val::I64(0), 1).is_err());
            }
            let ty = ArrayType::new(&engine, FieldType::new(Mutability::Var, StorageType::I16));
            let pre = ArrayRefPre::new(&mut store, ty);
            let words = ArrayRef::new(&mut store, &pre, &Val::I32(0x1234), 3)?;
            assert_eq!(words.get(&mut store, 2)?.unwrap_i32(), 0x1234);
        }
        Ok(())
    }

    #[test]
    fn guest_transfers_respect_the_slice_and_array_mutability() -> Result<()> {
        let engine = Engine::new(Config::new().wasm_gc(true))?;
        let mut store = Store::new(&engine, ());
        let array = |store: &mut Store<()>, mutability| {
            let ty = ArrayType::new(&engine, FieldType::new(mutability, StorageType::I8));
            let allocator = ArrayRefPre::new(&mut *store, ty);
            ArrayRef::new_from_i8_slice(store, &allocator, &[1, 2, 3, 4, 5])
        };
        let mutable = array(&mut store, Mutability::Var)?;
        let range = GuestBytes::new(&store, &mutable, 1, 3)?;
        range.copy_from(&mut store, 1, &[254, 255])?;
        let mut bytes = [0; 2];
        range.copy_to(&mut store, 1, &mut bytes)?;
        assert_eq!(bytes, [254, 255]);
        assert_eq!(
            range.with_range(&mut store, 1, 2, |bytes| [bytes[0], bytes[1]])?,
            bytes
        );
        assert!(
            range
                .with_range(&mut store, 2, 2, |_| unreachable!())
                .is_err()
        );
        assert!(range.copy_from(&mut store, 2, &[7, 8]).is_err());
        let mut all = [0; 5];
        mutable.copy_to_i8_slice(&mut store, &mut all)?;
        assert_eq!(all, [1, 2, 254, 255, 5]);

        let immutable = array(&mut store, Mutability::Const)?;
        for array in [&mutable, &immutable] {
            assert_eq!(array.with_i8_range(&mut store, 1, 1, |bytes| bytes[0])?, 2);
            assert!(array.with_i8_range(&mut store, 5, 0, |bytes| bytes.is_empty())?);
            assert!(
                array
                    .with_i8_range(&mut store, 5, 1, |_| unreachable!())
                    .is_err()
            );
            assert!(
                array
                    .with_i8_range(&mut store, u32::MAX, 0, |_| unreachable!())
                    .is_err()
            );
        }
        let range = GuestBytes::new(&store, &immutable, 0, 1)?;
        assert!(range.copy_from(&mut store, 0, &[9]).is_err());
        range.copy_to(&mut store, 0, &mut bytes[..1])?;
        assert_eq!(bytes[0], 1);
        Ok(())
    }
}
