use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{PROTECTED, PUBLIC, SYNCHRONIZED};

use super::super::{
    Body, concat, crypto,
    documents::{field, virtual_call},
    exceptions::Builtin,
    link::Linker,
};
use super::StreamMethod;

pub(in crate::wasm::bytecode) const IN: u32 = 0;
pub(in crate::wasm::bytecode) const DIGEST: u32 = 1;
const ON: u32 = 2;

const DIGEST_CLASS: Builtin = Builtin::Crypto(crypto::Class::MessageDigest);
const SINGLE: &str = "()I";
const RANGE: &str = "([BII)I";
const SET_DIGEST: &str = "(Ljava/security/MessageDigest;)V";
const TEXT: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Forward {
        name: &'static str,
        descriptor: &'static str,
        arguments: u32,
    },
    ReadArray,
    ReadDigest(bool),
    GetDigest,
    SetDigest,
    On,
    Describe,
}

impl Method {
    const FILTER: &[(&str, &str, Self)] = &[
        ("<init>", "(Ljava/io/InputStream;)V", Self::Init(false)),
        (
            "read",
            SINGLE,
            Self::Forward {
                name: "read",
                descriptor: SINGLE,
                arguments: 0,
            },
        ),
        ("read", "([B)I", Self::ReadArray),
        (
            "read",
            RANGE,
            Self::Forward {
                name: "read",
                descriptor: RANGE,
                arguments: 3,
            },
        ),
        (
            "skip",
            "(J)J",
            Self::Forward {
                name: "skip",
                descriptor: "(J)J",
                arguments: 1,
            },
        ),
        (
            "available",
            SINGLE,
            Self::Forward {
                name: "available",
                descriptor: SINGLE,
                arguments: 0,
            },
        ),
        (
            "close",
            "()V",
            Self::Forward {
                name: "close",
                descriptor: "()V",
                arguments: 0,
            },
        ),
        (
            "mark",
            "(I)V",
            Self::Forward {
                name: "mark",
                descriptor: "(I)V",
                arguments: 1,
            },
        ),
        (
            "reset",
            "()V",
            Self::Forward {
                name: "reset",
                descriptor: "()V",
                arguments: 0,
            },
        ),
        (
            "markSupported",
            "()Z",
            Self::Forward {
                name: "markSupported",
                descriptor: "()Z",
                arguments: 0,
            },
        ),
    ];
    const HASH: &[(&str, &str, Self)] = &[
        (
            "<init>",
            "(Ljava/io/InputStream;Ljava/security/MessageDigest;)V",
            Self::Init(true),
        ),
        ("read", SINGLE, Self::ReadDigest(false)),
        ("read", RANGE, Self::ReadDigest(true)),
        (
            "getMessageDigest",
            "()Ljava/security/MessageDigest;",
            Self::GetDigest,
        ),
        ("setMessageDigest", SET_DIGEST, Self::SetDigest),
        ("on", "(Z)V", Self::On),
        ("toString", TEXT, Self::Describe),
    ];

    fn operations(builtin: Builtin) -> &'static [(&'static str, &'static str, Self)] {
        if builtin == Builtin::DigestInputStream {
            Self::HASH
        } else {
            Self::FILTER
        }
    }

    pub fn find(builtin: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        Self::operations(builtin)
            .iter()
            .find_map(|&(n, d, method)| ((n, d) == (name, descriptor)).then_some(method))
    }

    pub fn signatures(builtin: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operations(builtin)
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Init(false) => PROTECTED,
            Self::Forward {
                name: "mark" | "reset",
                ..
            } => PUBLIC | SYNCHRONIZED,
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Init(digest) => {
                store(class, IN, W::LocalGet(1), &mut code);
                if digest {
                    store(class, ON, W::I32Const(1), &mut code);
                    let set = virtual_call(
                        Builtin::DigestInputStream,
                        "setMessageDigest",
                        SET_DIGEST,
                        linker,
                    )?;
                    code.extend([W::LocalGet(0), W::LocalGet(2), W::Call(set)]);
                }
                Vec::new()
            }
            Self::Forward {
                name,
                descriptor,
                arguments,
            } => {
                field(class, IN, 0, &mut code);
                code.extend((1..=arguments).map(W::LocalGet));
                code.push(W::Call(virtual_call(
                    Builtin::InputStream,
                    name,
                    descriptor,
                    linker,
                )?));
                Vec::new()
            }
            Self::ReadArray => {
                return StreamMethod::ReadArray.emit(Builtin::InputStream, class, linker, code);
            }
            Self::ReadDigest(range) => {
                let count = if range { 4 } else { 1 };
                field(class, IN, 0, &mut code);
                code.extend((1..count).map(W::LocalGet));
                let read = virtual_call(
                    Builtin::InputStream,
                    "read",
                    if range { RANGE } else { SINGLE },
                    linker,
                )?;
                code.extend([W::Call(read), W::LocalSet(count)]);
                field(class, ON, 0, &mut code);
                code.extend([
                    W::LocalGet(count),
                    W::I32Const(-1),
                    W::I32Ne,
                    W::I32And,
                    W::If(BlockType::Empty),
                ]);
                field(class, DIGEST, 0, &mut code);
                if range {
                    code.extend([W::LocalGet(1), W::LocalGet(2)]);
                }
                let update = virtual_call(
                    DIGEST_CLASS,
                    "update",
                    if range { "([BII)V" } else { "(B)V" },
                    linker,
                )?;
                code.push(W::LocalGet(count));
                if !range {
                    code.push(W::I32Extend8S);
                }
                code.extend([W::Call(update), W::End, W::LocalGet(count)]);
                vec![ValType::I32]
            }
            Self::GetDigest => {
                field(class, DIGEST, 0, &mut code);
                Vec::new()
            }
            Self::SetDigest => {
                store(class, DIGEST, W::LocalGet(1), &mut code);
                Vec::new()
            }
            Self::On => {
                store(class, ON, W::LocalGet(1), &mut code);
                Vec::new()
            }
            Self::Describe => {
                code.push(W::Call(concat::word("[Digest Input Stream] ", linker)));
                field(class, DIGEST, 0, &mut code);
                let stringify = virtual_call(DIGEST_CLASS, "toString", TEXT, linker)?;
                code.extend([W::Call(stringify), W::Call(linker.concatenate_strings(2))]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn store(class: u32, field_index: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index,
        },
    ]);
}
