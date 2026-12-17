//! Runtime.Version strings have an ASCII grammar. All captured ranges
//! therefore have the same offsets in UTF-8 and Java UTF-16.
use regex::Regex;
use std::{cmp::Ordering, sync::LazyLock};

struct Version<'a> {
    numbers: Vec<i32>,
    pre: Option<&'a str>,
    build: Option<i32>,
    optional: Option<&'a str>,
}

impl<'a> Version<'a> {
    fn parse(s: &'a str) -> Option<Self> {
        static VERSION: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(concat!(
                r"\A(?P<num>[1-9][0-9]*(?:(?:\.0)*\.[1-9][0-9]*)*)",
                r"(?:-(?P<pre>[a-zA-Z0-9]+))?",
                r"(?P<plus>\+(?P<build>0|[1-9][0-9]*)?)?",
                r"(?:-(?P<opt>[-a-zA-Z0-9.]+))?\z"
            ))
            .expect("Java runtime version grammar")
        });
        let caps = VERSION.captures(s)?;
        let pre = caps.name("pre").map(|m| m.as_str());
        let build = caps.name("build");
        let optional = caps.name("opt").map(|m| m.as_str());
        // A plus with no build separates a bare version from optional info.
        if build.is_none() && (caps.name("plus").is_some() != (pre.is_none() && optional.is_some()))
        {
            return None;
        }
        let mut numbers: Vec<i32> = caps["num"]
            .split('.')
            .map(|n| n.parse().unwrap_or(-1))
            .collect();
        let build = build.map(|m| m.as_str().parse().unwrap_or(-1));
        // Component zero signals NumberFormatException to the Wasm body.
        if numbers.contains(&-1) || build == Some(-1) {
            numbers[0] = 0;
        }
        Some(Self {
            numbers,
            pre,
            build,
            optional,
        })
    }
    fn compare(&self, other: &Self, ignore_optional: bool) -> i32 {
        for (a, b) in self.numbers.iter().zip(&other.numbers) {
            if a != b {
                return a - b;
            }
        }
        let size = self.numbers.len() as i32 - other.numbers.len() as i32;
        if size != 0 {
            return size;
        }
        let pre = match (self.pre, other.pre) {
            (None, Some(_)) => 1,
            (Some(_), None) => -1,
            (None, None) => 0,
            (Some(a), Some(b)) => {
                let numeric = |v: &str| v.bytes().all(|d| d.is_ascii_digit());
                match (numeric(a), numeric(b)) {
                    (true, true) => {
                        let a = a.trim_start_matches('0');
                        let b = b.trim_start_matches('0');
                        a.len().cmp(&b.len()).then_with(|| a.cmp(b)) as i32
                    }
                    (true, false) => -1,
                    (false, true) => 1,
                    _ => text_compare(a, b),
                }
            }
        };
        if pre != 0 {
            return pre;
        }
        let build = self.build.cmp(&other.build);
        if build != Ordering::Equal || ignore_optional {
            return build as i32;
        }
        match (self.optional, other.optional) {
            (Some(a), Some(b)) => text_compare(a, b),
            (a, b) => a.cmp(&b) as i32,
        }
    }
}
fn text_compare(a: &str, b: &str) -> i32 {
    a.bytes()
        .zip(b.bytes())
        .find_map(|(x, y)| (x != y).then_some(i32::from(x) - i32::from(y)))
        .unwrap_or(a.len() as i32 - b.len() as i32)
}
pub(super) fn numbers(s: &str) -> Option<Vec<i32>> {
    // The JDK's simple-number fast path passes "" to Integer.parseInt.
    if s.is_empty() {
        return Some(vec![0]);
    }
    let v = Version::parse(s)?;
    let mut data = v.numbers;
    let count = data.len() as i32;
    // The existing first four slots are feature/interim/update/patch.
    // The trailer is also present on Runtime.version() in the linker.
    if data.len() < 4 {
        data.resize(4, 0);
    }
    let start = |part: &str| (part.as_ptr() as usize - s.as_ptr() as usize) as i32;
    data.extend([
        count,
        v.pre.map_or(-1, start),
        v.pre.map_or(-1, |p| start(p) + p.len() as i32),
        v.build.unwrap_or(-1),
        v.optional.map_or(-1, start),
    ]);
    Some(data)
}

pub(super) fn query(a: &str, b: &str, mode: i32) -> i32 {
    let (Some(a), Some(b)) = (Version::parse(a), Version::parse(b)) else {
        return 0;
    };
    if mode & 2 != 0 {
        i32::from(
            a.numbers == b.numbers
                && a.pre == b.pre
                && a.build == b.build
                && (mode & 1 != 0 || a.optional == b.optional),
        )
    } else {
        a.compare(&b, mode & 1 != 0)
    }
}
