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
