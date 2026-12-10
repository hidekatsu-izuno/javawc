//! Comparator factories for naturally ordered, custom, and primitive keys.

mod composition;
pub(in crate::wasm::bytecode) mod order;

use super::{
    BlockType, Builtin, Class as LanguageClass, HeapType, Linker, MethodRef, PAYLOAD, Primitive,
    Read, Result, STATIC, Seek, ValType, W,
};
use crate::java::classfile::{PRIVATE, PUBLIC};
use crate::wasm::bytecode::{
    documents::{nonnull, virtual_call},
    link::NULL_REF,
    sam::{COMPARABLE, COMPARATOR, FUNCTION, Sam},
};

type Class = Builtin;

const ADAPTER: Builtin = Builtin::Language(LanguageClass::KeyComparator);
const COMPARATOR_TYPE: Builtin = Builtin::Sam(COMPARATOR);
const APPLY: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";

pub(in crate::wasm::bytecode) fn compare_for_search<R: Read + Seek>(
    element: u32,
    key: u32,
    comparator: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if let Some(comparator) = comparator {
        let compare = virtual_call(
            COMPARATOR_TYPE,
            "compare",
            "(Ljava/lang/Object;Ljava/lang/Object;)I",
            linker,
        )?;
        code.extend([
            W::LocalGet(comparator),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(comparator),
            W::LocalGet(element),
            W::LocalGet(key),
            W::Call(compare),
            W::Else,
        ]);
    }
    let owner = Builtin::Sam(COMPARABLE);
    let class = linker.classes.load_builtin(owner);
    let compare = virtual_call(owner, "compareTo", "(Ljava/lang/Object;)I", linker)?;
    code.push(W::LocalGet(element));
    linker.checked_cast(class, element, code);
    code.extend([W::LocalGet(key), W::Call(compare)]);
    if comparator.is_some() {
        code.push(W::End);
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Key {
    Reference,
    Int,
    Long,
    Double,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory(Key, bool),
    Compare,
    Composition(composition::Method),
    Order(Builtin, order::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] builtin, name, descriptor => Self;
        (COMPARATOR_TYPE, "comparing", "(Ljava/util/function/Function;)Ljava/util/Comparator;") => Self::Factory(Key::Reference, false),
        (COMPARATOR_TYPE, "comparing", "(Ljava/util/function/Function;Ljava/util/Comparator;)Ljava/util/Comparator;") => Self::Factory(Key::Reference, true),
        (COMPARATOR_TYPE, "comparingInt", "(Ljava/util/function/ToIntFunction;)Ljava/util/Comparator;") => Self::Factory(Key::Int, false),
        (COMPARATOR_TYPE, "comparingLong", "(Ljava/util/function/ToLongFunction;)Ljava/util/Comparator;") => Self::Factory(Key::Long, false),
        (COMPARATOR_TYPE, "comparingDouble", "(Ljava/util/function/ToDoubleFunction;)Ljava/util/Comparator;") => Self::Factory(Key::Double, false),
        (ADAPTER, "compare", "(Ljava/lang/Object;Ljava/lang/Object;)I") => Self::Compare,
    }

    pub(super) fn find(builtin: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(builtin, name, descriptor)
            .or_else(|| {
                composition::Method::operation(builtin, name, descriptor).map(Self::Composition)
            })
            .or_else(|| {
                order::Method::operation(builtin, name, descriptor)
                    .map(|method| Self::Order(builtin, method))
            })
    }

    pub(super) fn signatures(
        builtin: Builtin,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(builtin)
            .chain(composition::Method::operation_signatures(builtin))
            .chain(order::Method::operation_signatures(builtin))
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Factory(_, _) => PUBLIC | STATIC,
            Self::Compare => PUBLIC,
            Self::Composition(method) => PUBLIC | method.flags(),
            Self::Order(_, order::Method::ReadResolve) => PRIVATE,
            Self::Order(builtin, method) => PUBLIC | method.flags(builtin),
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Factory(key, custom) => {
                factory(key, custom, 0, linker, code);
                Ok(vec![])
            }
            Self::Compare => compare(linker.builtin_instance(ADAPTER), linker, code),
            Self::Composition(method) => method.emit(linker, code),
            Self::Order(builtin, method) => method.emit(builtin, linker, code),
        }
    }
}

fn factory<R: Read + Seek>(
    key: Key,
    custom: bool,
    extract: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(extract, linker, code);
    if custom {
        nonnull(extract + 1, linker, code);
    }
    code.extend([
        W::I32Const(key as i32),
        W::LocalGet(extract),
        if custom {
            W::LocalGet(extract + 1)
        } else {
            W::RefNull(NULL_REF)
        },
        W::StructNew(linker.builtin_instance(ADAPTER)),
    ]);
}

fn field(adapter: u32, slot: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(adapter)),
        W::StructGet {
            struct_type_index: adapter,
            field_index: slot,
        },
    ]
}

fn compare<R: Read + Seek>(
    adapter: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for (key, primitive, interface, method) in [
        (
            Key::Int,
            Primitive::Int,
            "java/util/function/ToIntFunction",
            "applyAsInt",
        ),
        (
            Key::Long,
            Primitive::Long,
            "java/util/function/ToLongFunction",
            "applyAsLong",
        ),
        (
            Key::Double,
            Primitive::Double,
            "java/util/function/ToDoubleFunction",
            "applyAsDouble",
        ),
    ] {
        let sam = Sam::by_name(interface).expect("primitive key extractor definition");
        let extract = virtual_call(Builtin::Sam(sam), method, sam.descriptor, linker)?;
        let descriptor = primitive.descriptor();
        let compare = linker.call(
            0,
            &MethodRef {
                class: primitive.wrapper().into(),
                name: "compare".into(),
                descriptor: format!("({descriptor}{descriptor})I"),
            },
            false,
        )?;
        code.extend(field(adapter, 0));
        code.extend([W::I32Const(key as i32), W::I32Eq, W::If(BlockType::Empty)]);
        for local in [1, 2] {
            code.extend(field(adapter, 1));
            code.extend([W::LocalGet(local), W::Call(extract)]);
        }
        code.extend([W::Call(compare), W::Return, W::End]);
    }

    let extract = virtual_call(Builtin::Sam(FUNCTION), "apply", APPLY, linker)?;
    let compare = virtual_call(
        COMPARATOR_TYPE,
        COMPARATOR.method,
        COMPARATOR.descriptor,
        linker,
    )?;
    code.extend(field(adapter, 2));
    code.extend([
        W::LocalTee(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
    ]);
    for local in [1, 2] {
        code.extend(field(adapter, 1));
        code.extend([W::LocalGet(local), W::Call(extract)]);
    }
    code.extend([W::Call(compare), W::Return, W::End]);

    let comparable = Builtin::Sam(COMPARABLE);
    let comparable_class = linker.classes.load_builtin(comparable);
    let compare = virtual_call(comparable, COMPARABLE.method, COMPARABLE.descriptor, linker)?;
    code.extend(field(adapter, 1));
    code.extend([W::LocalGet(1), W::Call(extract)]);
    linker.checked_cast(comparable_class, 3, code);
    code.extend(field(adapter, 1));
    code.extend([W::LocalGet(2), W::Call(extract), W::Call(compare)]);
    Ok(vec![PAYLOAD])
}
