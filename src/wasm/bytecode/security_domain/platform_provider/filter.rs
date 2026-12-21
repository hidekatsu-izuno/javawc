//! Security filters use the installed providers' live properties, including
//! legacy registrations and aliases. Preserve registry order across criteria.
use super::*;
use crate::wasm::bytecode::{
    crypto,
    documents::{cast, nonnull},
};
use W::*;
const E: BlockType = BlockType::Empty;
const S: Builtin = Builtin::String;
const MAP: Builtin = Builtin::Collections(Collection::Map);
const BY_MAP: &str = "(Ljava/util/Map;)[Ljava/security/Provider;";
const STR: &str = "()Ljava/lang/String;";
const EQ: &str = "(Ljava/lang/String;)Z";
type Code = Vec<W<'static>>;

fn invalid<R: Read + Seek>(msg: &'static str, l: &mut Linker<R>, c: &mut Code) {
    c.push(If(E));
    super::super::permission::error(Builtin::Crypto(crypto::Class::InvalidParameter), msg, l, c);
    c.push(End);
}

pub(super) fn string<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    nonnull(0, l, c);
    let trim = virtual_call(S, "trim", STR, l)?;
    c.extend([
        LocalGet(0),
        I32Const(58),
        Call(virtual_call(S, "indexOf", "(I)I", l)?),
        LocalTee(1),
        I32Const(0),
        I32LtS,
        If(E),
        LocalGet(0),
        Call(trim),
        LocalSet(2),
        Call(word("", l)),
        LocalSet(3),
        Else,
        LocalGet(0),
        I32Const(0),
        LocalGet(1),
        Call(virtual_call(S, "substring", "(II)Ljava/lang/String;", l)?),
        Call(trim),
        LocalSet(2),
        LocalGet(0),
        LocalGet(1),
        I32Const(1),
        I32Add,
        Call(virtual_call(S, "substring", "(I)Ljava/lang/String;", l)?),
        Call(trim),
        LocalTee(3),
        Call(virtual_call(S, "isEmpty", "()Z", l)?),
    ]);
    invalid("Invalid filter", l, c);
    c.extend([
        End,
        LocalGet(2),
        LocalGet(3),
        Call(static_call(
            id,
            COLLECTIONS,
            "singletonMap",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
            l,
        )?),
        Call(static_call(id, LOOKUP, "getProviders", BY_MAP, l)?),
    ]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

const PROVIDERS: u32 = 2;
const IT: u32 = 3;
const KEY: u32 = 4;
const VALUE: u32 = 5;
const PREFIX: u32 = 6;
const ALGORITHM: u32 = 7;
const ATTR: u32 = 8;
const SUFFIX: u32 = 9;
const P: u32 = 10;
const QUERY: u32 = 11;
const FOUND: u32 = 12;
const KEYS: u32 = 13;
const CANDIDATE: u32 = 14;
const COUNT: u32 = 15;
const INDEX: u32 = 16;
const KEPT: u32 = 17;
const DOT: u32 = 18;
const SPACE: u32 = 19;
const COMPOSITE: u32 = 20;
const MATCH: u32 = 21;

fn property<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let en = Builtin::Collections(Collection::Enumeration);
    let get = virtual_call(
        PROVIDER,
        "getProperty",
        "(Ljava/lang/String;)Ljava/lang/String;",
        l,
    )?;
    c.extend([
        LocalSet(QUERY),
        LocalGet(P),
        LocalGet(QUERY),
        Call(get),
        LocalTee(FOUND),
        RefIsNull,
        If(E),
        LocalGet(P),
        Call(virtual_call(
            PROVIDER,
            "keys",
            "()Ljava/util/Enumeration;",
            l,
        )?),
        LocalSet(KEYS),
        Block(E),
        Loop(E),
        LocalGet(KEYS),
        Call(virtual_call(en, "hasMoreElements", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(KEYS),
        Call(virtual_call(en, "nextElement", "()Ljava/lang/Object;", l)?),
        LocalTee(CANDIDATE),
    ]);
    let string = l.runtime_string();
    l.type_test(string, c);
    c.extend([
        I32Eqz,
        BrIf(0),
        LocalGet(QUERY),
        LocalGet(CANDIDATE),
        Call(virtual_call(S, "equalsIgnoreCase", EQ, l)?),
        I32Eqz,
        BrIf(0),
        LocalGet(P),
        LocalGet(CANDIDATE),
        Call(get),
        LocalSet(FOUND),
        End,
        End,
        End,
    ]);
    Ok(())
}

fn criterion<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let sub = virtual_call(S, "substring", "(II)Ljava/lang/String;", l)?;
    let tail = virtual_call(S, "substring", "(I)Ljava/lang/String;", l)?;
    let empty = virtual_call(S, "isEmpty", "()Z", l)?;
    let index = virtual_call(S, "indexOf", "(I)I", l)?;
    nonnull(KEY, l, c);
    nonnull(VALUE, l, c);
    c.extend([
        LocalGet(KEY),
        I32Const(46),
        Call(index),
        LocalTee(DOT),
        I32Const(0),
        I32LeS,
    ]);
    invalid("Invalid filter", l, c);
    c.extend([
        LocalGet(DOT),
        I32Const(1),
        I32Add,
        LocalSet(DOT),
        LocalGet(KEY),
        I32Const(0),
        LocalGet(DOT),
        Call(sub),
        LocalSet(PREFIX),
        I32Const(0),
        LocalSet(COMPOSITE),
        LocalGet(VALUE),
        Call(empty),
        If(E),
        LocalGet(KEY),
        LocalGet(DOT),
        Call(tail),
        LocalSet(ALGORITHM),
        Call(word("", l)),
        LocalTee(ATTR),
        LocalSet(SUFFIX),
        Else,
        LocalGet(KEY),
        I32Const(32),
        LocalGet(DOT),
        Call(virtual_call(S, "indexOf", "(II)I", l)?),
        LocalTee(SPACE),
        I32Const(0),
        I32LtS,
    ]);
    invalid("Invalid filter - need algorithm name", l, c);
    c.extend([
        LocalGet(KEY),
        LocalGet(DOT),
        LocalGet(SPACE),
        Call(sub),
        LocalSet(ALGORITHM),
        LocalGet(KEY),
        LocalGet(SPACE),
        I32Const(1),
        I32Add,
        Call(tail),
        Call(virtual_call(S, "trim", STR, l)?),
        LocalTee(ATTR),
        Call(empty),
    ]);
    invalid("Invalid filter - need attribute name", l, c);
    c.extend([
        Call(word(" ", l)),
        LocalGet(ATTR),
        Call(l.concatenate_strings(2)),
        LocalSet(SUFFIX),
    ]);
    if l.classes.target_release() >= 25 {
        for name in [
            "SupportedKeyClasses",
            "SupportedPaddings",
            "SupportedModes",
            "SupportedKeyFormats",
        ] {
            c.extend([
                LocalGet(COMPOSITE),
                LocalGet(ATTR),
                Call(word(name, l)),
                Call(virtual_call(S, "equalsIgnoreCase", EQ, l)?),
                I32Or,
                LocalSet(COMPOSITE),
            ]);
        }
        c.extend([
            LocalGet(COMPOSITE),
            LocalGet(VALUE),
            I32Const(124),
            Call(index),
            I32Const(0),
            I32GeS,
            I32And,
        ]);
        invalid("Invalid filter - composite values unsupported", l, c);
    }
    c.extend([End, LocalGet(ALGORITHM), Call(empty)]);
    invalid("Invalid filter - need service and algorithm", l, c);
    Ok(())
}

fn matches<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let eq = virtual_call(S, "equalsIgnoreCase", EQ, l)?;
    let parse = static_call(
        id,
        Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int),
        "parseInt",
        "(Ljava/lang/String;)I",
        l,
    )?;
    c.extend([
        LocalGet(PREFIX),
        LocalGet(ALGORITHM),
        LocalGet(SUFFIX),
        Call(l.concatenate_strings(3)),
    ]);
    property(l, c)?;
    c.extend([
        LocalGet(FOUND),
        RefIsNull,
        If(E),
        Call(word("Alg.Alias.", l)),
        LocalGet(PREFIX),
        LocalGet(ALGORITHM),
        Call(l.concatenate_strings(3)),
    ]);
    property(l, c)?;
    c.extend([
        LocalGet(FOUND),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(PREFIX),
        LocalGet(FOUND),
        LocalGet(SUFFIX),
        Call(l.concatenate_strings(3)),
    ]);
    property(l, c)?;
    c.extend([
        End,
        End,
        I32Const(0),
        LocalSet(MATCH),
        LocalGet(FOUND),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(VALUE),
        Call(virtual_call(S, "isEmpty", "()Z", l)?),
        If(E),
        I32Const(1),
        LocalSet(MATCH),
        Else,
        LocalGet(ATTR),
        Call(word("KeySize", l)),
        Call(eq),
        If(E),
        LocalGet(VALUE),
        Call(parse),
        LocalGet(FOUND),
        Call(parse),
        I32LeS,
        LocalSet(MATCH),
        Else,
        LocalGet(COMPOSITE),
        If(E),
    ]);
    for local in [FOUND, VALUE] {
        c.extend([
            Call(word("|", l)),
            LocalGet(local),
            Call(word("|", l)),
            Call(l.concatenate_strings(3)),
            LocalSet(CANDIDATE),
        ]);
        super::super::service::change_case(CANDIDATE, true, l, c)?;
    }
    c.extend([
        Call(virtual_call(
            S,
            "contains",
            "(Ljava/lang/CharSequence;)Z",
            l,
        )?),
        LocalSet(MATCH),
        Else,
        LocalGet(FOUND),
        LocalGet(VALUE),
        Call(eq),
        LocalSet(MATCH),
        End,
        End,
        End,
        End,
    ]);
    Ok(())
}

pub(super) fn search<R: Read + Seek>(
    id: u32,
    algorithm: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let a = l.classes.load("[Ljava/security/Provider;")?;
    let iter = Builtin::Collections(Collection::Iterator);
    let entry = Builtin::Collections(Collection::MapEntry);
    c.extend([
        Call(static_call(
            id,
            LOOKUP,
            "getProviders",
            "()[Ljava/security/Provider;",
            l,
        )?),
        LocalTee(PROVIDERS),
        cast(a),
        ArrayLen,
        LocalSet(COUNT),
    ]);
    if algorithm {
        c.push(Call(word("Alg.", l)));
        crate::wasm::bytecode::concat::object_string(1, l, c)?;
        c.push(Call(word(".", l)));
        crate::wasm::bytecode::concat::object_string(0, l, c)?;
        c.extend([Call(l.concatenate_strings(4)), LocalSet(KEY)]);
    } else {
        nonnull(0, l, c);
        let more = virtual_call(iter, "hasNext", "()Z", l)?;
        c.extend([
            LocalGet(0),
            Call(virtual_call(MAP, "entrySet", "()Ljava/util/Set;", l)?),
            Call(virtual_call(
                Builtin::Collections(Collection::Set),
                "iterator",
                "()Ljava/util/Iterator;",
                l,
            )?),
            LocalTee(IT),
            Call(more),
            I32Eqz,
            If(E),
            RefNull(NULL_REF),
            Return,
            End,
            Loop(E),
            LocalGet(IT),
            Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
            LocalTee(1),
            Call(virtual_call(entry, "getKey", "()Ljava/lang/Object;", l)?),
            LocalSet(KEY),
            LocalGet(1),
            Call(virtual_call(entry, "getValue", "()Ljava/lang/Object;", l)?),
            LocalSet(VALUE),
        ]);
        criterion(l, c)?;
    }
    c.extend([
        I32Const(0),
        LocalSet(KEPT),
        I32Const(0),
        LocalSet(INDEX),
        Block(E),
        Loop(E),
        LocalGet(INDEX),
        LocalGet(COUNT),
        I32GeU,
        BrIf(1),
        LocalGet(PROVIDERS),
        cast(a),
        LocalGet(INDEX),
        ArrayGet(a),
        LocalSet(P),
    ]);
    if algorithm {
        c.push(LocalGet(KEY));
        property(l, c)?;
        c.extend([
            LocalGet(FOUND),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(FOUND),
            Return,
            End,
        ]);
    } else {
        matches(id, l, c)?;
        c.extend([
            LocalGet(MATCH),
            If(E),
            LocalGet(PROVIDERS),
            cast(a),
            LocalGet(KEPT),
            LocalGet(P),
            ArraySet(a),
            LocalGet(KEPT),
            I32Const(1),
            I32Add,
            LocalSet(KEPT),
            End,
        ]);
    }
    c.extend([
        LocalGet(INDEX),
        I32Const(1),
        I32Add,
        LocalSet(INDEX),
        Br(0),
        End,
        End,
    ]);
    if algorithm {
        c.push(RefNull(NULL_REF));
    } else {
        c.extend([
            LocalGet(KEPT),
            LocalTee(COUNT),
            I32Eqz,
            If(E),
            RefNull(NULL_REF),
            Return,
            End,
            LocalGet(IT),
            Call(virtual_call(iter, "hasNext", "()Z", l)?),
            BrIf(0),
            End,
            LocalGet(COUNT),
            ArrayNewDefault(a),
            LocalTee(1),
            cast(a),
            I32Const(0),
            LocalGet(PROVIDERS),
            cast(a),
            I32Const(0),
            LocalGet(COUNT),
            ArrayCopy {
                array_type_index_dst: a,
                array_type_index_src: a,
            },
            LocalGet(1),
        ]);
    }
    let mut locals = vec![PAYLOAD; COUNT as usize - if algorithm { 2 } else { 1 }];
    locals.extend([ValType::I32; 7]);
    Ok(locals)
}
