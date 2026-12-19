//! JDBC interfaces and their standard default method bodies.

use std::{
    collections::BTreeMap,
    io::{Read, Seek},
    sync::LazyLock,
};

use anyhow::{Context, Result, bail};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, INTERFACE, PUBLIC};

use super::super::{
    concat::word,
    documents::virtual_call,
    exceptions,
    link::{Linker, NULL_REF},
};
use super::{Builtin, Class};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::wasm::bytecode) struct Contract(&'static str);

struct Definition {
    since: u16,
    parents: Vec<&'static str>,
    methods: Vec<Declaration>,
}

#[derive(Clone)]
struct Declaration {
    name: &'static str,
    descriptor: &'static str,
    since: u16,
    flags: u16,
    signature: Option<&'static str>,
    exceptions: Vec<&'static str>,
    behavior: Behavior,
}

#[derive(Clone, Copy)]
enum Behavior {
    Abstract,
    Empty,
    False,
    ZeroLong,
    Throw(&'static str, Option<&'static str>),
    QuoteLiteral(bool),
    QuoteIdentifier,
    IsSimpleIdentifier,
}

pub(in crate::wasm::bytecode) const ACCESS: u16 = PUBLIC | INTERFACE | ABSTRACT;

static CONTRACTS: LazyLock<BTreeMap<&'static str, Definition>> = LazyLock::new(|| {
    static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let methods = TEXT.get_or_init(|| {
        crate::wasm::bytecode::declarations::read_compiler_table("jdbc-contracts.tsv")
    });
    let mut definitions = BTreeMap::new();
    for line in methods.lines().filter(|line| !line.starts_with('#')) {
        let columns: Vec<_> = line.split('\t').collect();
        match columns.as_slice() {
            ["C", name, since, parents] => {
                definitions.insert(
                    *name,
                    Definition {
                        since: since.parse().expect("JDBC class version"),
                        parents: list(parents),
                        methods: Vec::new(),
                    },
                );
            }
            [
                "M",
                owner,
                name,
                descriptor,
                since,
                flags,
                signature,
                exceptions,
                behavior,
            ] => {
                let behavior = match *behavior {
                    "abstract" => Behavior::Abstract,
                    "void" => Behavior::Empty,
                    "false" => Behavior::False,
                    "zeroLong" => Behavior::ZeroLong,
                    "other" => match *name {
                        "enquoteLiteral" => Behavior::QuoteLiteral(false),
                        "enquoteNCharLiteral" => Behavior::QuoteLiteral(true),
                        "enquoteIdentifier" => Behavior::QuoteIdentifier,
                        "isSimpleIdentifier" => Behavior::IsSimpleIdentifier,
                        _ => panic!("no default body for {owner}.{name}"),
                    },
                    thrown => {
                        let (class, message) = thrown
                            .strip_prefix("throw:")
                            .and_then(|value| value.split_once(':'))
                            .expect("JDBC default exception");
                        Behavior::Throw(class, (message != "-").then_some(message))
                    }
                };
                definitions
                    .get_mut(owner)
                    .expect("JDBC method owner")
                    .methods
                    .push(Declaration {
                        name,
                        descriptor,
                        since: since.parse().expect("JDBC method version"),
                        flags: u16::from_str_radix(flags, 16).expect("JDBC method flags"),
                        signature: (*signature != "-").then_some(*signature),
                        exceptions: list(exceptions),
                        behavior,
                    });
            }
            _ => panic!("invalid JDBC declaration"),
        }
    }
    definitions
});

fn list(value: &'static str) -> Vec<&'static str> {
    if value == "-" {
        Vec::new()
    } else {
        value.split(',').collect()
    }
}

impl Contract {
    pub(in crate::wasm::bytecode) fn builtins() -> impl Iterator<Item = Builtin> {
        CONTRACTS
            .keys()
            .map(|&name| Builtin::Sql(Class::Contract(Self(name))))
    }

    pub fn name(self) -> &'static str {
        self.0
    }

    pub fn since(self) -> u16 {
        CONTRACTS[self.0].since
    }

    pub fn interfaces(self) -> Vec<Builtin> {
        CONTRACTS[self.0]
            .parents
            .iter()
            .map(|name| Builtin::by_name(name).expect("JDBC superinterface"))
            .collect()
    }

    pub fn signatures(self) -> impl Iterator<Item = (&'static str, &'static str)> {
        CONTRACTS[self.0]
            .methods
            .iter()
            .map(|method| (method.name, method.descriptor))
    }

    pub fn method(self, name: &str, descriptor: &str) -> Option<Method> {
        declaration(self.0, name, descriptor).map(Method)
    }
}

fn declaration(owner: &str, name: &str, descriptor: &str) -> Option<&'static Declaration> {
    let methods = &CONTRACTS.get(owner)?.methods;
    let index = methods
        .binary_search_by_key(&(name, descriptor), |entry| (entry.name, entry.descriptor))
        .ok()?;
    Some(&methods[index])
}

pub(in crate::wasm::bytecode) fn signature(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static str> {
    declaration(owner, name, descriptor)?.signature
}

pub(in crate::wasm::bytecode) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    Some(declaration(owner, name, descriptor)?.exceptions.as_slice())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Method(&'static Declaration);

impl Method {
    pub fn since(self) -> u16 {
        self.0.since
    }

    pub fn access(self) -> u16 {
        self.0.flags
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self.0.behavior {
            Behavior::Abstract => bail!("abstract JDBC method {}", self.0.name),
            Behavior::Empty => {}
            Behavior::False => code.push(W::I32Const(0)),
            Behavior::ZeroLong => code.push(W::I64Const(0)),
            Behavior::Throw(owner, message) => {
                let exception = Builtin::by_name(owner).context("JDBC default exception class")?;
                if let Some(message) = message {
                    raise(exception, message, linker, code);
                } else {
                    code.extend(exceptions::throw_new(linker.exception(exception)));
                }
            }
            Behavior::QuoteLiteral(national) => quote_literal(national, linker, code)?,
            Behavior::QuoteIdentifier => return identifier(true, linker, code),
            Behavior::IsSimpleIdentifier => return identifier(false, linker, code),
        }
        Ok(Vec::new())
    }
}

fn quote_literal<R: Read + Seek>(
    national: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let replace = virtual_call(
        Builtin::String,
        "replace",
        "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/lang/String;",
        linker,
    )?;
    let single = word("'", linker);
    let double = word("''", linker);
    let prefix = if national { word("N'", linker) } else { single };
    code.extend([
        W::Call(prefix),
        W::LocalGet(1),
        W::Call(single),
        W::Call(double),
        W::Call(replace),
        W::Call(single),
        W::Call(linker.concatenate_strings(3)),
    ]);
    Ok(())
}

fn identifier<R: Read + Seek>(
    quote: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
    let matches = virtual_call(Builtin::String, "matches", "(Ljava/lang/String;)Z", linker)?;
    let simple = word("[a-zA-Z][a-zA-Z0-9_]*", linker);
    let size = if quote { 3 } else { 2 };
    code.extend([
        W::LocalGet(1),
        W::Call(length),
        W::LocalTee(size),
        W::I32Eqz,
        W::LocalGet(size),
        W::I32Const(128),
        W::I32GtU,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    if quote {
        invalid_identifier(linker, code);
    } else {
        code.extend([W::I32Const(0), W::Return]);
    }
    code.extend([W::End, W::LocalGet(1), W::Call(simple), W::Call(matches)]);
    if quote {
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Return,
            W::End,
            W::Else,
        ]);
        let wrapped = word("^\".+\"$", linker);
        let substring = virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            linker,
        )?;
        code.extend([
            W::LocalGet(1),
            W::Call(wrapped),
            W::Call(matches),
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::I32Const(1),
            W::LocalGet(size),
            W::I32Const(1),
            W::I32Sub,
            W::Call(substring),
            W::LocalSet(1),
            W::End,
        ]);
        let valid = word("[^\\x00\"]+", linker);
        code.extend([
            W::LocalGet(1),
            W::Call(valid),
            W::Call(matches),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        invalid_identifier(linker, code);
        code.extend([W::End, W::End]);
        let delimiter = word("\"", linker);
        code.extend([
            W::Call(delimiter),
            W::LocalGet(1),
            W::Call(delimiter),
            W::Call(linker.concatenate_strings(3)),
        ]);
    }
    Ok(vec![ValType::I32])
}

fn invalid_identifier<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    raise(Builtin::Sql(Class::Exception), "Invalid name", linker, code);
}

fn raise<R: Read + Seek>(
    exception: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let message = W::Call(word(message, linker));
    let class = linker.exception(exception);
    if matches!(exception, Builtin::Sql(_)) {
        let [cause, suppressed, message, flags, trace, allocate] =
            exceptions::new_throwable(class, W::RefNull(NULL_REF), message, false);
        code.extend([
            cause,
            suppressed,
            message,
            flags,
            trace,
            W::RefNull(NULL_REF),
            W::I32Const(0),
            W::RefNull(NULL_REF),
            allocate,
            W::Throw(exceptions::TAG),
        ]);
    } else {
        exceptions::throw_new_with_message(class, message, code);
    }
}
