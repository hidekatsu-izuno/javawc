//! Per-exchange header diagnostics and HTTP/1 accounting before normalization.
//! This observer does not consume the body or decide how to frame it.
use std::sync::{Arc, OnceLock};

const OVERHEAD: usize = 32;

#[derive(Clone)]
pub(in crate::runtime_cli) struct Limit {
    maximum: usize,
    exceeded: Arc<OnceLock<String>>,
}

impl Limit {
    pub(in crate::runtime_cli) fn new(maximum: usize) -> Option<Self> {
        (maximum > 0).then(|| Self {
            maximum,
            exceeded: Arc::default(),
        })
    }

    pub(in crate::runtime_cli) fn failure(&self) -> Option<String> {
        self.exceeded.get().cloned()
    }

    pub(in crate::runtime_cli) fn maximum(&self) -> u32 {
        self.maximum as u32
    }

    pub(in crate::runtime_cli) fn http2_exceeded(&self, size: usize) {
        let _ = self.exceeded.set(format!(
            "Size exceeds MAX_HEADERS_LIST_SIZE: {size} > {}",
            self.maximum
        ));
    }
}

pub(super) struct Counter {
    limit: Limit,
    head: Head,
}

#[derive(Default)]
struct Head {
    committed: usize,
    // Bytes before the first colon, excluding the colon itself.
    name: Option<usize>,
    line: usize,
    value_start: Option<usize>,
    value_len: usize,
    line_break: bool,
    status: u16,
}

impl Counter {
    pub(super) fn new(limit: Limit) -> Self {
        Self {
            limit,
            head: Head::default(),
        }
    }

    // Count the raw line while reading it. Only the trimmed name/value
    // contribution is retained when starting the next field.
    pub(super) fn observe(&mut self, bytes: &[u8]) -> Result<bool, std::io::Error> {
        let head = &mut self.head;
        for &byte in bytes {
            if byte == b'\r' {
                continue;
            }
            if byte == b'\n' {
                if head.committed == 0 {
                    if head.line != 0 {
                        head.committed = OVERHEAD + head.line;
                        head.line = 0;
                    }
                } else if head.line_break || head.line == 0 {
                    if (100..200).contains(&head.status) && head.status != 101 {
                        *head = Head::default();
                    } else {
                        return Ok(true);
                    }
                } else {
                    head.line_break = true;
                }
                continue;
            }
            if head.line_break {
                head.line_break = false;
                if !matches!(byte, b' ' | b'\t') {
                    if let Some(name) = head.name.take() {
                        head.committed += OVERHEAD + name + head.value_len;
                    }
                    head.value_start = None;
                    head.value_len = 0;
                    head.line = 0;
                }
            }
            if head.committed == 0 {
                if (9..12).contains(&head.line) && byte.is_ascii_digit() {
                    head.status = head.status * 10 + u16::from(byte - b'0');
                }
            } else if head.name.is_none() {
                if byte == b':' {
                    head.name = Some(head.line);
                }
            } else if byte > b' ' {
                let start = *head.value_start.get_or_insert(head.line);
                head.value_len = head.line + 1 - start;
            }
            head.line += 1;
            let size = head.committed + OVERHEAD + head.line;
            if size > self.limit.maximum {
                let _ = self.limit.exceeded.set(format!(
                    "Header size too big: {size} > {}",
                    self.limit.maximum
                ));
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "HTTP response header limit exceeded",
                ));
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_head_and_body() {
        // The first field contributes 32 + 1 + 1 after trimming the tabs.
        // The second requires another 32 + 4 while being read.
        let input =
            b"HTTP/1.1 103 Early Hints\r\n\r\nHTTP/1.1 200 OK\r\nX:\ta\t\r\nY: b\r\n\r\nbody";
        for width in 1..=input.len() {
            let mut counter = Counter::new(Limit::new(117).unwrap());
            assert!(
                input
                    .chunks(width)
                    .any(|part| counter.observe(part).unwrap())
            );
            let limit = Limit::new(116).unwrap();
            let mut counter = Counter::new(limit.clone());
            assert!(
                input
                    .chunks(width)
                    .any(|part| counter.observe(part).is_err())
            );
            assert_eq!(
                limit.failure().as_deref(),
                Some("Header size too big: 117 > 116")
            );
        }
    }

    #[test]
    fn stop_at_limit_without_waiting_for_a_line_ending() {
        assert!(Limit::new(0).is_none());
        let mut counter = Counter::new(Limit::new(47).unwrap());
        assert!(!counter.observe(b"HTTP/1.1 200 OK").unwrap());
        assert!(counter.observe(b"!").is_err());
    }
}
