//! File grants combine actions across all pathname patterns that cover the request.

use super::*;
use crate::wasm::bytecode::collections::Class as Collection;

const LIST: Builtin = Builtin::Collections(Collection::Vector);
const MAP: Builtin = Builtin::Collections(Collection::ConcurrentHashMap);
const ENUM: Builtin = Builtin::Collections(Collection::Enumeration);
const READ_ONLY: u32 = 0;
const CONTENTS: u32 = 1;
const PAIR: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const REPLACE: &str = "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Z";

pub(in crate::wasm::bytecode::security_domain) const FIELDS: &[ValType] = &[PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Add,
    Implies,
    Elements,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::FilePermissionCollection, "<init>", "()V") => Self::Init,
        (Class::FilePermissionCollection, "add", ADD) => Self::Add,
        (Class::FilePermissionCollection, "implies", IMPLIES) => Self::Implies,
        (Class::FilePermissionCollection, "elements", ENUMERATION) => Self::Elements,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                allocate(class, linker, code)?;
                store(class, CONTENTS, 0, W::LocalGet(1), code);
                Ok(vec![PAYLOAD])
            }
            Self::Add => add(class, linker, code),
            Self::Implies => check(class, linker, code),
            Self::Elements => {
                elements(class, linker, code)?;
                Ok(Vec::new())
            }
        }
    }
}

pub(super) fn create<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.builtin_instance(FILE_COLLECTION);
    allocate(class, linker, code)?;
    code.extend([W::I32Const(0), W::LocalGet(1), W::StructNew(class)]);
    Ok(vec![PAYLOAD])
}

fn allocate<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if linker.classes.target_release() != 8 {
        return collection::allocate_map(class, 1, linker, code);
    }
    let list = linker.builtin_instance(LIST);
    let initialize = linker
        .construct(
            class,
            &MethodRef {
                class: LIST.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            list,
            list,
        )?
        .expect("Vector constructor");
    code.extend([
        W::StructNewDefault(list),
        W::LocalTee(1),
        W::Call(initialize),
    ]);
    Ok(())
}

fn elements<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let contents = if linker.classes.target_release() == 8 {
        LIST
    } else {
        MAP
    };
    field(class, CONTENTS, 0, code);
    code.push(W::Call(virtual_call(
        contents,
        "elements",
        ENUMERATION,
        linker,
    )?));
    Ok(())
}

fn add<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KEY: u32 = 2;
    const CURRENT: u32 = 3;
    const INCOMING: u32 = 4;
    const MERGED: u32 = 5;
    const REPLACEMENT: u32 = 6;
    let file = linker.builtin_instance(FILE_PERMISSION);
    code.push(W::LocalGet(1));
    linker.type_test(file, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    collection::invalid(KEY, linker, code)?;
    code.push(W::End);
    field(class, READ_ONLY, 0, code);
    code.push(W::If(BlockType::Empty));
    error(
        Builtin::SecurityException,
        "attempt to add a Permission to a readonly PermissionCollection",
        linker,
        code,
    );
    code.push(W::End);
    if linker.classes.target_release() == 8 {
        field(class, CONTENTS, 0, code);
        let append = virtual_call(LIST, "add", EQUALS, linker)?;
        code.extend([W::LocalGet(1), W::Call(append), W::Drop]);
        return Ok(vec![PAYLOAD]);
    }

    let absent = virtual_call(MAP, "putIfAbsent", PAIR, linker)?;
    let replace = virtual_call(MAP, "replace", REPLACE, linker)?;
    field(file, NAME, 1, code);
    code.push(W::LocalSet(KEY));
    field(file, MASK, 1, code);
    code.extend([W::LocalSet(INCOMING), W::Loop(BlockType::Empty)]);
    field(class, CONTENTS, 0, code);
    code.extend([
        W::LocalGet(KEY),
        W::LocalGet(1),
        W::Call(absent),
        W::LocalTee(CURRENT),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    field(file, MASK, CURRENT, code);
    code.extend([W::LocalGet(INCOMING), W::I32Or, W::LocalSet(MERGED)]);
    field(file, MASK, CURRENT, code);
    code.extend([
        W::LocalGet(MERGED),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(MERGED),
        W::LocalGet(INCOMING),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(1),
        W::Else,
        W::LocalGet(KEY),
    ]);
    field(file, COMPARISON_PATH, 1, code);
    field(file, FLAGS, 1, code);
    code.push(W::LocalGet(MERGED));
    field(file, PATH_HASH, 1, code);
    code.extend([W::StructNew(file), W::End, W::LocalSet(REPLACEMENT)]);
    field(class, CONTENTS, 0, code);
    code.extend([
        W::LocalGet(KEY),
        W::LocalGet(CURRENT),
        W::LocalGet(REPLACEMENT),
        W::Call(replace),
        W::I32Eqz,
        W::BrIf(0),
        W::End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, PAYLOAD])
}

fn check<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CURSOR: u32 = 2;
    const MEMBER: u32 = 3;
    const NEEDED: u32 = 4;
    const GRANTED: u32 = 5;
    let file = linker.classes.load_builtin(FILE_PERMISSION);
    reject_other(file, linker, code);
    field(file, MASK, 1, code);
    code.push(W::LocalSet(NEEDED));
    elements(class, linker, code)?;
    let has_next = virtual_call(ENUM, "hasMoreElements", "()Z", linker)?;
    let next = virtual_call(ENUM, "nextElement", "()Ljava/lang/Object;", linker)?;
    code.extend([
        W::LocalSet(CURSOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(next),
        W::LocalSet(MEMBER),
    ]);
    field(file, MASK, MEMBER, code);
    code.extend([W::LocalGet(NEEDED), W::I32And, W::If(BlockType::Empty)]);
    implies_path(file, MEMBER, 1, linker, code)?;
    code.push(W::If(BlockType::Empty));
    field(file, MASK, MEMBER, code);
    code.extend([
        W::LocalGet(GRANTED),
        W::I32Or,
        W::LocalTee(GRANTED),
        W::LocalGet(NEEDED),
        W::I32And,
        W::LocalGet(NEEDED),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(0),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}
