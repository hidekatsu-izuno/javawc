//! ZoneId aliases and the built-in short time-zone map.

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::collections;

use super::*;

const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const HASH_MAP: Builtin = Builtin::Collections(collections::Class::HashMap);
const SHORT_IDS: [(&str, &str); 25] = [
    ("ACT", "Australia/Darwin"),
    ("AET", "Australia/Sydney"),
    ("AGT", "America/Argentina/Buenos_Aires"),
    ("ART", "Africa/Cairo"),
    ("AST", "America/Anchorage"),
    ("BET", "America/Sao_Paulo"),
    ("BST", "Asia/Dhaka"),
    ("CAT", "Africa/Harare"),
    ("CNT", "America/St_Johns"),
    ("CST", "America/Chicago"),
    ("CTT", "Asia/Shanghai"),
    ("EAT", "Africa/Addis_Ababa"),
    ("ECT", "Europe/Paris"),
    ("IET", "America/Indiana/Indianapolis"),
    ("IST", "Asia/Kolkata"),
    ("JST", "Asia/Tokyo"),
    ("MIT", "Pacific/Apia"),
    ("NET", "Asia/Yerevan"),
    ("NST", "Pacific/Auckland"),
    ("PLT", "Asia/Karachi"),
    ("PNT", "America/Phoenix"),
    ("PRT", "America/Puerto_Rico"),
    ("PST", "America/Los_Angeles"),
    ("SST", "Pacific/Guadalcanal"),
    ("VST", "Asia/Ho_Chi_Minh"),
];

pub(super) fn constant<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let release = linker.classes.target_release();
    let north_american = if release >= 24 {
        [
            ("EST", "America/Panama"),
            ("MST", "America/Phoenix"),
            ("HST", "Pacific/Honolulu"),
        ]
    } else {
        [("EST", "-05:00"), ("MST", "-07:00"), ("HST", "-10:00")]
    };
    let aliases = SHORT_IDS.into_iter().chain(north_american);
    if release >= 9 {
        let entry = linker.call(
            class,
            &MethodRef {
                class: MAP.name().into(),
                name: "entry".into(),
                descriptor: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map$Entry;".into(),
            },
            true,
        )?;
        let of_entries = linker.call(
            class,
            &MethodRef {
                class: MAP.name().into(),
                name: "ofEntries".into(),
                descriptor: "([Ljava/util/Map$Entry;)Ljava/util/Map;".into(),
            },
            true,
        )?;
        for (key, value) in aliases {
            code.extend([
                W::Call(concat::word(key, linker)),
                W::Call(concat::word(value, linker)),
                W::Call(entry),
            ]);
        }
        code.extend([
            W::ArrayNewFixed {
                array_type_index: linker.classes.load("[Ljava/util/Map$Entry;")?,
                array_size: (SHORT_IDS.len() + north_american.len()) as u32,
            },
            W::Call(of_entries),
        ]);
    } else {
        let map = linker.builtin_instance(HASH_MAP);
        let init = linker
            .construct(
                class,
                &MethodRef {
                    class: HASH_MAP.name().into(),
                    name: "<init>".into(),
                    descriptor: "()V".into(),
                },
                map,
                map,
            )?
            .expect("HashMap constructor");
        let put = virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?;
        let immutable = linker.call(
            class,
            &MethodRef {
                class: "java/util/Collections".into(),
                name: "unmodifiableMap".into(),
                descriptor: "(Ljava/util/Map;)Ljava/util/Map;".into(),
            },
            false,
        )?;
        code.extend([W::StructNewDefault(map), W::LocalTee(0), W::Call(init)]);
        for (key, value) in aliases {
            code.extend([
                W::LocalGet(0),
                W::Call(concat::word(key, linker)),
                W::Call(concat::word(value, linker)),
                W::Call(put),
                W::Drop,
            ]);
        }
        code.extend([W::LocalGet(0), W::Call(immutable)]);
    }
    Ok(())
}

pub(super) fn resolve<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    require_nonnull(0, "zoneId", linker, code);
    require_nonnull(1, "aliasMap", linker, code);
    let lookup = virtual_call(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", linker)?;
    let string = linker.runtime_string();
    let of = linker.call(
        class,
        &MethodRef {
            class: ZoneId.name().into(),
            name: "of".into(),
            descriptor: "(Ljava/lang/String;)Ljava/time/ZoneId;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(lookup),
        W::LocalSet(2),
    ]);
    code.push(W::LocalGet(2));
    linker.checked_cast(string, 2, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::Else,
        W::LocalGet(2),
        W::End,
        W::Call(of),
    ]);
    Ok(())
}
