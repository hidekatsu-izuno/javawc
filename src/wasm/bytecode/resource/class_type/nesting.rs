use std::collections::HashSet;

use crate::java::classfile::PUBLIC;
use crate::wasm::dynamic_class::{
    ANONYMOUS_CLASS_KIND, HIDDEN_CLASS_KIND, LOCAL_CLASS_KIND, MEMBER_CLASS_KIND, nesting_flags,
};

use super::super::lookup::{CANONICAL_NAME, ENCLOSING, PACKAGE_NAME};
use super::*;

const CLASS: &str = "()Ljava/lang/Class;";
const STRING: &str = "()Ljava/lang/String;";
const ENCLOSED: i32 = MEMBER_CLASS_KIND | LOCAL_CLASS_KIND | ANONYMOUS_CLASS_KIND;

pub(in crate::wasm::bytecode) fn linked_enclosure<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
) -> (i32, W<'static>) {
    let (kind, owner) = linked_nesting(class, &linker.classes);
    let enclosing = match owner {
        Some(owner) => {
            // A strictly shorter binary prefix can be linked directly without
            // recursing through cyclic InnerClasses or EnclosingMethod entries.
            if linker
                .classes
                .name(class)
                .strip_prefix(&owner)
                .is_some_and(|suffix| suffix.starts_with('$'))
                && let Some(owner) = linker.classes.loaded(&owner).or_else(|| {
                    Builtin::by_name(&owner)
                        .filter(|builtin| builtin.available(linker.classes.target_release()))
                        .map(|builtin| linker.classes.load_builtin(builtin))
                })
            {
                W::Call(linker.class_mirror(owner).1)
            } else {
                W::Call(concat::word(&owner.replace('/', "."), linker))
            }
        }
        None => W::RefNull(NULL_REF),
    };
    (kind, enclosing)
}

pub(in crate::wasm::bytecode) fn linked_canonical_name<R: Read + Seek>(
    mut class: u32,
    classes: &mut Classes<R>,
) -> Option<String> {
    let mut seen = HashSet::new();
    let mut members = Vec::new();
    let mut name = loop {
        if !seen.insert(class) {
            return None;
        }
        let (kind, owner) = linked_nesting(class, classes);
        if kind & (LOCAL_CLASS_KIND | ANONYMOUS_CLASS_KIND | HIDDEN_CLASS_KIND) != 0 {
            return None;
        }
        let Some(owner) = owner else {
            break classes.binary_name(class);
        };
        members.push(classes.simple_name(class));
        class = classes.load(&owner).ok()?;
    };
    for member in members.iter().rev() {
        name.push('.');
        name.push_str(member);
    }
    Some(name)
}

fn linked_nesting<R: Read + Seek>(class: u32, classes: &Classes<R>) -> (i32, Option<String>) {
    if classes.defining_class(class) != class && !classes.is_linked_proxy(class) {
        let hidden = if classes.target_release() >= 15 {
            HIDDEN_CLASS_KIND
        } else {
            0
        };
        return (hidden, None);
    }
    if let Some(file) = classes.file(class) {
        return (
            nesting_flags(&file),
            file.enclosing_class_name().map(str::to_owned),
        );
    }
    if let Some((outer, simple)) = classes.name(class).rsplit_once('$')
        && classes.builtin(class).is_some()
        && !simple.bytes().all(|ch| ch.is_ascii_digit())
        && Builtin::by_name(outer)
            .is_some_and(|builtin| builtin.available(classes.target_release()))
    {
        return (MEMBER_CLASS_KIND, Some(outer.to_owned()));
    }
    (0, None)
}

pub(super) fn enclosing_class<R: Read + Seek>(
    class: u32,
    declaring: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NAME_REF: u32 = 1;
    const LOADER: u32 = 2;
    const RESULT: u32 = 3;
    let mask = if declaring {
        MEMBER_CLASS_KIND
    } else {
        ENCLOSED
    };
    let defining_loader = virtual_call(
        Builtin::Class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?;
    code.extend(field(class, 0, CLASS_KIND));
    code.extend([
        W::I32Const(mask),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    code.extend(field(class, 0, ENCLOSING));
    code.extend([
        W::LocalTee(NAME_REF),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Empty),
        W::LocalGet(NAME_REF),
        W::LocalSet(RESULT),
        W::Else,
        W::LocalGet(NAME_REF),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend(field(class, 0, CLASS_ID));
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::DefinedClassEnclosingName)),
        W::LocalTee(NAME_REF),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    malformed_enclosure(linker, code);
    code.extend([
        W::End,
        W::LocalGet(NAME_REF),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalSet(NAME_REF),
        W::End,
        W::LocalGet(0),
        W::Call(defining_loader),
        W::LocalSet(LOADER),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    load_named(NAME_REF, LOADER, RESULT, linker, code)?;
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.push(W::LocalSet(RESULT));
    let missing = linker.exception(Builtin::ClassNotFoundException);
    code.extend([
        W::LocalGet(RESULT),
        W::RefTestNonNull(HeapType::Concrete(missing)),
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::NoClassDefFoundError),
        W::LocalGet(RESULT),
        W::LocalGet(NAME_REF),
        true,
    ));
    code.extend([
        W::Throw(TAG),
        W::End,
        W::LocalGet(RESULT),
        W::Throw(TAG),
        W::End,
        W::LocalGet(RESULT),
        W::LocalGet(0),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    malformed_enclosure(linker, code);
    code.push(W::End);
    if linker.classes.target_release() >= 17 {
        code.extend(field(class, 0, CLASS_KIND));
        code.extend([
            W::I32Const(HIDDEN_CLASS_KIND | MEMBER_CLASS_KIND),
            W::I32And,
            W::I32Const(HIDDEN_CLASS_KIND | MEMBER_CLASS_KIND),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(field(class, RESULT, NAME));
        code.push(W::Call(concat::word(" and ", linker)));
        code.extend(field(class, 0, NAME));
        code.extend([
            W::Call(concat::word(" disagree on InnerClasses attribute", linker)),
            W::Call(linker.concatenate_strings(4)),
            W::LocalSet(NAME_REF),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IncompatibleClassChangeError),
            W::LocalGet(NAME_REF),
            code,
        );
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::LocalGet(RESULT),
        W::StructSet {
            struct_type_index: class,
            field_index: ENCLOSING,
        },
        W::End,
    ]);
    code.extend(field(class, RESULT, FLAGS));
    code.extend([
        W::I32Const(i32::from(PUBLIC)),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(defining_loader),
        W::LocalGet(RESULT),
        W::Call(defining_loader),
        W::RefEq,
    ]);
    code.extend(field(class, 0, PACKAGE_NAME));
    code.extend(field(class, RESULT, PACKAGE_NAME));
    code.extend([
        W::Call(linker.string_equals()),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(field(class, RESULT, NAME));
    code.push(W::LocalSet(NAME_REF));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalAccessError),
        W::LocalGet(NAME_REF),
        code,
    );
    code.extend([W::End, W::End, W::LocalGet(RESULT)]);
    Ok(vec![PAYLOAD; 3])
}

pub(super) fn test<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let mask = match method {
        Method::IsMemberClass => {
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Class,
                    "getDeclaringClass",
                    CLASS,
                    linker,
                )?),
                W::RefIsNull,
                W::I32Eqz,
            ]);
            return Ok(());
        }
        Method::IsAnonymousClass => ANONYMOUS_CLASS_KIND,
        Method::IsLocalClass => LOCAL_CLASS_KIND,
        Method::IsHidden => HIDDEN_CLASS_KIND,
        _ => unreachable!("class nesting predicate"),
    };
    code.extend(field(class, 0, CLASS_KIND));
    code.extend([W::I32Const(mask), W::I32And, W::I32Const(mask), W::I32Eq]);
    Ok(())
}

pub(super) fn canonical_name<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NAME_REF: u32 = 1;
    const PARENT: u32 = 2;
    let canonical = virtual_call(Builtin::Class, "getCanonicalName", STRING, linker)?;
    let get_enclosing = virtual_call(Builtin::Class, "getEnclosingClass", CLASS, linker)?;
    let simple_name = virtual_call(Builtin::Class, "getSimpleName", STRING, linker)?;
    code.extend(field(class, 0, CLASS_KIND));
    code.extend([
        W::I32Const(LOCAL_CLASS_KIND | ANONYMOUS_CLASS_KIND | HIDDEN_CLASS_KIND),
        W::I32And,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    code.extend(field(class, 0, CANONICAL_NAME));
    code.extend([
        W::LocalTee(NAME_REF),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(NAME_REF),
        W::Return,
        W::End,
    ]);
    code.extend(field(class, 0, COMPONENT));
    code.extend([
        W::LocalTee(PARENT),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::Call(get_enclosing),
        W::LocalTee(PARENT),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend(field(class, 0, NAME));
    code.extend([W::Return, W::End, W::LocalGet(PARENT), W::Call(canonical)]);
    return_if_null(NAME_REF, code);
    code.extend([
        W::Call(concat::word(".", linker)),
        W::LocalGet(0),
        W::Call(simple_name),
        W::Call(linker.concatenate_strings(3)),
        W::Else,
        W::LocalGet(PARENT),
        W::Call(canonical),
    ]);
    return_if_null(NAME_REF, code);
    code.extend([
        W::Call(concat::word("[]", linker)),
        W::Call(linker.concatenate_strings(2)),
        W::End,
        W::LocalSet(NAME_REF),
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::LocalGet(NAME_REF),
        W::StructSet {
            struct_type_index: class,
            field_index: CANONICAL_NAME,
        },
        W::LocalGet(NAME_REF),
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn return_if_null(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalTee(local),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(local),
    ]);
}

fn malformed_enclosure<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let message = concat::word("Malformed enclosing method information", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::InternalError),
        W::Call(message),
        code,
    );
}
