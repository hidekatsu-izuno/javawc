//! JMX object names preserve spelling, canonical key order and pattern semantics.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use std::collections::HashSet;

use unjw::wasm::archive_runtime::{Import, MODULE, jmx_name as abi};
use wasmtime::{Caller, ExternRef, Linker, Result, error::Context};

use crate::runtime_cli::archive::http::{GuestArray, char_array, units};

use crate::runtime_cli::archive::Handle;

const STAR: u16 = b'*' as u16;
const QUESTION: u16 = b'?' as u16;
const EQUALS: u16 = b'=' as u16;
const COLON: u16 = b':' as u16;
const COMMA: u16 = b',' as u16;
const QUOTE: u16 = b'"' as u16;
const BACKSLASH: u16 = b'\\' as u16;
const LF: u16 = b'\n' as u16;
const N: u16 = b'n' as u16;

struct Property {
    key: Vec<u16>,
    value: Vec<u16>,
    pattern: bool,
}

pub(super) struct Name {
    domain: Vec<u16>,
    members: Vec<Property>,
    domain_pattern: bool,
    list_pattern: bool,
    value_pattern: bool,
    canonical_keys: Vec<u16>,
    pub(super) canonical: Vec<u16>,
}

impl Name {
    pub(super) fn parse(input: &[u16]) -> Option<Self> {
        if input.is_empty() {
            return Self::of(vec![STAR], Vec::new(), true);
        }
        let colon = input.iter().position(|&unit| unit == COLON)?;
        let domain = input[..colon].to_vec();
        let mut remaining = &input[colon + 1..];
        let mut properties = Vec::new();
        let mut list_pattern = false;
        while !remaining.is_empty() {
            if remaining[0] == STAR {
                if list_pattern {
                    return None;
                }
                list_pattern = true;
                remaining = &remaining[1..];
            } else {
                let equals = remaining.iter().position(|&unit| unit == EQUALS)?;
                let key = &remaining[..equals];
                remaining = &remaining[equals + 1..];
                let (length, _) = value_end(remaining)?;
                properties.push((key.to_vec(), remaining[..length].to_vec()));
                remaining = &remaining[length..];
            }
            if !remaining.is_empty() {
                if remaining[0] != COMMA || remaining.len() == 1 {
                    return None;
                }
                remaining = &remaining[1..];
            }
        }
        Self::of(domain, properties, list_pattern)
    }

    fn of(
        domain: Vec<u16>,
        properties: Vec<(Vec<u16>, Vec<u16>)>,
        list_pattern: bool,
    ) -> Option<Self> {
        if domain.iter().any(|&unit| matches!(unit, COLON | LF))
            || properties.is_empty() && !list_pattern
        {
            return None;
        }
        let domain_pattern = domain.iter().any(|&unit| matches!(unit, STAR | QUESTION));
        let mut keys = HashSet::new();
        let mut members = Vec::with_capacity(properties.len());
        let mut value_pattern = false;
        for (key, value) in properties {
            if key.is_empty()
                || key
                    .iter()
                    .any(|&unit| matches!(unit, STAR | QUESTION | COMMA | COLON | LF | EQUALS))
                || !keys.insert(key.clone())
            {
                return None;
            }
            let (length, pattern) = value_end(&value)?;
            if length != value.len() {
                return None;
            }
            value_pattern |= pattern;
            members.push(Property {
                key,
                value,
                pattern,
            });
        }
        let mut sorted: Vec<_> = members.iter().collect();
        sorted.sort_unstable_by(|left, right| left.key.cmp(&right.key));
        let canonical_keys = property_list(sorted);
        let canonical = name_text(&domain, &canonical_keys, list_pattern);
        Some(Self {
            domain,
            members,
            domain_pattern,
            list_pattern,
            value_pattern,
            canonical_keys,
            canonical,
        })
    }

    fn property(&self, key: &[u16]) -> Option<&[u16]> {
        self.members
            .iter()
            .find(|member| member.key == key)
            .map(|member| member.value.as_slice())
    }

    pub(super) fn matches(&self, name: &Self) -> bool {
        if name.domain_pattern || name.list_pattern || name.value_pattern {
            return false;
        }
        if self.domain_pattern {
            if !wildcard(&self.domain, &name.domain) {
                return false;
            }
        } else if self.domain != name.domain {
            return false;
        }
        (self.list_pattern || self.members.len() == name.members.len())
            && self.members.iter().all(|member| {
                name.property(&member.key).is_some_and(|value| {
                    if member.pattern {
                        wildcard(&member.value, value)
                    } else {
                        member.value == value
                    }
                })
            })
    }
}

fn property_list<'a>(properties: impl IntoIterator<Item = &'a Property>) -> Vec<u16> {
    let mut result = Vec::new();
    for property in properties {
        if !result.is_empty() {
            result.push(COMMA);
        }
        result.extend(&property.key);
        result.push(EQUALS);
        result.extend(&property.value);
    }
    result
}

fn name_text(domain: &[u16], keys: &[u16], pattern: bool) -> Vec<u16> {
    let mut result = domain.to_vec();
    result.push(COLON);
    result.extend(keys);
    if pattern {
        if !keys.is_empty() {
            result.push(COMMA);
        }
        result.push(STAR);
    }
    result
}

fn value_end(value: &[u16]) -> Option<(usize, bool)> {
    let mut pattern = false;
    if value.first() == Some(&QUOTE) {
        let mut characters = value.iter().copied().enumerate().skip(1);
        while let Some((index, unit)) = characters.next() {
            match unit {
                QUOTE => return Some((index + 1, pattern)),
                BACKSLASH => match characters.next()?.1 {
                    BACKSLASH | QUOTE | STAR | QUESTION | N => {}
                    _ => return None,
                },
                LF => return None,
                STAR | QUESTION => pattern = true,
                _ => {}
            }
        }
        return None;
    }
    for (index, &unit) in value.iter().enumerate() {
        match unit {
            COMMA => return Some((index, pattern)),
            COLON | EQUALS | QUOTE | LF => return None,
            STAR | QUESTION => pattern = true,
            _ => {}
        }
    }
    Some((value.len(), pattern))
}

fn wildcard(pattern: &[u16], value: &[u16]) -> bool {
    let (mut part, mut unit) = (0, 0);
    let mut fallback = None;
    while unit < value.len() {
        match pattern.get(part) {
            Some(&STAR) => {
                part += 1;
                fallback = Some((part, unit));
            }
            Some(&expected) if expected == QUESTION || expected == value[unit] => {
                part += 1;
                unit += 1;
            }
            _ => match fallback {
                Some((next, start)) => {
                    unit = start + 1;
                    part = next;
                    fallback = Some((next, unit));
                }
                None => return false,
            },
        }
    }
    pattern[part..].iter().all(|&pending| pending == STAR)
}

fn quote(input: &[u16]) -> Vec<u16> {
    let mut result = vec![QUOTE];
    for &unit in input {
        if matches!(unit, LF | QUOTE | BACKSLASH | STAR | QUESTION) {
            result.push(BACKSLASH);
        }
        result.push(if unit == LF { N } else { unit });
    }
    result.push(QUOTE);
    result
}

fn unquote(input: &[u16]) -> Option<Vec<u16>> {
    let body = input.strip_prefix(&[QUOTE])?.strip_suffix(&[QUOTE])?;
    let mut input = body.iter().copied();
    let mut result = Vec::new();
    while let Some(unit) = input.next() {
        result.push(match unit {
            BACKSLASH => match input.next()? {
                N => LF,
                escaped @ (QUOTE | BACKSLASH | STAR | QUESTION) => escaped,
                _ => return None,
            },
            LF | QUOTE | STAR | QUESTION => return None,
            _ => unit,
        });
    }
    Some(result)
}

fn compare(left: &[u16], right: &[u16]) -> i32 {
    left.iter()
        .zip(right)
        .find_map(|(&left, &right)| (left != right).then(|| i32::from(left) - i32::from(right)))
        .unwrap_or_else(|| left.len() as i32 - right.len() as i32)
}

fn state<'a, T>(caller: &'a Caller<'_, T>, state: &'a Handle) -> Result<&'a Name> {
    state
        .data(caller)?
        .context("missing JMX ObjectName state")?
        .downcast_ref::<Name>()
        .context("invalid JMX ObjectName state")
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::JmxNameParse.name(),
        |mut caller: Caller<'_, T>, text: GuestArray, properties: Option<GuestArray>| {
            let text = units(&mut caller, &text)?;
            let name = if let Some(properties) = properties {
                let mut pairs = Vec::new();
                let len = properties.len(&caller)?;
                for index in (0..len).step_by(2) {
                    let mut read = |index| -> Result<Vec<u16>> {
                        let chars = properties
                            .get(&mut caller, index)?
                            .anyref()
                            .flatten()
                            .context("missing JMX name property text")?
                            .rooted_array(&mut caller)?
                            .context("invalid JMX name property text")?;
                        units(&mut caller, &chars)
                    };
                    pairs.push((read(index)?, read(index + 1)?));
                }
                Name::of(text, pairs, false)
            } else {
                Name::parse(&text)
            };
            name.map(|name| ExternRef::new(&mut caller, name))
                .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JmxNameText.name(),
        |mut caller: Caller<'_, T>,
         handle: Option<Handle>,
         operation: i32,
         argument: Option<GuestArray>,
         index: i32,
         template: GuestArray| {
            let argument = argument
                .map(|value| units(&mut caller, &value))
                .transpose()?;
            let key = argument.as_deref();
            let data = match operation {
                abi::QUOTE => Some(quote(key.context("missing JMX quote input")?)),
                abi::UNQUOTE => unquote(key.context("missing JMX unquote input")?),
                _ => {
                    let handle = handle.context("missing JMX name")?;
                    let name = state(&caller, &handle)?;
                    match operation {
                        abi::CANONICAL => Some(name.canonical.clone()),
                        abi::DOMAIN => Some(name.domain.clone()),
                        abi::KEYS => Some(property_list(&name.members)),
                        abi::CANONICAL_KEYS => Some(name.canonical_keys.clone()),
                        abi::TEXT => Some(name_text(
                            &name.domain,
                            &property_list(&name.members),
                            name.list_pattern,
                        )),
                        abi::PROPERTY => {
                            key.and_then(|key| name.property(key)).map(<[u16]>::to_vec)
                        }
                        abi::KEY => Some(
                            name.members
                                .get(index as usize)
                                .context("invalid JMX name index")?
                                .key
                                .clone(),
                        ),
                        abi::VALUE => Some(
                            name.members
                                .get(index as usize)
                                .context("invalid JMX name index")?
                                .value
                                .clone(),
                        ),
                        _ => None,
                    }
                }
            };
            data.map(|data| char_array(&mut caller, &template, data))
                .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JmxNameInt.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         operation: i32,
         peer: Option<Handle>,
         key: Option<GuestArray>| {
            let key = key.map(|key| units(&mut caller, &key)).transpose()?;
            let name = state(&caller, &handle)?;
            let result = match operation {
                abi::FLAGS => {
                    i32::from(name.domain_pattern) * abi::DOMAIN_PATTERN
                        | i32::from(name.list_pattern) * abi::LIST_PATTERN
                        | i32::from(name.value_pattern) * abi::VALUE_PATTERN
                }
                abi::MEMBER_PATTERN => name
                    .members
                    .iter()
                    .find(|member| Some(&member.key) == key.as_ref())
                    .map_or(-1, |member| i32::from(member.pattern)),
                abi::SIZE => i32::try_from(name.members.len())?,
                abi::HASH => name.canonical.iter().fold(0i32, |hash, &part| {
                    hash.wrapping_mul(31).wrapping_add(i32::from(part))
                }),
                abi::EQUALS | abi::COMPARE | abi::APPLY => {
                    let peer = peer.context("missing second JMX ObjectName")?;
                    let peer = state(&caller, &peer)?;
                    match operation {
                        abi::EQUALS => i32::from(name.canonical == peer.canonical),
                        abi::COMPARE => {
                            const TYPE: &[u16] = &[116, 121, 112, 101];
                            [
                                compare(&name.domain, &peer.domain),
                                compare(
                                    name.property(TYPE).unwrap_or_default(),
                                    peer.property(TYPE).unwrap_or_default(),
                                ),
                                compare(&name.canonical, &peer.canonical),
                            ]
                            .into_iter()
                            .find(|&value| value != 0)
                            .unwrap_or(0)
                        }
                        _ => i32::from(name.matches(peer)),
                    }
                }
                _ => 0,
            };
            Ok(result)
        },
    )?;
    Ok(())
}
