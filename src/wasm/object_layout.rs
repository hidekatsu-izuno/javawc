//! Logical Java field layout shared by archive and runtime class definitions.
use crate::java::classfile::{ClassFile, STATIC};

// Logical byte widths in the compressed-reference guest layout.
pub(super) fn element_width(kind: u8) -> i32 {
    match kind {
        b'Z' | b'B' => 1,
        b'S' | b'C' => 2,
        b'J' | b'D' => 8,
        _ => 4,
    }
}

const HEADER: i64 = 12;
pub(super) const ARRAY_HEADER: i64 = 16;
pub(super) const ALIGN: i64 = 8;

pub(super) fn aligned_header_size() -> i64 {
    aligned(HEADER, ALIGN)
}

fn aligned(offset: i64, width: i64) -> i64 {
    (offset + width - 1) & -width
}

// Keep alignment gaps available for narrower fields in a declaring class.
// The instance's trailing padding is applied only after the full hierarchy.
pub(super) struct Layout {
    reuse_inherited_gaps: bool,
    end: i64,
    gaps: Vec<(i64, i64)>,
}

impl Layout {
    pub(super) fn new(release: u16) -> Self {
        Self {
            reuse_inherited_gaps: release >= 15,
            end: HEADER,
            gaps: Vec::new(),
        }
    }

    pub(super) fn size(&self) -> i64 {
        aligned(self.end, ALIGN)
    }

    // Each slice describes one declaring class, starting with the oldest
    // superclass. A Rust-backed type may omit Java's abstract base classes.
    pub(super) fn platform(name: &str, release: u16) -> Option<Self> {
        let levels: &[&[u8]] = match name {
            "java/lang/Object"
            | "java/lang/Number"
            | "java/lang/Record"
            | "java/util/AbstractCollection"
            | "java/util/AbstractSet" => &[],
            "java/lang/String" if release == 8 => &[b"[I"],
            "java/lang/String" if release == 11 => &[b"[BI"],
            "java/lang/String" => &[b"[BZI"],
            "java/lang/Enum" if release >= 21 => &[b"LII"],
            "java/lang/Enum" => &[b"LI"],
            "java/lang/Throwable"
            | "java/lang/Exception"
            | "java/lang/Error"
            | "java/lang/RuntimeException"
            | "java/lang/IllegalArgumentException"
            | "java/lang/IllegalStateException"
            | "java/io/IOException" => &[b"LLL[IL"],
            "java/lang/ref/Reference"
            | "java/lang/ref/WeakReference"
            | "java/lang/ref/PhantomReference" => &[b"LLLL"],
            "java/lang/ref/SoftReference" => &[b"LLLL", b"J"],
            "java/util/AbstractList" => &[b"I"],
            "java/util/ArrayList" => &[b"I", b"[I"],
            "java/util/AbstractMap" => &[b"LL"],
            "java/util/HashMap" => &[b"LL", b"[LIIIF"],
            "java/util/LinkedHashMap" if release >= 21 => &[b"LL", b"[LIIIF", b"LLZI"],
            "java/util/LinkedHashMap" => &[b"LL", b"[LIIIF", b"LLZ"],
            "java/util/HashSet" | "java/util/LinkedHashSet" => &[b"L"],
            _ => return None,
        };
        let mut layout = Self::new(release);
        for level in levels {
            layout.fields(level.iter().copied());
        }
        Some(layout)
    }

    pub(super) fn declared(&mut self, file: &ClassFile) {
        self.fields(
            file.fields
                .iter()
                .filter(|field| field.access & STATIC == 0)
                .map(|field| field.descriptor.as_bytes()[0]),
        );
    }

    pub(super) fn add(&mut self, width: i64) {
        if let Some((i, start)) = self.gaps.iter().enumerate().find_map(|(i, &(lo, hi))| {
            let start = aligned(lo, width);
            (start + width <= hi).then_some((i, start))
        }) {
            let (lo, hi) = self.gaps.remove(i);
            if lo < start {
                self.gaps.push((lo, start));
            }
            if start + width < hi {
                self.gaps.push((start + width, hi));
            }
        } else {
            let start = aligned(self.end, width);
            if self.end < start {
                self.gaps.push((self.end, start));
            }
            self.end = start + width;
        }
    }

    pub(super) fn fields(&mut self, types: impl Iterator<Item = u8>) {
        // Before the JDK 15 field layout change, subclasses started at
        // the next heap reference slot and could not fill holes in a base.
        // Rounding to the full object alignment here would waste a slot.
        if !self.reuse_inherited_gaps {
            self.gaps.clear();
            self.end = aligned(self.end, 4);
        }
        // Group references after primitives to keep the oop map compact.
        let mut counts = [0usize; 5];
        for kind in types {
            let index = match kind {
                b'L' | b'[' => 4,
                _ => 3 - element_width(kind).trailing_zeros() as usize,
            };
            counts[index] += 1;
        }
        for (width, count) in [8, 4, 2, 1, 4].into_iter().zip(counts) {
            for _ in 0..count {
                self.add(width);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Layout;

    #[test]
    fn inherited_alignment_gap_is_shared_by_subclasses() {
        let mut layout = Layout::new(25);
        layout.fields(b"J".iter().copied());
        assert_eq!(layout.size(), 24);
        layout.fields(b"SZ".iter().copied());
        layout.fields(b"B".iter().copied());
        assert_eq!(layout.size(), 24);
        layout.fields(b"L[".iter().copied());
        assert_eq!(layout.size(), 32);
    }

    #[test]
    fn legacy_layout_seals_superclass_gaps_but_keeps_word_alignment() {
        for release in [8, 11] {
            let mut layout = Layout::new(release);
            layout.fields(b"J".iter().copied());
            layout.fields(b"J".iter().copied());
            layout.fields(b"I".iter().copied());
            assert_eq!(layout.size(), 40);
            let mut layout = Layout::new(release);
            layout.fields(b"B".iter().copied());
            layout.fields(b"B".iter().copied());
            assert_eq!(layout.size(), 24);
            let mut layout = Layout::new(release);
            layout.fields(b"II".iter().copied());
            layout.fields(b"I".iter().copied());
            assert_eq!(layout.size(), 24);
        }
    }

    #[test]
    fn mixed_archive_and_runtime_hierarchy() {
        for (fields, expected) in [("I", 32), ("JDL", 48)] {
            let mut layout = Layout::new(25);
            for level in ["J", "J", fields] {
                layout.fields(level.bytes());
            }
            assert_eq!(layout.size(), expected);
        }
    }

    #[test]
    fn platform_base_keeps_its_trailing_padding_available() {
        let mut layout = Layout::platform("java/lang/RuntimeException", 25).unwrap();
        assert_eq!(layout.size(), 40);
        layout.fields(b"I".iter().copied());
        assert_eq!(layout.size(), 40);
        layout.fields(b"Z".iter().copied());
        assert_eq!(layout.size(), 48);
    }
}
