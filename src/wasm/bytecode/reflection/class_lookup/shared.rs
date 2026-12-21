//! Share only records required by both kinds of lookup. The row order,
//! linkage failures and failure redirects belong to each query separately.
use super::*;
use std::collections::HashSet;

// Negative words are reserved for linkage errors. The next bit identifies a
// common record. A 2^30-word table already exceeds the wasm32 byte limit.
pub(super) const COMMON: u32 = 1 << 30;

pub(in crate::wasm::bytecode) struct Packed {
    tables: Vec<(Query, Vec<u32>)>,
    common: Vec<u32>,
}

impl Packed {
    pub(in crate::wasm::bytecode) fn prepare<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        result: &mut HashMap<Query, (Table, Option<Table>)>,
    ) -> Result<()> {
        let common = if self.common.is_empty() {
            None
        } else {
            Some(Table::prepare(self.common, linker)?)
        };
        for (query, words) in self.tables {
            let table = Table::prepare(words, linker)?;
            if let Some(shared) = common {
                anyhow::ensure!(
                    table.array == shared.array,
                    "inconsistent reflection record widths"
                );
            }
            result.insert(query, (table, common));
        }
        Ok(())
    }
}

pub(in crate::wasm::bytecode) fn pack<R: Read + Seek>(
    query: Query,
    queries: &[Query],
    registry: &Registry,
    classes: &Classes<R>,
) -> Packed {
    let mut first = rows(query, registry, classes);
    let other = Query {
        public: !query.public,
        declared: !query.declared,
        ..query
    };
    let mut common = Vec::new();
    let mut tables = Vec::new();
    if query.search && queries.contains(&other) {
        let mut second = rows(other, registry, classes);
        let owners = classes.count() as usize + 1;
        let members = registry.members.len();
        let mut present = vec![0u8; members];
        let mut private_names = HashSet::new();
        for (flag, rows) in [(1, &first), (2, &second)] {
            for &id in &rows.words[owners..] {
                if let Some(mask) = present.get_mut(id as usize) {
                    *mask |= flag;
                }
            }
            for &(id, _) in &rows.redirects {
                private_names.insert(registry.members[id as usize].reference.name.as_str());
            }
        }
        // A name shared with an exclusive overload would be duplicated on
        // the first lookup. Keep the entire overload group in the local pool.
        let named = query.kind != Kind::Constructor;
        if named {
            for (&mask, member) in present.iter().zip(&registry.members) {
                if mask == 1 || mask == 2 {
                    private_names.insert(member.reference.name.as_str());
                }
            }
        }
        let mut names = HashMap::new();
        let mut offsets = vec![0; members];
        for (id, mask) in present.into_iter().enumerate() {
            let member = &registry.members[id];
            if mask != 3 || (named && private_names.contains(member.reference.name.as_str())) {
                continue;
            }
            offsets[id] = COMMON | common.len() as u32;
            common.push(id as u32);
            signature(&mut common, member, named, &mut names);
        }
        // Preserve narrow arrays for small lookups. A common record with a
        // large word guarantees both original tables also needed i32.
        if common.len() >= 1024
            && common.iter().any(|&v| v > u16::MAX as u32)
            && common.len() < COMMON as usize
            && [&first, &second]
                .iter()
                .all(|r| r.words.len() < COMMON as usize)
        {
            first.append(registry, offsets.clone());
            second.append(registry, offsets);
        } else {
            common.clear();
            first.append(registry, vec![]);
            second.append(registry, vec![]);
        }
        tables.push((other, second.words));
    } else if query.search {
        first.append(registry, vec![]);
    }
    tables.push((query, first.words));
    Packed { tables, common }
}

fn signature<'a>(
    words: &mut Vec<u32>,
    member: &'a super::super::Member,
    named: bool,
    names: &mut HashMap<&'a str, u32>,
) {
    words.push(member.params.len() as u32);
    words.extend(member.params.iter().map(|parameter| parameter.id() as u32));
    if named {
        let slot = words.len();
        words.push(0);
        words[slot] = text_offset(words, names, &member.reference.name);
    }
}

impl Rows {
    fn append(&mut self, registry: &Registry, mut offsets: Vec<u32>) {
        let mut names = HashMap::new();
        let count = registry.members.len();
        offsets.resize(count + self.redirects.len(), 0);
        append_with_offsets(&mut self.words, &mut offsets, |id, words| {
            let source = if (id as usize) < count {
                id
            } else {
                let (source, marker) = self.redirects[id as usize - count];
                *words.last_mut().unwrap() = marker;
                source
            };
            signature(
                words,
                &registry.members[source as usize],
                self.named,
                &mut names,
            );
        });
    }
}
