/*
 * Copyright (c) 1997, 2025, Oracle and/or its affiliates. All rights reserved.
 * Copyright (c) 1996, 2023, Oracle and/or its affiliates. All rights reserved.
 * SPDX-License-Identifier: GPL-2.0-only WITH Classpath-exception-2.0
 *
 * (C) Copyright Taligent, Inc. 1996, 1997 - All Rights Reserved
 * (C) Copyright IBM Corp. 1996-1998 - All Rights Reserved
 *
 * The original version of this source code and documentation is copyrighted
 * and owned by Taligent, Inc., a wholly-owned subsidiary of IBM. These
 * materials are provided under terms of a License Agreement between Taligent
 * and Sun. This technology is protected by multiple US and International
 * patents. This notice and attribution to Taligent may not be removed.
 * Taligent is a registered trademark of Taligent, Inc.
 */

//! Locale-backed Java collation adapted from OpenJDK's RuleBasedCollator and
//! CollationElementIterator.

mod data;

use std::{borrow::Cow, cmp::Ordering};

use icu_normalizer::DecomposingNormalizerBorrowed as Normalizer;
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, Linker, Result, Rooted, StructRef, Val, error::Context,
};

use self::data::{CONTRACTION, EXPANSION, Table, UNMAPPED};
use super::{
    http::{GuestArray, char_array, units},
    locale,
};

type Object = Rooted<StructRef>;
const UNMAPPED_WEIGHT: u32 = 0x7fff_0000;
const PRIMARY: i32 = 0;
const SECONDARY: i32 = 1;
const TERTIARY: i32 = 2;
const IDENTICAL: i32 = 3;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::CollatorProfile.name(),
        |mut caller: Caller<'_, T>, locale: Object, release: i32| {
            let parts = locale::decimal_locale(&mut caller, &locale)?;
            let profile = data::for_release(release)?.profile(&parts);
            Ok((profile.table, profile.strength, profile.decomposition))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CollatorCompare.name(),
        |mut caller: Caller<'_, T>,
         left: GuestArray,
         right: GuestArray,
         id: i32,
         strength: i32,
         decomposition: i32,
         release: i32| {
            let left = units(&mut caller, &left)?;
            let right = units(&mut caller, &right)?;
            let table = table(id, release)?;
            Ok(compare(table, &left, &right, strength, decomposition))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CollatorRules.name(),
        |mut caller: Caller<'_, T>, template: GuestArray, id: i32, release: i32| {
            char_array(
                &mut caller,
                &template,
                table(id, release)?.rules.iter().copied(),
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CollatorHash.name(),
        |id: i32, release: i32| {
            Ok(table(id, release)?.rules.iter().fold(0i32, |hash, &unit| {
                hash.wrapping_mul(31).wrapping_add(i32::from(unit))
            }))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CollationKey.name(),
        |mut caller: Caller<'_, T>,
         source: GuestArray,
         id: i32,
         strength: i32,
         decomposition: i32,
         release: i32| {
            let text = units(&mut caller, &source)?;
            let key = key(table(id, release)?, &text, strength, decomposition);
            char_array(&mut caller, &source, key)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CollationKeyBytes.name(),
        |mut caller: Caller<'_, T>, key: GuestArray, template: GuestArray| {
            let values: Vec<_> = units(&mut caller, &key)?
                .into_iter()
                .flat_map(u16::to_be_bytes)
                .map(|byte| Val::I32(i32::from(byte)))
                .collect();
            let ty = template.ty(&caller)?;
            let allocator = ArrayRefPre::new(&mut caller, ty);
            ArrayRef::new_fixed(&mut caller, &allocator, &values)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CollatorLocales.name(),
        |caller: Caller<'_, T>,
         locale: Object,
         string: Object,
         chars: GuestArray,
         array: GuestArray,
         release: i32| {
            let data = data::for_release(release)?;
            let locales = data
                .profiles
                .iter()
                .filter(|(_, profile)| profile.available)
                .map(|(name, _)| name.splitn(4, '_'));
            locale::locale_array(caller, locale, string, chars, array, locales)
        },
    )?;
    Ok(())
}

fn table(id: i32, release: i32) -> Result<&'static Table> {
    data::for_release(release)?
        .tables
        .get(id as usize)
        .context("unknown collation table")
}

fn normalize(text: &[u16], mode: i32) -> Cow<'_, [u16]> {
    let normalizer = match mode {
        1 => Normalizer::new_nfd(),
        2 => Normalizer::new_nfkd(),
        _ => return Cow::Borrowed(text),
    };
    if text.iter().all(|&unit| unit < 128) {
        return Cow::Borrowed(text);
    }
    let append = |output: &mut Vec<u16>, text: &[u16]| {
        let characters = char::decode_utf16(text.iter().copied())
            .map(|value| value.expect("normalizing an intact UTF-16 span"));
        for ch in normalizer.normalize_iter(characters) {
            output.extend_from_slice(ch.encode_utf16(&mut [0; 2]));
        }
    };
    let mut index = 0;
    let mut start = 0;
    let mut preserved = Vec::new();
    while index < text.len() {
        let (code_point, width) = character(&text[index..]);
        if (0xd800..=0xdfff).contains(&code_point) {
            append(&mut preserved, &text[start..index]);
            preserved.push(text[index]);
            start = index + 1;
        }
        index += width;
    }
    append(&mut preserved, &text[start..]);
    Cow::Owned(preserved)
}

fn character(text: &[u16]) -> (u32, usize) {
    let first = u32::from(text[0]);
    if (0xd800..=0xdbff).contains(&first)
        && let Some(second @ 0xdc00..=0xdfff) = text.get(1).copied().map(u32::from)
    {
        return (0x10000 + ((first - 0xd800) << 10) + second - 0xdc00, 2);
    }
    (first, 1)
}

fn weight(table: &Table, text: &[u16], code_point: u32, width: usize) -> (u32, usize) {
    let weight = table.weight(code_point);
    if (CONTRACTION..UNMAPPED).contains(&weight) {
        let candidates = &table.contractions[(weight - CONTRACTION) as usize];
        // For equal-length candidates OpenJDK uses the last matching entry.
        return candidates
            .iter()
            .skip(1)
            .filter(|candidate| candidate.text.len() > 1 && text.starts_with(&candidate.text))
            .max_by_key(|candidate| candidate.text.len())
            .map_or((candidates[0].weight, width), |candidate| {
                (candidate.weight, candidate.text.len())
            });
    }
    (weight, width)
}

fn append_weight(table: &Table, text: &[u16], weight: u32, mask: u32, result: &mut Vec<u32>) {
    match weight {
        UNMAPPED => {
            result.push(UNMAPPED_WEIGHT);
            result.extend(text.iter().map(|&unit| u32::from(unit) << 16));
        }
        EXPANSION..CONTRACTION => {
            let expansion = &table.expansions[(weight - EXPANSION) as usize];
            result.extend(expansion.iter().map(|entry| entry & mask));
        }
        _ => result.push(weight & mask),
    }
}

fn elements(table: &Table, mut text: &[u16], strength: i32) -> Vec<u32> {
    let mask = match strength {
        PRIMARY => 0xffff_0000,
        SECONDARY => 0xffff_ff00,
        _ => u32::MAX,
    };
    let mut result = Vec::with_capacity(text.len());
    while !text.is_empty() {
        let (code_point, width) = character(text);
        let (order, length) = weight(table, text, code_point, width);
        let (prefix, mut rest) = text.split_at(length);
        if table.reorder && order != UNMAPPED && !rest.is_empty() {
            let (next, width) = character(rest);
            if matches!(
                (code_point, next),
                (0x0e40..=0x0e44, 0x0e01..=0x0e2e) | (0x0ec0..=0x0ec4, 0x0e81..=0x0eae)
            ) {
                let (primary, length) = weight(table, rest, next, width);
                let (consonant, remaining) = rest.split_at(length);
                append_weight(table, consonant, primary, mask, &mut result);
                rest = remaining;
            }
        }
        append_weight(table, prefix, order, mask, &mut result);
        text = rest;
    }
    result
}

fn primary(order: u32) -> u16 {
    (order >> 16) as u16
}

fn secondary(order: u32) -> u16 {
    ((order >> 8) & 0xff) as u16
}

fn tertiary(order: u32) -> u16 {
    (order & 0xff) as u16
}

fn sign(order: Ordering) -> i32 {
    match order {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

// This follows RuleBasedCollator.compare. Ignorable elements have to be
// aligned before inspecting secondary and tertiary weights.
fn compare(table: &Table, left: &[u16], right: &[u16], strength: i32, mode: i32) -> i32 {
    if left == right {
        return 0;
    }
    let left = normalize(left, mode);
    let right = normalize(right, mode);
    let left_orders = elements(table, &left, strength);
    let right_orders = elements(table, &right, strength);
    let mut a = 0;
    let mut b = 0;
    let mut result = 0;
    let mut check_secondary = strength >= SECONDARY;
    let mut check_tertiary = strength >= TERTIARY;
    while let (Some(&x), Some(&y)) = (left_orders.get(a), right_orders.get(b)) {
        let px = primary(x);
        let py = primary(y);
        if x == y {
            if table.french && px != 0 && !check_secondary {
                check_secondary = strength >= SECONDARY;
                check_tertiary = false;
            }
        } else if px != py {
            match (x, y, px, py) {
                (0, _, _, _) => a += 1,
                (_, 0, _, _) => b += 1,
                (_, _, 0, _) => {
                    if check_secondary {
                        result = 1;
                        check_secondary = false;
                    }
                    a += 1;
                }
                (_, _, _, 0) => {
                    if check_secondary {
                        result = -1;
                        check_secondary = false;
                    }
                    b += 1;
                }
                _ => return sign(px.cmp(&py)),
            }
            continue;
        } else if check_secondary {
            let secondary_result = secondary(x).cmp(&secondary(y));
            if secondary_result != Ordering::Equal {
                result = sign(secondary_result);
                check_secondary = false;
            } else if check_tertiary {
                let tertiary_result = tertiary(x).cmp(&tertiary(y));
                if tertiary_result != Ordering::Equal {
                    result = sign(tertiary_result);
                    check_tertiary = false;
                }
            }
        }
        a += 1;
        b += 1;
    }
    let (remaining, difference) = if a < left_orders.len() {
        (&left_orders[a..], 1)
    } else {
        (&right_orders[b..], -1)
    };
    for &order in remaining {
        if primary(order) != 0 {
            return difference;
        }
        if check_secondary && secondary(order) != 0 {
            result = difference;
            check_secondary = false;
        }
    }
    if result == 0 && strength == IDENTICAL {
        utf16_compare(&left, &right)
    } else {
        result
    }
}

fn utf16_compare(left: &[u16], right: &[u16]) -> i32 {
    left.iter()
        .zip(right)
        .find_map(|(&a, &b)| (a != b).then_some(i32::from(a) - i32::from(b)))
        .unwrap_or_else(|| left.len() as i32 - right.len() as i32)
}

fn key(table: &Table, text: &[u16], strength: i32, mode: i32) -> Vec<u16> {
    let text = normalize(text, mode);
    let mut primaries = Vec::with_capacity(text.len());
    let mut secondaries = Vec::new();
    let mut tertiaries = Vec::new();
    let mut last_secondary = 0;
    for order in elements(table, &text, strength) {
        let (primary, secondary, tertiary) = (primary(order), secondary(order), tertiary(order));
        if primary != 0 {
            primaries.push(primary.wrapping_add(1));
            if strength >= SECONDARY {
                if table.french {
                    secondaries[last_secondary..].reverse();
                }
                secondaries.push(secondary + 1);
                last_secondary = secondaries.len();
            }
            if strength >= TERTIARY {
                tertiaries.push(tertiary + 1);
            }
        } else {
            if strength >= SECONDARY && secondary != 0 {
                secondaries.push(secondary + table.max_secondary + 1);
            }
            if strength >= TERTIARY && tertiary != 0 {
                tertiaries.push(tertiary + table.max_tertiary + 1);
            }
        }
    }
    if table.french {
        secondaries[last_secondary..].reverse();
        secondaries.reverse();
    }
    primaries.push(0);
    primaries.extend(secondaries);
    primaries.push(0);
    primaries.extend(tertiaries);
    if strength == IDENTICAL {
        primaries.push(0);
        primaries.extend_from_slice(&text);
    }
    primaries
}
