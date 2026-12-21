//! Public diagnostic views of security domains, code sources and permissions.
use super::{Builtin, Class, Linker, PAYLOAD, field, virtual_call};
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    concat::word,
    crypto,
    documents::{cast, nonnull},
    exceptions,
    instant::static_call,
    streams,
};
use W::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const TEXT: &str = "()Ljava/lang/String;";
const E: BlockType = BlockType::Empty;
const SB: Builtin = Builtin::StringBuilder;
const PERMS: Builtin = Builtin::SecurityDomain(Class::PermissionCollection);
const ENUM: Builtin = Builtin::Collections(Collection::Enumeration);
type Code = Vec<W<'static>>;
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Source,
    Domain,
    Permissions,
    Stream,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (Class::CodeSource,"toString",TEXT)=>Self::Source,
        (Class::ProtectionDomain,"toString",TEXT)=>Self::Domain,
        (Class::PermissionCollection,"toString",TEXT)=>Self::Permissions,
        (Class::PermissionCollection,"elementsAsStream","()Ljava/util/stream/Stream;")=>Self::Stream,
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::Stream) {
            c.extend([
                LocalGet(0),
                Call(virtual_call(
                    PERMS,
                    "elements",
                    "()Ljava/util/Enumeration;",
                    l,
                )?),
                Call(virtual_call(
                    ENUM,
                    "asIterator",
                    "()Ljava/util/Iterator;",
                    l,
                )?),
                I32Const(0x500),
                I32Const(0x100),
                LocalGet(0),
                Call(virtual_call(PERMS, "isReadOnly", "()Z", l)?),
                Select,
                Call(static_call(
                    class,
                    Builtin::Collections(Collection::Spliterators),
                    "spliteratorUnknownSize",
                    "(Ljava/util/Iterator;I)Ljava/util/Spliterator;",
                    l,
                )?),
                I32Const(0),
                Call(static_call(
                    class,
                    Builtin::Streams(streams::Class::StreamSupport),
                    "stream",
                    "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;",
                    l,
                )?),
            ]);
            return Ok(vec![]);
        }
        let (builder, init) = collections::constructor(class, SB, "()V", l)?;
        let append = virtual_call(
            SB,
            "append",
            "(Ljava/lang/Object;)Ljava/lang/StringBuilder;",
            l,
        )?;
        let literal = |s: &str, l: &mut Linker<R>, c: &mut Code| {
            c.extend([LocalGet(1), Call(word(s, l)), Call(append), Drop])
        };
        let member = |slot, c: &mut Code| {
            c.push(LocalGet(1));
            field(class, slot, 0, c);
            c.extend([Call(append), Drop]);
        };
        c.extend([StructNewDefault(builder), LocalTee(1), Call(init)]);
        match self {
            Self::Stream => unreachable!(),
            Self::Source => {
                literal("(", l, c);
                member(0, c);
                c.push(Block(E));
                for (slot, desc) in [
                    (1, "[Ljava/security/cert/Certificate;"),
                    (2, "[Ljava/security/CodeSigner;"),
                ] {
                    let a = l.classes.load(desc)?;
                    field(class, slot, 0, c);
                    c.extend([
                        LocalTee(2),
                        RefIsNull,
                        I32Eqz,
                        If(E),
                        LocalGet(2),
                        cast(a),
                        ArrayLen,
                        LocalTee(4),
                        If(E),
                        Loop(E),
                    ]);
                    literal(" ", l, c);
                    c.extend([
                        LocalGet(1),
                        LocalGet(2),
                        cast(a),
                        LocalGet(3),
                        ArrayGet(a),
                        Call(append),
                        Drop,
                        LocalGet(3),
                        I32Const(1),
                        I32Add,
                        LocalTee(3),
                        LocalGet(4),
                        I32LtU,
                        BrIf(0),
                        End,
                        Br(2),
                        End,
                        End,
                    ]);
                }
                literal(" <no signer certificates>", l, c);
                c.push(End);
                literal(")", l, c);
            }
            Self::Domain => {
                literal("ProtectionDomain  ", l, c);
                member(0, c);
                literal("\n ", l, c);
                member(1, c);
                literal("\n ", l, c);
                let a = l.classes.load("[Ljava/security/Principal;")?;
                field(class, 3, 0, c);
                c.extend([
                    LocalTee(2),
                    RefIsNull,
                    If(BlockType::Result(ValType::I32)),
                    I32Const(0),
                    Else,
                    LocalGet(2),
                    cast(a),
                    ArrayLen,
                    End,
                    LocalTee(4),
                    If(E),
                ]);
                literal("(principals ", l, c);
                c.extend([
                    Loop(E),
                    LocalGet(2),
                    cast(a),
                    LocalGet(3),
                    ArrayGet(a),
                    LocalSet(5),
                ]);
                nonnull(5, l, c);
                c.extend([
                    LocalGet(1),
                    LocalGet(5),
                    Call(virtual_call(
                        Builtin::Object,
                        "getClass",
                        "()Ljava/lang/Class;",
                        l,
                    )?),
                    Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
                    Call(append),
                    Drop,
                ]);
                literal(" \"", l, c);
                c.extend([
                    LocalGet(1),
                    LocalGet(5),
                    Call(virtual_call(
                        Builtin::Crypto(crypto::Class::Principal),
                        "getName",
                        TEXT,
                        l,
                    )?),
                    Call(append),
                    Drop,
                ]);
                literal("\"", l, c);
                c.extend([
                    LocalGet(3),
                    I32Const(1),
                    I32Add,
                    LocalTee(3),
                    LocalGet(4),
                    I32LtU,
                    If(E),
                ]);
                literal(",\n", l, c);
                c.extend([Br(1), End, End]);
                literal(")\n", l, c);
                c.push(Else);
                literal("<no principals>", l, c);
                c.push(End);
                literal("\n ", l, c);
                member(2, c);
                literal("\n", l, c);
            }
            Self::Permissions => {
                let parent = l
                    .special_call(
                        class,
                        &MethodRef {
                            class: "java/lang/Object".into(),
                            name: "toString".into(),
                            descriptor: TEXT.into(),
                        },
                        false,
                    )?
                    .0;
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(
                        PERMS,
                        "elements",
                        "()Ljava/util/Enumeration;",
                        l,
                    )?),
                    LocalSet(2),
                    LocalGet(1),
                    LocalGet(0),
                    Call(parent),
                    Call(append),
                    Drop,
                ]);
                literal(" (\n", l, c);
                c.extend([
                    Block(E),
                    Loop(E),
                    LocalGet(2),
                    Call(virtual_call(ENUM, "hasMoreElements", "()Z", l)?),
                    I32Eqz,
                    BrIf(1),
                ]);
                exceptions::open_catch(c);
                literal(" ", l, c);
                c.extend([
                    LocalGet(2),
                    Call(virtual_call(
                        ENUM,
                        "nextElement",
                        "()Ljava/lang/Object;",
                        l,
                    )?),
                    LocalSet(5),
                ]);
                nonnull(5, l, c);
                c.extend([LocalGet(1), LocalGet(5), Call(append), Drop]);
                literal("\n", l, c);
                c.push(Br(2));
                exceptions::close_catch(c);
                c.push(LocalTee(5));
                let missing = l.exception(Builtin::NoSuchElementException);
                l.type_test(missing, c);
                c.extend([BrIf(0), LocalGet(5), Throw(exceptions::TAG), End, End]);
                literal(")\n", l, c);
            }
        }
        c.extend([LocalGet(1), Call(virtual_call(SB, "toString", TEXT, l)?)]);
        Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, PAYLOAD])
    }
}
