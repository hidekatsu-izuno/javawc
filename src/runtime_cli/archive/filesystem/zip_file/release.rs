//! Per-mount aliases for a multi-release ZipFS. Raw META-INF paths remain
//! addressable. A lookup returns the physical index, so streams never need
//! virtual offsets or a second copy of the selected data.
use crate::runtime_cli::MutexExt;
use super::*;
use javawc::wasm::archive_runtime::jar_manifest::{Parser, Record};

pub(super) struct View {
    selected: Arc<Aliases>,
    extra: Vec<(Arc<str>, usize)>,
}

// Keep only the logical-to-physical mapping for URI construction after
// close. Never retain the archive, its streams or its central directory.
pub(super) type Aliases = HashMap<Arc<str>, (usize, Arc<str>)>;

impl View {
    pub(super) fn aliases(&self) -> Arc<Aliases> {
        self.selected.clone()
    }

    pub(super) fn lookup(&self, name: &str, directory: bool) -> Option<usize> {
        self.selected
            .get(name)
            .or_else(|| {
                if directory && !name.ends_with('/') {
                    self.selected.get(format!("{name}/").as_str())
                } else {
                    None
                }
            })
            .map(|(index, _)| *index)
    }

    pub(super) fn extra(&self, index: usize) -> Option<(String, usize)> {
        self.extra
            .get(index)
            .map(|(name, index)| (name.to_string(), *index))
    }
}

fn enabled(entries: &mut Directory, release: u16) -> Option<bool> {
    let Some(index) = entries.index_for_name_raw(ManifestIndex::PATH) else {
        return Some(false);
    };
    let mut input = entries.by_index(index).ok()?;
    let mut parser = Parser::new(release);
    let mut buffer = [0; 4096];
    let mut enabled = false;
    loop {
        match parser.record() {
            Record::NeedInput => {
                let n = input.read(&mut buffer).ok()?;
                parser.push(&buffer[..n], n == 0);
            }
            Record::Attribute(key, value) if key.eq_ignore_ascii_case("Multi-Release") => {
                enabled = value.eq_ignore_ascii_case("true");
            }
            Record::Attribute(..) => {}
            Record::End | Record::Section(_) => return Some(enabled),
            Record::Invalid(_) => return None,
        }
    }
}

fn feature(value: &str, kind: i32, release: i32) -> std::result::Result<i32, i32> {
    if kind == abi::RELEASE_STRING && value == "runtime" {
        return Ok(release);
    }
    if kind == abi::RELEASE_INVALID {
        return Err(abi::RELEASE_ARGUMENT);
    }
    if release >= 17
        && (!value
            .as_bytes()
            .first()
            .is_some_and(|b| matches!(b, b'1'..=b'9'))
            || !value.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(abi::RELEASE_ARGUMENT);
    }
    value.parse().map_err(|_| abi::RELEASE_NUMBER)
}

fn select(entries: &Directory, encoding: Encoding, feature: i32) -> Option<View> {
    // ZipFS walks one subtree per numeric version, including versions
    // below 9. Its sibling list is in reverse insertion order, so the
    // first directory wins when spellings such as 9 and 09 collide.
    let mut directories = HashMap::<i32, Arc<str>>::new();
    let mut best = HashMap::<Arc<str>, (i32, usize)>::new();
    for index in 0..entries.len() {
        let entry = entries.by_index_data(index).ok()?;
        let codec = entry_encoding(entry.flags().as_u16(), encoding);
        let name = codec.decode_strict(entry.name_raw())?;
        let Some((version, logical)) = name
            .strip_prefix("META-INF/versions/")
            .and_then(|n| n.split_once('/'))
        else {
            continue;
        };
        let Ok(v) = version.parse::<i32>() else {
            continue;
        };
        if v > feature {
            continue;
        }
        let directory = directories.entry(v).or_insert_with(|| Arc::from(version));
        // Only file leaves create aliases. Their parent directories are
        // inferred from the logical paths by the ZipFS directory iterator.
        if directory.as_ref() != version
            || logical.is_empty()
            || logical.ends_with('/')
            || logical.starts_with('/')
            || logical.split('/').any(|s| matches!(s, "." | ".."))
        {
            continue;
        }
        if let Some(current) = best.get_mut(logical) {
            if current.0 <= v {
                *current = (v, index);
            }
        } else {
            best.insert(Arc::from(logical), (v, index));
        }
    }
    let mut extra = Vec::new();
    let mut selected = HashMap::with_capacity(best.len());
    for (name, (version, index)) in best {
        if entries.index_for_name_raw(name.as_bytes()).is_none() {
            extra.push((name.clone(), index));
        }
        selected.insert(name, (index, directories[&version].clone()));
    }
    extra.sort_unstable_by_key(|(_, index)| *index);
    Some(View {
        selected: Arc::new(selected),
        extra,
    })
}

pub(super) fn configure(zip: &Archive, release: i32, kind: i32, value: &str) -> i32 {
    let mut guard = zip.entries.lock_unpoisoned();
    let Some(entries) = guard.as_mut() else {
        return abi::RELEASE_IO;
    };
    let count = entries.len();
    match enabled(entries, release as u16) {
        Some(false) => return count as i32,
        None => return abi::RELEASE_IO,
        Some(true) => {}
    }
    let feature = match feature(value, kind, release) {
        Ok(v) => v.max(0),
        Err(code) => return code,
    };
    let Some(view) = select(entries, zip.encoding, feature) else {
        return abi::RELEASE_IO;
    };
    let Ok(total) = i32::try_from(count + view.extra.len()) else {
        return abi::RELEASE_IO;
    };
    entries.view = Some(Box::new(view));
    total
}
