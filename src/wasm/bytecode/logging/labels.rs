//! Localized names from the corresponding OpenJDK logging resources.

use super::super::{collections::Class, documents::virtual_call};
use super::*;
use crate::java::classfile::MethodRef;

const LABELS: &str = include_str!("../../../runtime_data/logging-levels.tsv");
const RESOURCE: u32 = 1;
const LOCALE: u32 = 2;
const LANGUAGE: u32 = 3;
const COUNTRY: u32 = 4;
const SCRIPT: u32 = 5;
const ERROR: u32 = 6;

pub(super) fn localized<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend(get(class, 0, BUNDLE));
    code.extend([W::LocalTee(RESOURCE), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(get(class, 0, NAME));
    code.extend([W::Return, W::End]);

    equals(RESOURCE, DEFAULT_BUNDLE, linker, code);
    code.push(W::If(BlockType::Empty));
    stock(class, linker, code)?;
    code.extend(get(class, 0, NAME));
    code.extend([W::Return, W::End]);

    let string = virtual_call(
        Builtin::Collections(Class::ResourceBundle),
        "getString",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    exceptions::open_catch(code);
    code.extend([W::LocalGet(RESOURCE), W::Call(linker.archive_bundle())]);
    code.extend(get(class, 0, NAME));
    code.extend([W::Call(string), W::Return]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(ERROR),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::Exception))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ERROR),
        W::Throw(TAG),
        W::End,
    ]);
    code.extend(get(class, 0, NAME));
    Ok(vec![PAYLOAD; 6])
}

fn stock<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let locale = Builtin::Collections(Class::Locale);
    let default = MethodRef {
        class: locale.name().into(),
        name: "getDefault".into(),
        descriptor: "()Ljava/util/Locale;".into(),
    };
    code.extend([
        W::Call(linker.call(class, &default, false)?),
        W::LocalSet(LOCALE),
    ]);
    for (name, local) in [
        ("getLanguage", LANGUAGE),
        ("getCountry", COUNTRY),
        ("getScript", SCRIPT),
    ] {
        code.extend([
            W::LocalGet(LOCALE),
            W::Call(virtual_call(locale, name, STRING, linker)?),
            W::LocalSet(local),
        ]);
    }

    let release = linker.classes.target_release().to_string();
    for row in LABELS.lines().rev() {
        let mut fields = row.split('\t');
        if fields.next() != Some(release.as_str()) {
            continue;
        }
        let tag = fields.next().expect("bundled logging locale");
        let mut components = tag.split('-');
        let language = components.next().unwrap();
        equals(LANGUAGE, language, linker, code);
        if let Some(region_or_script) = components.next() {
            if region_or_script.len() == 4 {
                equals(SCRIPT, region_or_script, linker, code);
                code.push(W::I32And);
                if let Some(region) = components.next() {
                    equals(COUNTRY, region, linker, code);
                    code.push(W::I32And);
                }
            } else {
                equals(COUNTRY, region_or_script, linker, code);
                code.push(W::I32And);
                if language == "zh" {
                    equals(SCRIPT, "", linker, code);
                    code.push(W::I32And);
                }
            }
        }
        code.push(W::If(BlockType::Empty));
        for (source, translated) in CONSTANTS.iter().zip(fields) {
            code.extend(get(class, 0, NAME));
            code.extend([
                W::Call(concat::word(source, linker)),
                W::Call(linker.string_equals()),
                W::If(BlockType::Empty),
                W::Call(concat::word(translated, linker)),
                W::Return,
                W::End,
            ]);
        }
        code.push(W::End);
    }
    Ok(())
}

fn equals<R: Read + Seek>(
    local: u32,
    text: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(local),
        W::Call(concat::word(text, linker)),
        W::Call(linker.string_equals()),
    ]);
}
