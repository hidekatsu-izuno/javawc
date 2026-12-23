//! Whole-string boolean matches only. Missing, unsupported, or over-budget
//! hints fall back to the linked String.matches implementation.
use super::*;
use abi::dfa::{MAX_ENTRIES, MAX_LEN, SECTION};
use regex_automata::{
    Input,
    dfa::{Automaton, dense},
    nfa::thompson,
    util::syntax,
};
use std::collections::HashMap;

const TOTAL: usize = 256 * 1024;
const PER_DFA: usize = 32 * 1024;
type Table = dense::DFA<Vec<u32>>;

#[derive(Default)]
pub(crate) struct Tables {
    by_release: HashMap<i32, HashMap<Vec<u16>, Arc<Table>>>,
    bytes: usize,
    attempts: usize,
}

impl Tables {
    pub(crate) fn register(&mut self, bytes: &[u8]) {
        for item in wasmparser::Parser::new(0).parse_all(bytes) {
            let Ok(wasmparser::Payload::CustomSection(section)) = item else {
                continue;
            };
            if section.name() == SECTION {
                self.add(section.data());
                break;
            }
        }
    }

    fn add(&mut self, data: &[u8]) {
        let Some((release, sources)) = abi::dfa::decode(data) else {
            return;
        };
        let entries = self.by_release.entry(release).or_default();
        for source in sources {
            if self.attempts >= MAX_ENTRIES || self.bytes >= TOTAL {
                break;
            }
            let source: Vec<u16> = source.iter().copied().map(u16::from).collect();
            if entries.contains_key(&source) {
                continue;
            }
            self.attempts += 1;
            let Some(pattern) = ascii::full_pattern(&source, release) else {
                continue;
            };
            let limit = (TOTAL - self.bytes).min(PER_DFA);
            let Ok(table) = dense::Builder::new()
                .syntax(syntax::Config::new().unicode(false).utf8(false))
                .thompson(thompson::Config::new().nfa_size_limit(Some(64 * 1024)))
                .configure(
                    dense::Config::new()
                        .dfa_size_limit(Some(limit))
                        .determinize_size_limit(Some(128 * 1024)),
                )
                .build(&pattern)
            else {
                continue;
            };
            let used = table.memory_usage();
            if used > limit {
                continue;
            }
            self.bytes += used;
            entries.insert(source, Arc::new(table));
        }
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut super::super::Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::RegexDfaMatch.name(),
        move |mut caller: Caller<'_, T>,
              input: GuestArray,
              source: GuestArray,
              release: i32|
              -> Result<i32> {
            let n = source.len(&caller)? as usize;
            if n > MAX_LEN {
                return Ok(-1);
            }
            let mut key = [0; MAX_LEN];
            source.copy_i16_range_to_slice(&mut caller, 0, &mut key[..n])?;
            let Some(table) = runtime(caller.data_mut())
                .regex_tables
                .by_release
                .get(&release)
                .and_then(|map| map.get(&key[..n]))
                .cloned()
            else {
                return Ok(-1);
            };
            let Ok(mut state) = table.start_state_forward(&Input::new(b"")) else {
                return Ok(-1);
            };
            let len = input.len(&caller)? as usize;
            let mut buffer = [0; 512];
            for offset in (0..len).step_by(buffer.len()) {
                let size = buffer.len().min(len - offset);
                input.copy_i16_range_to_slice(&mut caller, offset as u32, &mut buffer[..size])?;
                for &unit in &buffer[..size] {
                    if unit >= 128 {
                        return Ok(0);
                    }
                    state = table.next_state(state, unit as u8);
                    if table.is_dead_state(state) {
                        return Ok(0);
                    }
                }
            }
            Ok(i32::from(table.is_match_state(table.next_eoi_state(state))))
        },
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deployment_dfa_budget_and_java_fallback() {
        let mut candidates = abi::dfa::Candidates::default();
        let key = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        let expr = "(?:red|green|blue)/(?:ON|OFF):[0-9]+";
        assert!(candidates.add(&key(expr), 25));
        assert!(candidates.add(&key(expr), 25));
        let data = candidates.encode(25).unwrap();
        let mut tables = Tables::default();
        tables.add(&data[..data.len() - 1]);
        assert_eq!(tables.attempts, 0);
        tables.add(&data);
        tables.add(&data);
        assert_eq!(tables.attempts, 1);
        let table = &tables.by_release[&25][&key(expr)];
        println!(
            "dense DFA transition and auxiliary storage: {} B",
            tables.bytes
        );
        assert_eq!(table.memory_usage(), tables.bytes);
        assert!(table.memory_usage() <= PER_DFA);
        for (text, expected) in [
            ("red/ON:1", true),
            ("blue/OFF:005", true),
            ("green/OFF:", false),
            ("xred/ON:1", false),
            ("red/ON:1x", false),
        ] {
            let mut state = table.start_state_forward(&Input::new(b"")).unwrap();
            for b in text.bytes() {
                state = table.next_state(state, b);
            }
            assert_eq!(table.is_match_state(table.next_eoi_state(state)), expected);
        }
        let mut invalid = abi::dfa::Candidates::default();
        for text in [r"([ab]+)\1", "[a+", "(?=a)a+", "a{1000000}"] {
            assert!(!invalid.add(&key(text), 21));
            // Reject invalid hints even when they bypass candidate filtering.
            let mut raw = vec![21, text.len() as u8];
            raw.extend_from_slice(text.as_bytes());
            tables.add(&raw);
        }
        assert!(invalid.encode(21).is_none());
        assert!(tables.by_release[&21].is_empty());
        for i in 0..64 {
            let mut one = abi::dfa::Candidates::default();
            one.add(&key(&format!("[a-z]+{i}")), 21);
            tables.add(&one.encode(21).unwrap());
        }
        assert_eq!(tables.attempts, MAX_ENTRIES);
        assert!(tables.bytes <= TOTAL);
    }
}
