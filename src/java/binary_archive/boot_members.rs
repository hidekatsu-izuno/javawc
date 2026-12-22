//! Spring Boot ZipContent searches a hash-sorted central directory. With
//! duplicate names its first match can differ from ZipArchive's last match.
use super::*;

pub(super) type Overrides = HashMap<usize, zip::read::OwnedZipFileEntry>;

pub(super) fn overrides(jar: &Library) -> Result<Overrides> {
    let mut physical =
        zip::unstable::read::ZipIterable::try_new(jar.clone().into_inner(), Default::default())?;
    let mut order = BootMemberOrder::default();
    let mut members = Vec::with_capacity(physical.len());
    for record in physical.files()? {
        let record = record?;
        let name = record.name()?;
        order.push(&name);
        members.push(Some(record));
    }
    let mut result = Overrides::new();
    let mut seen = HashSet::new();
    for position in order.positions() {
        let record = members[position].take().unwrap();
        let name = record.name()?;
        let Some(index) = jar.index_for_name(&name) else {
            continue;
        };
        if seen.insert(index)
            && jar.by_index_data(index)?.central_header_start() != record.central_header_start()
        {
            result.insert(index, record.into());
        }
    }
    Ok(result)
}

/// Lookup order shared by the compiler and the embedded JarFile reader.
/// The first exact name match wins. Enumeration stays in physical order.
#[derive(Default)]
pub struct BootMemberOrder(Vec<(i32, usize)>);

impl BootMemberOrder {
    pub fn push(&mut self, name: &str) {
        let mut hash = name.encode_utf16().fold(0i32, |hash, c| {
            hash.wrapping_mul(31).wrapping_add(i32::from(c))
        });
        if !name.ends_with('/') {
            hash = hash.wrapping_mul(31).wrapping_add(47);
        }
        self.0.push((hash, self.0.len()));
    }

    pub fn positions(mut self) -> impl DoubleEndedIterator<Item = usize> {
        sort(&mut self.0);
        self.0.into_iter().map(|(_, index)| index)
    }
}

// Match ZipContent.Loader's midpoint partition and swaps of equal hashes.
// Recurse only on the smaller side to bound stack use for unbalanced inputs.
fn sort(mut rows: &mut [(i32, usize)]) {
    while rows.len() > 1 {
        let pivot = rows[(rows.len() - 1) / 2].0;
        let (mut left, mut right) = (0, rows.len());
        while left < right {
            while rows[left].0 < pivot {
                left += 1;
            }
            while rows[right - 1].0 > pivot {
                right -= 1;
            }
            if left < right {
                rows.swap(left, right - 1);
                left += 1;
                right -= 1;
            }
        }
        let (low, high) = rows.split_at_mut(left);
        let low = &mut low[..right];
        if low.len() < high.len() {
            sort(low);
            rows = high;
        } else {
            sort(high);
            rows = low;
        }
    }
}

/// Boot creates a virtual ZIP for each class path directory. Work from the
/// physical records, including duplicate names, without expanding any payload.
pub(super) fn directory_lengths<R: Read + Seek>(
    input: &mut R,
    directories: &mut BTreeMap<&[u8], u64>,
) -> Result<()> {
    use std::io::SeekFrom;

    let mut archive = zip::unstable::read::ZipIterable::try_new(input, Default::default())?;
    let files = archive.files()?;
    while let Some(record) = files.next() {
        let record = record?;
        let name = record.name_raw();
        let mut overhead = None;
        for (i, &byte) in name.iter().enumerate() {
            if byte != b'/' || i + 1 == name.len() {
                continue;
            }
            let Some(total) = directories.get_mut(&name[..=i]) else {
                continue;
            };
            let headers = if let Some(headers) = overhead {
                headers
            } else {
                let reader = files.reader_mut();
                // In particular a ZIP64 local header can contain sizes even
                // when the central record has no ZIP64 extra field.
                reader.seek(SeekFrom::Start(record.central_header_start()))?;
                let mut central = [0; 46];
                reader.read_exact(&mut central)?;
                let central_extra = u16::from_le_bytes([central[30], central[31]]);
                reader.seek(SeekFrom::Start(record.header_start()))?;
                let mut local = [0; 30];
                reader.read_exact(&mut local)?;
                let local_name = u16::from_le_bytes([local[26], local[27]]);
                let local_extra = u16::from_le_bytes([local[28], local[29]]);
                let mut headers = 30 + 46 + u64::from(central_extra)
                    + u64::from(local_extra) + record.comment_raw().len() as u64;
                if record.flags().is_using_data_descriptor() {
                    let offset = record.header_start()
                        .checked_add(30 + u64::from(local_name) + u64::from(local_extra))
                        .and_then(|start| start.checked_add(record.compressed_size()))
                        .context("Boot data descriptor offset overflow")?;
                    reader.seek(SeekFrom::Start(offset))?;
                    let mut signature = [0; 4];
                    reader.read_exact(&mut signature)?;
                    headers += if signature == *b"PK\x07\x08" { 16 } else { 12 };
                }
                overhead = Some(headers);
                headers
            };
            let relative = name.len() - (i + 1);
            *total = total.checked_add(headers + 2 * relative as u64)
                .and_then(|n| n.checked_add(record.compressed_size()))
                .context("Boot directory length overflow")?;
        }
    }
    Ok(())
}
