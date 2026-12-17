//! Runtime.Version stores its original spelling and a numeric array. The
//! last five entries describe the unpadded count, pre, build and optional.
use super::*;
use crate::wasm::bytecode::{
    collections,
    documents::{cast, field, nonnull, virtual_call},
    http,
    link::NULL_REF,
};
use layer::factory;
const VERSION: Builtin = Builtin::Language(Class::RuntimeVersion);
const OPTIONAL: Builtin = Builtin::Http(http::Class::Optional);
const LIST: Builtin = Builtin::Collections(collections::Class::List);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Action {
    Numbers,
    Pre,
    Build,
    Optional,
    Hash,
    Compare,
    Ignore,
    Bridge,
    Equal,
    EqualIgnore,
}

fn trailer(array: u32, from_end: i32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(1),
        cast(array),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::I32Const(from_end),
        W::I32Sub,
        W::ArrayGet(array),
    ]);
}

impl Action {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use Action::*;
        match self {
            Compare | Ignore | Bridge | Equal | EqualIgnore => {
                if matches!(self, Equal | EqualIgnore | Bridge) {
                    c.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(class)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    if matches!(self, Bridge) {
                        nonnull(1, l, c);
                        c.extend(exceptions::throw_new(
                            l.exception(Builtin::ClassCastException),
                        ));
                    } else {
                        c.extend([W::I32Const(0), W::Return]);
                    }
                    c.push(W::End);
                } else {
                    nonnull(1, l, c);
                }
                let chars = l.classes.load("[C")?;
                for obj in 0..2 {
                    field(class, 0, obj, c);
                    c.extend(standard::backing(l.runtime_string(), chars));
                }
                let mode = match self {
                    Ignore => 1,
                    Equal => 2,
                    EqualIgnore => 3,
                    _ => 0,
                };
                c.extend([
                    W::I32Const(mode),
                    W::Call(l.import(Import::CompareRuntimeVersions)),
                ]);
                Ok(vec![])
            }
            Hash => {
                c.push(W::I32Const(1));
                for (name, desc, owner) in [
                    ("version", "()Ljava/util/List;", LIST),
                    ("pre", "()Ljava/util/Optional;", OPTIONAL),
                    ("build", "()Ljava/util/Optional;", OPTIONAL),
                    ("optional", "()Ljava/util/Optional;", OPTIONAL),
                ] {
                    c.extend([
                        W::I32Const(17),
                        W::I32Mul,
                        W::LocalGet(0),
                        W::Call(virtual_call(VERSION, name, desc, l)?),
                        W::Call(virtual_call(owner, "hashCode", "()I", l)?),
                        W::I32Add,
                    ]);
                }
                Ok(vec![])
            }
            Numbers => {
                let a = l.classes.load("[I")?;
                let objects = l.classes.load("[Ljava/lang/Object;")?;
                field(class, 1, 0, c);
                c.push(W::LocalSet(1));
                trailer(a, 5, c);
                c.extend([
                    W::LocalTee(2),
                    W::ArrayNewDefault(objects),
                    W::LocalSet(3),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(4),
                    W::LocalGet(2),
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(3),
                    cast(objects),
                    W::LocalGet(4),
                    W::LocalGet(1),
                    cast(a),
                    W::LocalGet(4),
                    W::ArrayGet(a),
                    W::Call(l.wrapper_factory(Primitive::Int)),
                    W::ArraySet(objects),
                    W::LocalGet(4),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(4),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(3),
                    W::Call(factory(
                        LIST,
                        "of",
                        "([Ljava/lang/Object;)Ljava/util/List;",
                        l,
                    )?),
                ]);
                Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, ValType::I32])
            }
            Pre | Build | Optional => {
                let a = l.classes.load("[I")?;
                field(class, 1, 0, c);
                c.push(W::LocalSet(1));
                trailer(
                    a,
                    match self {
                        Pre => 4,
                        Build => 2,
                        _ => 1,
                    },
                    c,
                );
                c.extend([
                    W::LocalTee(2),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                ]);
                if matches!(self, Build) {
                    c.extend([W::LocalGet(2), W::Call(l.wrapper_factory(Primitive::Int))]);
                } else {
                    field(class, 0, 0, c);
                    c.push(W::LocalGet(2));
                    let desc = if matches!(self, Pre) {
                        trailer(a, 3, c);
                        "(II)Ljava/lang/String;"
                    } else {
                        "(I)Ljava/lang/String;"
                    };
                    c.push(W::Call(virtual_call(
                        Builtin::String,
                        "substring",
                        desc,
                        l,
                    )?));
                }
                c.extend([
                    W::End,
                    W::Call(factory(
                        OPTIONAL,
                        "ofNullable",
                        "(Ljava/lang/Object;)Ljava/util/Optional;",
                        l,
                    )?),
                ]);
                Ok(vec![PAYLOAD, ValType::I32])
            }
        }
    }
}
