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

//! Guest bindings for the shared Java collation implementation.

use crate::runtime_cli::http_io::GuestBytes;
use javawc::java::{
    JavaVersion,
    collation::{self, Data, Table, compare, key},
};
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, Linker, Result, Rooted, StructRef, Val, error::Context,
};

use super::{
    http::{GuestArray, char_array, units},
    locale,
};

type Object = Rooted<StructRef>;
pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::DirectoryListing.name(),
        |mut caller: Caller<'_, T>, array: GuestArray, locale: Object, release: i32| {
            // Each open gets a private copy of the embedded directory. Reuse
            // that array since a newline takes the same space as a NUL.
            let bytes = GuestBytes::new(&caller, &array, 0, array.len(&caller)? as i32)?;
            let mut buffer = vec![0; bytes.len()];
            bytes.copy_to(&mut caller, 0, &mut buffer)?;
            let mut names: Vec<_> = std::str::from_utf8(&buffer)?
                .split_terminator('\0')
                .collect();
            if names.len() > 1 {
                let parts = locale::decimal_locale(&mut caller, &locale)?;
                let data = data(release)?;
                let profile = data.profile(&parts);
                let table = &data.tables[profile.table as usize];
                names.sort_by_cached_key(|name| {
                    let text: Vec<_> = name.encode_utf16().collect();
                    key(table, &text, profile.strength, profile.decomposition)
                });
            }
            let mut output = Vec::with_capacity(buffer.len());
            for name in names {
                output.extend_from_slice(name.as_bytes());
                output.push(b'\n');
            }
            bytes.copy_from(&mut caller, 0, &output)?;
            Ok(array)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CollatorProfile.name(),
        |mut caller: Caller<'_, T>, locale: Object, release: i32| {
            let parts = locale::decimal_locale(&mut caller, &locale)?;
            let profile = data(release)?.profile(&parts);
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
            let data = data(release)?;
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
    data(release)?
        .tables
        .get(id as usize)
        .context("unknown collation table")
}

fn data(release: i32) -> Result<&'static Data> {
    let version = match release {
        8 => JavaVersion::Java8,
        11 => JavaVersion::Java11,
        17 => JavaVersion::Java17,
        21 => JavaVersion::Java21,
        25 => JavaVersion::Java25,
        _ => wasmtime::bail!("collation for unsupported Java release {release}"),
    };
    Ok(collation::for_release(version))
}
