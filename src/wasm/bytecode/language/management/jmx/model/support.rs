//! Mutable Model MBean descriptors. Field names are sorted case-insensitively,
//! while cloning copies the map and preserves references to the field values.
use super::*;
use crate::{
    java::classfile::{SYNCHRONIZED, VARARGS},
    wasm::bytecode::{
        boxing::Primitive,
        collections::{self, Class as Coll},
        documents::{cast, field, virtual_call},
        exceptions::{self, PAYLOAD},
        instant::static_call,
        link::NULL_REF,
    },
};
mod validation;
mod xml;
const TREE: Builtin = Builtin::Collections(Coll::TreeMap);
const THIS: Builtin = builtin(DescriptorSupport);
const SNAPSHOT: Builtin = jmx(Jmx::ImmutableDescriptor);
const TEMP: u32 = 3;
const KEY: u32 = 4;
const VALUE: u32 = 5;
const I: u32 = 6;
const POS: u32 = 7;
const NUM: u32 = 8;
const NULL: W<'static> = W::RefNull(NULL_REF);
const PAIR: &str = "([Ljava/lang/String;[Ljava/lang/Object;)V";
const STRINGS: &str = "([Ljava/lang/String;)V";
const COPY: &str = "(Ljavax/management/modelmbean/DescriptorSupport;)V";
const SET: &str = "(Ljava/lang/String;Ljava/lang/Object;)V";
const LOOKUP: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const NAMES: &str = "()[Ljava/lang/String;";
pub(super) fn flags(n: &str, d: &str) -> u16 {
    PUBLIC
        | if n == "<init>" { 0 } else { SYNCHRONIZED }
        | if d == STRINGS || n == "getFieldValues" {
            VARARGS
        } else {
            0
        }
}

fn fail<R: Read + Seek>(msg: W<'static>, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([NULL, NULL, msg, W::LocalTee(TEMP), W::I32Const(0), NULL]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::IllegalArgumentException),
        NULL,
        W::LocalGet(TEMP),
        false,
    ));
    c.extend([
        W::StructNew(l.exception(jmx(Jmx::RuntimeOperationsException))),
        W::Throw(exceptions::TAG),
    ]);
}
fn reject<R: Read + Seek>(msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    fail(W::Call(word(msg, l)), l, c);
    c.push(W::End);
}
fn missing<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(local),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        W::End,
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    n: &str,
    d: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let args = match (n, d) {
        ("<init>", "()V") => 1,
        (_, PAIR | SET) => 3,
        (_, s) if s.starts_with("()") => 1,
        _ => 2,
    };
    let mut locals = vec![PAYLOAD; (I - args) as usize];
    locals.extend([ValType::I32, ValType::I32, ValType::I64]);
    if n == "<init>" {
        if d == "(I)V" {
            c.extend([
                W::LocalGet(1),
                W::I32Const(0),
                W::I32LeS,
                W::If(BlockType::Empty),
                W::Call(word("Descriptor field limit invalid: ", l)),
                W::LocalGet(1),
                W::Call(static_call(
                    class,
                    Builtin::Wrapper(Primitive::Int),
                    "toString",
                    "(I)Ljava/lang/String;",
                    l,
                )?),
                W::Call(l.concatenate_strings(2)),
                W::LocalSet(TEMP),
            ]);
            fail(W::LocalGet(TEMP), l, c);
            c.push(W::End);
        }
        let (map, init) = collections::constructor(class, TREE, "(Ljava/util/Comparator;)V", l)?;
        let order = l.object_constant(Builtin::String, "CASE_INSENSITIVE_ORDER");
        c.extend([
            W::StructNewDefault(map),
            W::LocalTee(TEMP),
            W::Call(l.initialize(order.owner)),
            W::GlobalGet(order.index),
            W::Call(init),
            W::LocalGet(0),
            cast(class),
            W::LocalGet(TEMP),
            W::StructSet {
                struct_type_index: class,
                field_index: 0,
            },
        ]);
        if d == "(Ljava/lang/String;)V" {
            return xml::read(class, l, c);
        }
        if d == COPY {
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(TEMP),
            ]);
            field(class, 0, 1, c);
            c.extend([
                W::Call(virtual_call(TREE, "putAll", "(Ljava/util/Map;)V", l)?),
                W::End,
            ]);
        }
        if matches!(d, PAIR | STRINGS) {
            batch(n, d, class, l, c)?;
        }
        return Ok(locals);
    }
    match n {
        "getFieldValue" | "removeField" => {
            let remove = n == "removeField";
            missing(1, l, c)?;
            if remove {
                c.extend([W::If(BlockType::Empty), W::Return, W::End]);
            } else {
                reject("Fieldname requested is null", l, c);
            }
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    TREE,
                    if remove { "remove" } else { "get" },
                    LOOKUP,
                    l,
                )?),
            ]);
            if remove {
                c.push(W::Drop);
            }
        }
        "setField" => {
            missing(1, l, c)?;
            reject("Field name to be set is null or empty", l, c);
            validation::validate(class, true, l, c)?;
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(virtual_call(
                    TREE,
                    "put",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?),
                W::Drop,
            ]);
        }
        "setFields" | "getFieldValues" => batch(n, d, class, l, c)?,
        "isValid" => {
            for key in ["name", "descriptorType"] {
                field(class, 0, 0, c);
                c.extend([
                    W::Call(word(key, l)),
                    W::Call(virtual_call(TREE, "get", LOOKUP, l)?),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
            }
            // isValid checks the string representation, even for Number fields
            // whose longValue was accepted at insertion time. Reuse the two
            // reference locals in the same positions as setField's arguments.
            let iter = Builtin::Collections(Coll::Iterator);
            field(class, 0, 0, c);
            c.extend([
                W::Call(virtual_call(TREE, "keySet", "()Ljava/util/Set;", l)?),
                W::Call(virtual_call(
                    Builtin::Collections(Coll::Set),
                    "iterator",
                    "()Ljava/util/Iterator;",
                    l,
                )?),
                W::LocalSet(KEY),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(KEY),
                W::Call(virtual_call(iter, "hasNext", "()Z", l)?),
                W::I32Eqz,
                W::BrIf(1),
            ]);
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(KEY),
                W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
                W::LocalTee(1),
                W::Call(virtual_call(TREE, "get", LOOKUP, l)?),
                W::LocalTee(2),
                W::RefIsNull,
                W::BrIf(0),
                W::LocalGet(2),
                W::Call(virtual_call(
                    Builtin::Object,
                    "toString",
                    "()Ljava/lang/String;",
                    l,
                )?),
                W::LocalSet(2),
            ]);
            validation::validate(class, false, l, c)?;
            c.extend([W::Br(0), W::End, W::End, W::I32Const(1)]);
        }
        "getFieldNames" => {
            field(class, 0, 0, c);
            c.extend([
                W::Call(virtual_call(TREE, "keySet", "()Ljava/util/Set;", l)?),
                W::ArrayNewFixed {
                    array_type_index: l.classes.load("[Ljava/lang/String;")?,
                    array_size: 0,
                },
                W::Call(virtual_call(
                    Builtin::Collections(Coll::Set),
                    "toArray",
                    "([Ljava/lang/Object;)[Ljava/lang/Object;",
                    l,
                )?),
            ]);
        }
        "clone" => {
            let (ty, init) = collections::constructor(class, THIS, COPY, l)?;
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(TEMP),
                W::LocalGet(0),
                W::Call(init),
                W::LocalGet(TEMP),
            ]);
        }
        "toXMLString" => return xml::write(class, l, c),
        "toString" => {
            c.extend([
                W::Call(word(", ", l)),
                W::LocalGet(0),
                W::Call(virtual_call(THIS, "getFields", NAMES, l)?),
                W::Call(static_call(
                    class,
                    Builtin::String,
                    "join",
                    "(Ljava/lang/CharSequence;[Ljava/lang/CharSequence;)Ljava/lang/String;",
                    l,
                )?),
            ]);
        }
        "getFields" | "equals" | "hashCode" => {
            // Delegate deep array equality, hashing and formatted fields to a snapshot.
            let (ty, init) = collections::constructor(class, SNAPSHOT, "(Ljava/util/Map;)V", l)?;
            c.extend([W::StructNewDefault(ty), W::LocalTee(TEMP)]);
            field(class, 0, 0, c);
            c.extend([W::Call(init), W::LocalGet(TEMP)]);
            if n == "equals" {
                c.push(W::LocalGet(1));
            }
            c.push(W::Call(virtual_call(SNAPSHOT, n, d, l)?));
        }
        _ => unreachable!(),
    }
    Ok(locals)
}

fn batch<R: Read + Seek>(
    n: &str,
    d: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let names = l.classes.load("[Ljava/lang/String;")?;
    let values = l.classes.load("[Ljava/lang/Object;")?;
    let read = n == "getFieldValues";
    c.extend([W::LocalGet(1), W::RefIsNull]);
    if read {
        c.push(W::If(BlockType::Empty));
        field(class, 0, 0, c);
        c.extend([
            W::Call(virtual_call(TREE, "values", "()Ljava/util/Collection;", l)?),
            W::Call(virtual_call(
                Builtin::Collections(Coll::Collection),
                "toArray",
                "()[Ljava/lang/Object;",
                l,
            )?),
            W::Return,
            W::End,
            W::LocalGet(1),
            cast(names),
            W::ArrayLen,
            W::ArrayNewDefault(values),
            W::LocalSet(TEMP),
        ]);
    } else if d == PAIR {
        let msg = if n == "<init>" {
            "Null or invalid fieldNames or fieldValues"
        } else {
            "fieldNames and fieldValues are null or invalid"
        };
        c.extend([W::LocalGet(2), W::RefIsNull, W::I32Or]);
        reject(msg, l, c);
        c.extend([
            W::LocalGet(1),
            cast(names),
            W::ArrayLen,
            W::LocalGet(2),
            cast(values),
            W::ArrayLen,
            W::I32Ne,
        ]);
        reject(msg, l, c);
    } else {
        c.extend([W::If(BlockType::Empty), W::Return, W::End]);
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(1),
        cast(names),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(names),
        W::LocalGet(I),
        W::ArrayGet(names),
        W::LocalSet(KEY),
    ]);
    if read || d == STRINGS {
        missing(KEY, l, c)?;
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    }
    if read {
        c.extend([
            W::LocalGet(TEMP),
            cast(values),
            W::LocalGet(I),
            W::LocalGet(0),
            W::LocalGet(KEY),
            W::Call(virtual_call(
                THIS,
                "getFieldValue",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                l,
            )?),
            W::ArraySet(values),
        ]);
    } else {
        if d == STRINGS {
            c.extend([
                W::LocalGet(KEY),
                W::I32Const(61),
                W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
                W::LocalTee(POS),
                W::I32Const(0),
                W::I32LtS,
            ]);
            reject("Field in invalid format: no equals sign", l, c);
            c.extend([W::LocalGet(POS), W::I32Eqz]);
            reject("Field in invalid format: no fieldName", l, c);
            c.extend([
                W::LocalGet(KEY),
                W::LocalGet(POS),
                W::I32Const(1),
                W::I32Add,
                W::Call(virtual_call(
                    Builtin::String,
                    "substring",
                    "(I)Ljava/lang/String;",
                    l,
                )?),
                W::LocalSet(VALUE),
                W::LocalGet(KEY),
                W::I32Const(0),
                W::LocalGet(POS),
                W::Call(virtual_call(
                    Builtin::String,
                    "substring",
                    "(II)Ljava/lang/String;",
                    l,
                )?),
                W::LocalSet(KEY),
            ]);
        } else {
            c.extend([
                W::LocalGet(2),
                cast(values),
                W::LocalGet(I),
                W::ArrayGet(values),
                W::LocalSet(VALUE),
            ]);
        }
        c.extend([
            W::LocalGet(0),
            W::LocalGet(KEY),
            W::LocalGet(VALUE),
            W::Call(virtual_call(THIS, "setField", SET, l)?),
        ]);
    }
    if read || d == STRINGS {
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if read {
        c.push(W::LocalGet(TEMP));
    }
    Ok(())
}
