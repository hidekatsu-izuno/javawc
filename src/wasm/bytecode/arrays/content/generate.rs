//! Index-based generation and inclusive prefix reductions over WasmGC arrays.
use super::*;
use crate::wasm::bytecode::sam::Sam;

#[derive(Clone, Copy)]
pub(super) struct Operation {
    callback: &'static str,
    prefix: bool,
    range: bool,
}

struct Overloads {
    array: Array,
    generator: &'static str,
    operator: &'static str,
    set: &'static str,
    prefix: &'static str,
    range: &'static str,
}

macro_rules! overloads {
    ($array:expr, $component:literal, $generator:literal, $operator:literal) => {
        Overloads {
            array: $array,
            generator: concat!("java/util/function/", $generator),
            operator: concat!("java/util/function/", $operator),
            set: concat!("([", $component, "Ljava/util/function/", $generator, ";)V"),
            prefix: concat!("([", $component, "Ljava/util/function/", $operator, ";)V"),
            range: concat!("([", $component, "IILjava/util/function/", $operator, ";)V"),
        }
    };
}

const METHODS: &[Overloads] = &[
    overloads!(
        REFERENCES,
        "Ljava/lang/Object;",
        "IntFunction",
        "BinaryOperator"
    ),
    overloads!(
        primitive!(Int, "I"),
        "I",
        "IntUnaryOperator",
        "IntBinaryOperator"
    ),
    overloads!(
        primitive!(Long, "J"),
        "J",
        "IntToLongFunction",
        "LongBinaryOperator"
    ),
    overloads!(
        primitive!(Double, "D"),
        "D",
        "IntToDoubleFunction",
        "DoubleBinaryOperator"
    ),
];

pub(super) fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
    METHODS.iter().flat_map(|m| {
        [
            ("setAll", m.set),
            ("parallelSetAll", m.set),
            ("parallelPrefix", m.prefix),
            ("parallelPrefix", m.range),
        ]
    })
}

pub(super) fn find(name: &str, descriptor: &str) -> Option<Method> {
    let prefix = name == "parallelPrefix";
    let m = METHODS.iter().find(|m| {
        if prefix {
            descriptor == m.prefix || descriptor == m.range
        } else {
            descriptor == m.set
        }
    })?;
    Some(Method {
        array: m.array,
        kind: Kind::Generate(Operation {
            callback: if prefix { m.operator } else { m.generator },
            prefix,
            range: descriptor == m.range,
        }),
    })
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        array: Array,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (heap, component) = array.layout(linker)?;
        let sam = Sam::by_name(self.callback).context("array callback interface")?;
        let invoke =
            documents::virtual_call(Builtin::Sam(sam), sam.method, sam.descriptor, linker)?;
        let function = if self.range { 3 } else { 1 };
        let end = function + 1;
        let index = end + 1;
        let value = index + 1;
        let mut locals = vec![ValType::I32, ValType::I32, component.kind().wasm()];
        documents::nonnull(function, linker, code);
        if self.range {
            check_range(0, 1, 2, end, value + 1, linker, code)?;
            locals.push(PAYLOAD);
            code.extend([W::LocalGet(1), W::LocalSet(index), W::LocalGet(2)]);
        } else {
            documents::nonnull(0, linker, code);
            array_length(0, code);
        }
        code.push(W::LocalSet(end));
        let load = |code: &mut Vec<W<'static>>| {
            code.extend([
                W::LocalGet(0),
                W::RefCastNonNull(HeapType::Concrete(heap)),
                W::LocalGet(index),
                component.get(heap),
            ])
        };
        // A single sequential partition uses the first element as the seed.
        // Empty ranges must not read the array or invoke the operator.
        if self.prefix {
            code.extend([
                W::LocalGet(index),
                W::LocalGet(end),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::Return,
                W::End,
            ]);
            load(code);
            code.extend([
                W::LocalSet(value),
                W::LocalGet(index),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(index),
            ]);
        }
        loop_start(index, end, code);
        code.push(W::LocalGet(function));
        if self.prefix {
            code.push(W::LocalGet(value));
            load(code);
        } else {
            code.push(W::LocalGet(index));
        }
        code.extend([W::Call(invoke), W::LocalSet(value)]);
        if array.primitive.is_none() {
            code.extend([
                W::LocalGet(0),
                W::LocalGet(value),
                W::Call(linker.array_helper(Helper::Store)),
            ]);
        }
        code.extend([
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(heap)),
            W::LocalGet(index),
            W::LocalGet(value),
            W::ArraySet(heap),
        ]);
        loop_end(index, code);
        Ok(locals)
    }
}
