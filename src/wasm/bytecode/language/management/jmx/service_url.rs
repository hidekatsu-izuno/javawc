//! JMXServiceURL stores immutable components and the rendered URL on the guest.
use super::{Class, Class::ServiceUrl, builtin};
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        arrays::ARRAY_HEAP,
        concat::word,
        crypto,
        documents::{cast, field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        http,
        instant::static_call,
        link::Linker,
        standard,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

const URL: Builtin = builtin(ServiceUrl);
const STR: &str = "()Ljava/lang/String;";
const TEXT: &str = "(Ljava/lang/String;)V";
const PARTS: &str = "(Ljava/lang/String;Ljava/lang/String;I)V";
const WITH_PATH: &str = "(Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    New(u32),
    Get(u32),
    Hash,
    Equals,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (ServiceUrl,"<init>",TEXT|PARTS|WITH_PATH)=>Self::New(match descriptor{TEXT=>1,PARTS=>3,_=>4}),
        (ServiceUrl,"getProtocol",STR)=>Self::Get(0),
        (ServiceUrl,"getHost",STR)=>Self::Get(1),
        (ServiceUrl,"getURLPath",STR)=>Self::Get(2),
        (ServiceUrl,"toString",STR)=>Self::Get(3),
        (ServiceUrl,"getPort","()I")=>Self::Get(4),
        (ServiceUrl,"equals","(Ljava/lang/Object;)Z")=>Self::Equals,
        (ServiceUrl,"hashCode","()I")=>Self::Hash,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::New(n) => return initialize(class, n, l, c),
            Self::Get(slot) => field(class, slot, 0, c),
            Self::Hash => c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(URL, "toString", STR, l)?),
                W::Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
            ]),
            Self::Equals => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                for name in ["getProtocol", "getHost", "getPort", "getURLPath"] {
                    let get =
                        virtual_call(URL, name, if name == "getPort" { "()I" } else { STR }, l)?;
                    c.extend([W::LocalGet(1), W::Call(get), W::LocalGet(0), W::Call(get)]);
                    c.push(match name {
                        "getURLPath" => W::Call(l.string_equals()),
                        "getPort" => W::I32Eq,
                        _ => W::Call(virtual_call(
                            Builtin::String,
                            "equalsIgnoreCase",
                            "(Ljava/lang/String;)Z",
                            l,
                        )?),
                    });
                    c.extend([
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                c.push(W::I32Const(1));
            }
        }
        Ok(vec![])
    }
}

fn initialize<R: Read + Seek>(
    class: u32,
    n: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = l.classes.load("[C")?;
    let string = l.runtime_string();
    if n == 1 {
        nonnull(1, l, c);
        c.extend(standard::text(1, string, chars));
        c.extend([
            W::RefNull(ARRAY_HEAP),
            W::I32Const(0),
            W::RefNull(ARRAY_HEAP),
        ]);
    } else {
        let inet = Builtin::Http(http::Class::InetAddress);
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Call(word("jmxmp", l)),
            W::LocalSet(1),
            W::End,
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Call(static_call(
                class,
                inet,
                "getLocalHost",
                "()Ljava/net/InetAddress;",
                l,
            )?),
            W::Call(virtual_call(inet, "getHostName", STR, l)?),
            W::LocalSet(2),
            W::End,
        ]);
        c.extend(standard::text(1, string, chars));
        c.extend(standard::text(2, string, chars));
        c.push(W::LocalGet(3));
        if n == 4 {
            c.extend([
                W::LocalGet(4),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Call(word("", l)),
                W::LocalSet(4),
                W::End,
            ]);
            c.extend(standard::text(4, string, chars));
        } else {
            c.push(W::RefNull(ARRAY_HEAP));
        }
    }
    let base = n + 1;
    let port = base + 4;
    c.push(W::Call(l.import(Import::JmxServiceUrl)));
    c.extend((base..=port).rev().map(W::LocalSet));
    let malformed = l.exception(Builtin::MalformedURLException);
    c.extend([
        W::LocalGet(port),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(base),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(base),
        W::LocalGet(port),
        W::I32Const(-2),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let unknown = l.exception(Builtin::Crypto(crypto::Class::UnknownHostException));
    c.extend(exceptions::new_throwable(
        malformed,
        W::StructNewDefault(unknown),
        W::LocalGet(base),
        true,
    ));
    c.extend([W::Throw(exceptions::TAG), W::End]);
    exceptions::throw_new_with_message(malformed, W::LocalGet(base), c);
    c.push(W::End);
    for slot in 0..=4 {
        c.extend([W::LocalGet(0), cast(class), W::LocalGet(base + slot)]);
        if slot != 4 {
            c.extend([cast(chars), W::StructNew(string)]);
        }
        c.push(W::StructSet {
            struct_type_index: class,
            field_index: slot,
        });
    }
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
