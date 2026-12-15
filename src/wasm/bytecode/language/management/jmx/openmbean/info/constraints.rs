//! Common constraints on attributes and operation parameters. The first five
//! fields after the respective superclass have the same order in both types.
use super::*;
use crate::wasm::bytecode::{collections::Class as Coll, sam::COMPARABLE};
mod build;
pub(super) use build::resolve;
mod check;
pub(super) mod convert;
const API: Builtin = builtin(OpenMBeanParameterInfo);
const ATTR: Builtin = builtin(OpenMBeanAttributeInfo);
const TYPE: Builtin = builtin(OpenType);
const SET: Builtin = Builtin::Collections(Coll::Set);
const HASH_SET: Builtin = Builtin::Collections(Coll::HashSet);
const ITER: Builtin = Builtin::Collections(Coll::Iterator);
const CMP: Builtin = Builtin::Sam(COMPARABLE);
const INVALID: Builtin = Builtin::IllegalArgumentException;
const ERROR: Builtin = builtin(OpenDataException);
const DEFAULT: u32 = 10;
const LEGAL: u32 = 11;
const MIN: u32 = 12;
const MAX: u32 = 13;
const DESC: u32 = 14;
const TEMP: u32 = 15;
const CURSOR: u32 = 16;
const ITEM: u32 = 17;
const CAUSE: u32 = 18;
const OBJECT: &str = "()Ljava/lang/Object;";
const PROPS: [(&str, &str, &str, &str); 4] = [
    ("defaultValue", "getDefaultValue", "hasDefaultValue", OBJECT),
    (
        "minValue",
        "getMinValue",
        "hasMinValue",
        "()Ljava/lang/Comparable;",
    ),
    (
        "maxValue",
        "getMaxValue",
        "hasMaxValue",
        "()Ljava/lang/Comparable;",
    ),
    (
        "legalValues",
        "getLegalValues",
        "hasLegalValues",
        "()Ljava/util/Set;",
    ),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Form {
    Plain,
    Descriptor,
    Default,
    Legal,
    Range,
}
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Action {
    Init(Form),
    Get(u32, bool),
    Value,
    Equal,
    Hash,
    Text,
}
fn base(attr: bool) -> u32 {
    if attr { 7 } else { 4 }
}
fn show<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<u32> {
    static_call(
        class,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        l,
    )
}
fn compare<R: Read + Seek>(l: &mut Linker<R>) -> Result<u32> {
    virtual_call(CMP, "compareTo", "(Ljava/lang/Object;)I", l)
}
fn present(local: u32, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(local), W::RefIsNull, W::I32Eqz]);
}

pub(super) fn emit<R: Read + Seek>(
    attr: bool,
    action: Action,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match action {
        Action::Init(form) => return build::emit(attr, form, class, l, c),
        Action::Get(index, has) => {
            field(class, base(attr) + index, 0, c);
            if has {
                c.extend([W::RefIsNull, W::I32Eqz]);
            }
        }
        Action::Value => {
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(API, "hasDefaultValue", "()Z", l)?),
                W::LocalGet(1),
                W::RefIsNull,
                W::I32And,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
                W::LocalGet(0),
                W::Call(virtual_call(API, "getOpenType", OPEN, l)?),
                W::LocalGet(1),
                W::Call(virtual_call(TYPE, "isValue", TEST, l)?),
            ]);
            composite::reject(c);
            for idx in [3, 1, 2] {
                let (_, get, has, desc) = PROPS[idx];
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(API, has, "()Z", l)?),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Call(virtual_call(API, get, desc, l)?),
                    W::LocalGet(1),
                ]);
                if idx == 3 {
                    c.push(W::Call(virtual_call(SET, "contains", TEST, l)?));
                } else {
                    c.extend([
                        W::Call(compare(l)?),
                        W::I32Const(0),
                        if idx == 1 { W::I32LeS } else { W::I32GeS },
                    ]);
                }
                composite::reject(c);
                c.push(W::End);
            }
            c.push(W::I32Const(1));
        }
        Action::Equal => equal(attr, l, c)?,
        Action::Text | Action::Hash => render(matches!(action, Action::Text), class, l, c)?,
    }
    Ok(vec![])
}

fn equal<R: Read + Seek>(attr: bool, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let api = l.classes.load_builtin(if attr { ATTR } else { API });
    c.push(W::LocalGet(1));
    l.type_test(api, c);
    composite::reject(c);
    if attr {
        for name in ["isReadable", "isWritable", "isIs"] {
            let get = virtual_call(ATTR, name, "()Z", l)?;
            c.extend([
                W::LocalGet(0),
                W::Call(get),
                W::LocalGet(1),
                W::Call(get),
                W::I32Eq,
            ]);
            composite::reject(c);
        }
    }
    let read = jmx(Jmx::DescriptorRead);
    let ty = l.classes.load_builtin(read);
    c.push(W::LocalGet(1));
    l.type_test(ty, c);
    composite::reject(c);
    let equals = virtual_call(Builtin::Object, "equals", TEST, l)?;
    for (owner, key, desc) in [
        (read, "getDescriptor", DESCRIPTOR),
        (API, "getName", TEXT),
        (API, "getOpenType", OPEN),
    ] {
        let get = virtual_call(owner, key, desc, l)?;
        c.extend([
            W::LocalGet(0),
            W::Call(get),
            W::LocalGet(1),
            W::Call(get),
            W::Call(equals),
        ]);
        composite::reject(c);
    }
    for (_, key, has, desc) in PROPS {
        let get = virtual_call(API, key, desc, l)?;
        let present = virtual_call(API, has, "()Z", l)?;
        c.extend([
            W::LocalGet(0),
            W::Call(present),
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(0),
            W::Call(get),
            W::LocalGet(1),
            W::Call(get),
            W::Call(equals),
            W::Else,
            W::LocalGet(1),
            W::Call(present),
            W::I32Eqz,
            W::End,
        ]);
        composite::reject(c);
    }
    c.push(W::I32Const(1));
    Ok(())
}
fn render<R: Read + Seek>(
    text: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if text {
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
        ]);
    } else {
        c.push(W::I32Const(0));
    }
    let parts = [
        ("(name=", "getName", "", TEXT),
        (",openType=", "getOpenType", "", OPEN),
    ];
    for (label, key, has, desc) in
        parts
            .into_iter()
            .chain(PROPS)
            .chain([(",descriptor=", "getDescriptor", "", DESCRIPTOR)])
    {
        let owner = if key == "getDescriptor" {
            jmx(Jmx::DescriptorRead)
        } else {
            API
        };
        let get = virtual_call(owner, key, desc, l)?;
        if text {
            let label = match label {
                "defaultValue" => ",default=".to_string(),
                _ if !has.is_empty() => format!(",{label}="),
                _ => label.to_string(),
            };
            c.extend([
                W::Call(word(&label, l)),
                W::LocalGet(0),
                W::Call(get),
                W::Call(show(class, l)?),
                W::Call(l.concatenate_strings(3)),
            ]);
        } else {
            if !has.is_empty() {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(API, has, "()Z", l)?),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
            }
            c.extend([
                W::LocalGet(0),
                W::Call(get),
                W::Call(virtual_call(Builtin::Object, "hashCode", "()I", l)?),
            ]);
            if !has.is_empty() {
                c.extend([W::Else, W::I32Const(0), W::End]);
            }
            c.push(W::I32Add);
        }
    }
    if text {
        c.extend([W::Call(word(")", l)), W::Call(l.concatenate_strings(2))]);
    }
    Ok(())
}
