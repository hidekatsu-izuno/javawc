//! Mutable attributed strings. Neighbouring characters in one run reference
//! the same map. Updating a subrange copies only the affected run maps.
use super::*;
use crate::wasm::bytecode::collections::Class as Collection;

const MAP: Builtin = Builtin::Collections(Collection::Map);
const HASH: Builtin = Builtin::Collections(Collection::HashMap);
const SET: Builtin = Builtin::Collections(Collection::Set);
const ITER: Builtin = Builtin::Collections(Collection::Iterator);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const EQUALS: &str = "(Ljava/lang/Object;)Z";
const BEGIN: u32 = 1;
const END: u32 = 2;
const INDEX: u32 = 3;
const RUNS: u32 = 4;
use crate::wasm::bytecode::Code;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Copy(u32),
    Add(bool, bool),
    Cursor(u32),
    Lookup,
    Attributes,
    Keys,
    Run(bool, u32),
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (AttributedString,"<init>","(Ljava/text/AttributedCharacterIterator;)V")=>Self::Copy(1),
        (AttributedString,"<init>","(Ljava/text/AttributedCharacterIterator;II)V")=>Self::Copy(3),
        (AttributedString,"<init>","(Ljava/text/AttributedCharacterIterator;II[Ljava/text/AttributedCharacterIterator$Attribute;)V")=>Self::Copy(4),
        (AttributedString,"<init>","(Ljava/lang/String;)V")=>Self::Init(false),
        (AttributedString,"<init>","(Ljava/lang/String;Ljava/util/Map;)V")=>Self::Init(true),
        (AttributedString,"addAttribute","(Ljava/text/AttributedCharacterIterator$Attribute;Ljava/lang/Object;)V")=>Self::Add(false,false),
        (AttributedString,"addAttribute","(Ljava/text/AttributedCharacterIterator$Attribute;Ljava/lang/Object;II)V")=>Self::Add(false,true),
        (AttributedString,"addAttributes","(Ljava/util/Map;II)V")=>Self::Add(true,true),
        (AttributedString,"getIterator","()Ljava/text/AttributedCharacterIterator;")=>Self::Cursor(0),
        (AttributedString,"getIterator","([Ljava/text/AttributedCharacterIterator$Attribute;)Ljava/text/AttributedCharacterIterator;")=>Self::Cursor(1),
        (AttributedString,"getIterator","([Ljava/text/AttributedCharacterIterator$Attribute;II)Ljava/text/AttributedCharacterIterator;")=>Self::Cursor(3),
        (StringCursor,"getAttribute","(Ljava/text/AttributedCharacterIterator$Attribute;)Ljava/lang/Object;")=>Self::Lookup,
        (StringCursor,"getAttributes","()Ljava/util/Map;")=>Self::Attributes,
        (StringCursor,"getAllAttributeKeys","()Ljava/util/Set;")=>Self::Keys,
        (StringCursor,"getRunStart"|"getRunLimit","()I")=>Self::Run(name=="getRunStart",0),
        (StringCursor,"getRunStart"|"getRunLimit","(Ljava/text/AttributedCharacterIterator$Attribute;)I")=>Self::Run(name=="getRunStart",1),
        (StringCursor,"getRunStart"|"getRunLimit","(Ljava/util/Set;)I")=>Self::Run(name=="getRunStart",2),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Code,
    ) -> Result<Vec<ValType>> {
        let array = linker.classes.load("[Ljava/lang/Object;")?;
        let length = virtual_call(Builtin::String, "length", "()I", linker)?;
        match self {
            Self::Copy(arity) => copy_string(class, arity, linker, code),
            Self::Init(map) => {
                nonnull(1, linker, code);
                if map {
                    nonnull(2, linker, code);
                }
                let n = if map { 3 } else { 2 };
                put(class, 0, 0, W::LocalGet(1), code);
                code.extend([W::LocalGet(1), W::Call(length), W::LocalSet(n)]);
                new_map(class, n + 1, linker, code)?;
                if map {
                    code.extend([
                        W::LocalGet(n),
                        W::I32Eqz,
                        W::LocalGet(2),
                        W::Call(virtual_call(MAP, "isEmpty", "()Z", linker)?),
                        W::I32Eqz,
                        W::I32And,
                    ]);
                    invalid(linker, code);
                    copy_map(n + 1, 2, linker, code)?;
                }
                // The extra entry is a sentinel for the iterator's end.
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(n + 1),
                    W::LocalGet(n),
                    W::I32Const(1),
                    W::I32Add,
                    W::ArrayNew(array),
                    write(class, 1),
                ]);
                Ok(vec![ValType::I32, PAYLOAD])
            }
            Self::Add(map, range) => {
                nonnull(1, linker, code);
                let from = if map { 2 } else { 3 };
                let to = from + 1;
                let mut locals = vec![];
                if !range {
                    locals.extend([ValType::I32, ValType::I32]);
                    read(class, 0, 0, code);
                    code.extend([W::Call(length), W::LocalSet(to)]);
                }
                bounds(class, from, to, length, linker, code);
                code.extend([W::LocalGet(from), W::LocalGet(to), W::I32Eq]);
                if map {
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(MAP, "isEmpty", "()Z", linker)?),
                        W::I32Eqz,
                        W::I32And,
                    ]);
                }
                invalid(linker, code);
                let old = to + 1;
                let new = old + 1;
                let current = new + 1;
                locals.extend([PAYLOAD; 3]);
                code.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(from),
                    W::LocalGet(to),
                    W::I32GeU,
                    W::BrIf(1),
                ]);
                read(class, 0, 1, code);
                code.extend([
                    cast(array),
                    W::LocalGet(from),
                    W::ArrayGet(array),
                    W::LocalTee(current),
                    W::LocalGet(old),
                    W::RefEq,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(current),
                    W::LocalSet(old),
                ]);
                new_map(class, new, linker, code)?;
                copy_map(new, old, linker, code)?;
                if map {
                    copy_map(new, 1, linker, code)?;
                } else {
                    code.extend([
                        W::LocalGet(new),
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::Call(virtual_call(MAP, "put", PUT, linker)?),
                        W::Drop,
                    ]);
                }
                code.push(W::End);
                read(class, 0, 1, code);
                code.extend([
                    cast(array),
                    W::LocalGet(from),
                    W::LocalGet(new),
                    W::ArraySet(array),
                    W::LocalGet(from),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(from),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                Ok(locals)
            }
            Self::Cursor(arity) => {
                let mut locals = vec![];
                if arity < 3 {
                    if arity == 0 {
                        locals.push(PAYLOAD);
                    }
                    locals.extend([ValType::I32, ValType::I32]);
                    read(class, 0, 0, code);
                    code.extend([W::Call(length), W::LocalSet(3)]);
                } else {
                    bounds(class, 2, 3, length, linker, code);
                }
                read(class, 0, 0, code);
                code.extend([W::LocalGet(2), W::LocalGet(3), W::LocalGet(2)]);
                read(class, 0, 1, code);
                code.push(W::StructNew(
                    linker.builtin_instance(StringCursor.builtin()),
                ));
                Ok(locals)
            }
            Self::Lookup | Self::Attributes => {
                attributes(class, array, matches!(self, Self::Lookup), linker, code)
            }
            Self::Keys => keys(class, array, linker, code),
            Self::Run(start, kind) => run(class, array, start, kind, linker, code),
        }
    }
}
fn invalid<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Code) {
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalArgumentException),
    ));
    code.push(W::End);
}
fn bounds<R: Read + Seek>(
    class: u32,
    from: u32,
    to: u32,
    length: u32,
    linker: &mut Linker<R>,
    code: &mut Code,
) {
    code.extend([
        W::LocalGet(from),
        W::LocalGet(to),
        W::I32GtU,
        W::LocalGet(to),
    ]);
    read(class, 0, 0, code);
    code.extend([W::Call(length), W::I32GtU, W::I32Or]);
    invalid(linker, code);
}
fn new_map<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Code,
) -> Result<()> {
    let ty = linker.builtin_instance(HASH);
    code.extend([
        W::StructNewDefault(ty),
        W::LocalTee(local),
        W::Call(constructor(class, HASH, ty, "()V", linker)?),
    ]);
    Ok(())
}
fn copy_map<R: Read + Seek>(
    to: u32,
    from: u32,
    linker: &mut Linker<R>,
    code: &mut Code,
) -> Result<()> {
    code.extend([
        W::LocalGet(to),
        W::LocalGet(from),
        W::Call(virtual_call(MAP, "putAll", "(Ljava/util/Map;)V", linker)?),
    ]);
    Ok(())
}
fn map_at(class: u32, array: u32, local: u32, code: &mut Code) {
    read(class, 0, RUNS, code);
    code.extend([cast(array), W::LocalGet(local), W::ArrayGet(array)]);
}

fn keys<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Code,
) -> Result<Vec<ValType>> {
    let set = Builtin::Collections(Collection::HashSet);
    let ty = linker.builtin_instance(set);
    code.extend([
        W::StructNewDefault(ty),
        W::LocalTee(1),
        W::Call(constructor(class, set, ty, "()V", linker)?),
    ]);
    read(class, 0, BEGIN, code);
    code.extend([
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
    ]);
    read(class, 0, END, code);
    code.extend([W::I32GeU, W::BrIf(1)]);
    map_at(class, array, 2, code);
    code.extend([
        W::LocalTee(3),
        W::LocalGet(4),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(3),
        W::LocalTee(4),
        W::Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", linker)?),
        W::Call(virtual_call(
            SET,
            "addAll",
            "(Ljava/util/Collection;)Z",
            linker,
        )?),
        W::Drop,
        W::End,
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(2),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}
const FIELD_RUN: &str = "(Ljava/text/AttributedCharacterIterator$Attribute;)I";
const FIELD_GET: &str = "(Ljava/text/AttributedCharacterIterator$Attribute;)Ljava/lang/Object;";

fn attributes<R: Read + Seek>(
    class: u32,
    array: u32,
    lookup: bool,
    linker: &mut Linker<R>,
    code: &mut Code,
) -> Result<Vec<ValType>> {
    let get = virtual_call(MAP, "get", GET, linker)?;
    read(class, 0, INDEX, code);
    code.push(W::LocalTee(2));
    read(class, 0, END, code);
    code.extend([W::I32Eq, W::If(BlockType::Empty)]);
    if lookup {
        code.push(W::RefNull(NULL_REF));
    } else {
        new_map(class, 1, linker, code)?;
        code.push(W::LocalGet(1));
    }
    code.extend([W::Return, W::End]);
    map_at(class, array, 2, code);
    if lookup {
        let annotation = linker.classes.load_builtin(Annotation.builtin());
        code.extend([
            W::LocalGet(1),
            W::Call(get),
            W::LocalTee(3),
            W::RefTestNonNull(HeapType::Concrete(annotation)),
            W::If(BlockType::Empty),
        ]);
        // Annotation values are visible only when their entire run is in range.
        for (boundary, method, delta) in [(BEGIN, "getRunStart", -1), (END, "getRunLimit", 0)] {
            read(class, 0, boundary, code);
            code.extend([
                W::LocalTee(2),
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(
                    AttributedIterator.builtin(),
                    method,
                    FIELD_RUN,
                    linker,
                )?),
                W::I32Eq,
            ]);
            if delta < 0 {
                code.extend([W::LocalGet(2), W::I32Const(0), W::I32GtU, W::I32And]);
            } else {
                code.push(W::LocalGet(2));
                read(class, 0, 0, code);
                code.extend([
                    W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
                    W::I32LtU,
                    W::I32And,
                ]);
            }
            code.extend([
                W::If(BlockType::Empty),
                W::LocalGet(2),
                W::I32Const(delta),
                W::I32Add,
                W::LocalSet(2),
            ]);
            map_at(class, array, 2, code);
            code.extend([
                W::LocalGet(1),
                W::Call(get),
                W::LocalGet(3),
                W::RefEq,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
                W::End,
            ]);
        }
        code.extend([W::End, W::LocalGet(3)]);
        return Ok(vec![ValType::I32, PAYLOAD]);
    }
    code.extend([
        W::Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", linker)?),
        W::Call(virtual_call(
            SET,
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(3),
    ]);
    new_map(class, 1, linker, code)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::Call(virtual_call(ITER, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(3),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", linker)?),
        W::LocalTee(4),
        W::Call(virtual_call(
            AttributedIterator.builtin(),
            "getAttribute",
            FIELD_GET,
            linker,
        )?),
        W::LocalTee(5),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(4),
        W::LocalGet(5),
        W::Call(virtual_call(MAP, "put", PUT, linker)?),
        W::Drop,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD])
}

fn run<R: Read + Seek>(
    class: u32,
    array: u32,
    start: bool,
    kind: u32,
    linker: &mut Linker<R>,
    code: &mut Code,
) -> Result<Vec<ValType>> {
    let mut locals = vec![];
    if kind == 0 {
        locals.push(PAYLOAD);
    }
    locals.extend([ValType::I32; 3]);
    locals.extend([PAYLOAD; 6]);
    read(class, 0, INDEX, code);
    code.push(W::LocalTee(2));
    read(class, 0, END, code);
    code.extend([
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Return,
        W::End,
    ]);
    read(class, 0, if start { BEGIN } else { END }, code);
    code.push(W::LocalSet(3));
    map_at(class, array, 2, code);
    code.extend([
        W::LocalSet(5),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::I32Const(if start { -1 } else { 1 }),
        W::I32Add,
        W::LocalTee(4),
        W::LocalGet(3),
        if start { W::I32LtS } else { W::I32GeS },
        W::BrIf(1),
    ]);
    map_at(class, array, 4, code);
    code.extend([W::LocalTee(6), W::LocalGet(5), W::RefEq, W::I32Eqz]);
    if kind == 0 {
        code.push(W::BrIf(1));
    } else {
        code.push(W::If(BlockType::Empty));
        if kind == 2 {
            nonnull(1, linker, code);
            code.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    SET,
                    "iterator",
                    "()Ljava/util/Iterator;",
                    linker,
                )?),
                W::LocalSet(7),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(7),
                W::Call(virtual_call(ITER, "hasNext", "()Z", linker)?),
                W::I32Eqz,
                W::BrIf(1),
                W::LocalGet(7),
                W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", linker)?),
                W::LocalSet(8),
            ]);
        } else {
            code.extend([W::LocalGet(1), W::LocalSet(8)]);
        }
        let get = virtual_call(MAP, "get", GET, linker)?;
        code.extend([
            W::LocalGet(5),
            W::LocalGet(8),
            W::Call(get),
            W::LocalTee(9),
            W::LocalGet(6),
            W::LocalGet(8),
            W::Call(get),
            W::LocalTee(10),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(9),
            W::RefIsNull,
            W::BrIf(if kind == 2 { 5 } else { 3 }),
            W::LocalGet(9),
            W::LocalGet(10),
            W::Call(virtual_call(Builtin::Object, "equals", EQUALS, linker)?),
            W::I32Eqz,
            W::BrIf(if kind == 2 { 5 } else { 3 }),
            W::End,
        ]);
        if kind == 2 {
            code.extend([W::Br(0), W::End, W::End]);
        }
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(4),
        W::LocalSet(2),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
    ]);
    if !start {
        code.extend([W::I32Const(1), W::I32Add]);
    }
    Ok(locals)
}

// Copy one key at a time. Intersect ordinary attribute spans with the
// requested range, but a partially selected Annotation is discarded.
fn copy_string<R: Read + Seek>(
    class: u32,
    arity: u32,
    linker: &mut Linker<R>,
    code: &mut Code,
) -> Result<Vec<ValType>> {
    const FROM: u32 = 2;
    const TO: u32 = 3;
    const FILTER: u32 = 4;
    const CHARS: u32 = 5;
    const POS: u32 = 6;
    const KEYS: u32 = 7;
    const KEY: u32 = 8;
    const NEXT: u32 = 9;
    const VALUE: u32 = 10;
    let ci = CharacterIterator.builtin();
    let ai = AttributedIterator.builtin();
    let begin = virtual_call(ci, "getBeginIndex", "()I", linker)?;
    let end = virtual_call(ci, "getEndIndex", "()I", linker)?;
    let set = virtual_call(ci, "setIndex", "(I)C", linker)?;
    let chars = linker.classes.load("[C")?;
    let init = constructor(
        class,
        AttributedString.builtin(),
        class,
        "(Ljava/lang/String;)V",
        linker,
    )?;
    let add = virtual_call(
        AttributedString.builtin(),
        "addAttribute",
        "(Ljava/text/AttributedCharacterIterator$Attribute;Ljava/lang/Object;II)V",
        linker,
    )?;
    let mut locals = vec![];
    nonnull(1, linker, code);
    if arity == 1 {
        locals.extend([ValType::I32; 2]);
        code.extend([
            W::LocalGet(1),
            W::Call(begin),
            W::LocalSet(FROM),
            W::LocalGet(1),
            W::Call(end),
            W::LocalSet(TO),
        ]);
    } else {
        code.extend([
            W::LocalGet(FROM),
            W::LocalGet(1),
            W::Call(begin),
            W::I32LtS,
            W::LocalGet(TO),
            W::LocalGet(1),
            W::Call(end),
            W::I32GtS,
            W::I32Or,
            W::LocalGet(FROM),
            W::LocalGet(TO),
            W::I32GtS,
            W::I32Or,
        ]);
        invalid(linker, code);
    }
    if arity < 4 {
        locals.push(PAYLOAD);
    }
    locals.extend([
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ]);
    code.extend([
        W::LocalGet(TO),
        W::LocalGet(FROM),
        W::I32Sub,
        W::ArrayNewDefault(chars),
        W::LocalSet(CHARS),
        W::LocalGet(FROM),
        W::LocalSet(POS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(POS),
        W::LocalGet(TO),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(CHARS),
        cast(chars),
        W::LocalGet(POS),
        W::LocalGet(FROM),
        W::I32Sub,
        W::LocalGet(1),
        W::LocalGet(POS),
        W::Call(set),
        W::ArraySet(chars),
        W::LocalGet(POS),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POS),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
        W::LocalGet(TO),
        W::Call(set),
        W::Drop,
        W::LocalGet(0),
        W::LocalGet(CHARS),
        cast(chars),
        W::StructNew(linker.runtime_string()),
        W::Call(init),
        W::LocalGet(FROM),
        W::LocalGet(TO),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(
            ai,
            "getAllAttributeKeys",
            "()Ljava/util/Set;",
            linker,
        )?),
        W::Call(virtual_call(
            SET,
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(KEYS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(KEYS),
        W::Call(virtual_call(ITER, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(KEYS),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", linker)?),
        W::LocalSet(KEY),
    ]);
    if arity == 4 {
        linker.classes.load("[Ljava/lang/Object;")?;
        let array = linker.classes.reference_array().unwrap();
        code.extend([
            W::LocalGet(FILTER),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::LocalSet(POS),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(POS),
            W::LocalGet(FILTER),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(3),
            W::LocalGet(FILTER),
            cast(array),
            W::LocalGet(POS),
            W::ArrayGet(array),
            W::LocalGet(KEY),
            W::RefEq,
            W::BrIf(1),
            W::LocalGet(POS),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(POS),
            W::Br(0),
            W::End,
            W::End,
            W::End,
        ]);
    }
    let ann = linker.classes.load_builtin(Annotation.builtin());
    code.extend([
        W::LocalGet(FROM),
        W::LocalSet(POS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(POS),
        W::LocalGet(TO),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(POS),
        W::Call(set),
        W::Drop,
        W::LocalGet(1),
        W::LocalGet(KEY),
        W::Call(virtual_call(ai, "getRunLimit", FIELD_RUN, linker)?),
        W::LocalTee(NEXT),
        W::LocalGet(POS),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(KEY),
        W::Call(virtual_call(ai, "getAttribute", FIELD_GET, linker)?),
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::RefTestNonNull(HeapType::Concrete(ann)),
        W::I32Eqz,
        W::LocalGet(1),
        W::LocalGet(KEY),
        W::Call(virtual_call(ai, "getRunStart", FIELD_RUN, linker)?),
        W::LocalGet(FROM),
        W::I32GeS,
        W::LocalGet(NEXT),
        W::LocalGet(TO),
        W::I32LeS,
        W::I32And,
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::LocalGet(VALUE),
        W::LocalGet(POS),
        W::LocalGet(FROM),
        W::I32Sub,
        W::LocalGet(NEXT),
        W::LocalGet(TO),
        W::LocalGet(NEXT),
        W::LocalGet(TO),
        W::I32LtS,
        W::Select,
        W::LocalGet(FROM),
        W::I32Sub,
        W::Call(add),
        W::End,
        W::End,
        W::LocalGet(NEXT),
        W::LocalSet(POS),
        W::Br(0),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(locals)
}
