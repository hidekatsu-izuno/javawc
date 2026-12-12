//! Exact testing conversions for primitive patterns.

use wasm_encoder::Instruction as W;

use super::Primitive::{self, *};
use crate::wasm::bytecode::Value;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Conversion {
    source: Primitive,
    target: Primitive,
}

macro_rules! methods {
    ($(($name:literal, $descriptor:literal, $source:ident, $target:ident)),* $(,)?) => {
        const METHODS: &[(&str, &str, Conversion)] = &[
            $(($name, $descriptor, Conversion::new($source, $target))),*
        ];
    };
}

methods! {
    ("isIntToByteExact", "(I)Z", Int, Byte),
    ("isIntToShortExact", "(I)Z", Int, Short),
    ("isIntToCharExact", "(I)Z", Int, Char),
    ("isIntToFloatExact", "(I)Z", Int, Float),
    ("isLongToByteExact", "(J)Z", Long, Byte),
    ("isLongToShortExact", "(J)Z", Long, Short),
    ("isLongToCharExact", "(J)Z", Long, Char),
    ("isLongToIntExact", "(J)Z", Long, Int),
    ("isLongToFloatExact", "(J)Z", Long, Float),
    ("isLongToDoubleExact", "(J)Z", Long, Double),
    ("isFloatToByteExact", "(F)Z", Float, Byte),
    ("isFloatToShortExact", "(F)Z", Float, Short),
    ("isFloatToCharExact", "(F)Z", Float, Char),
    ("isFloatToIntExact", "(F)Z", Float, Int),
    ("isFloatToLongExact", "(F)Z", Float, Long),
    ("isDoubleToByteExact", "(D)Z", Double, Byte),
    ("isDoubleToShortExact", "(D)Z", Double, Short),
    ("isDoubleToCharExact", "(D)Z", Double, Char),
    ("isDoubleToIntExact", "(D)Z", Double, Int),
    ("isDoubleToLongExact", "(D)Z", Double, Long),
    ("isDoubleToFloatExact", "(D)Z", Double, Float),
}

impl Conversion {
    pub const fn new(source: Primitive, target: Primitive) -> Self {
        Self { source, target }
    }

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        METHODS.iter().find_map(|&(method, signature, conversion)| {
            (method == name && signature == descriptor).then_some(conversion)
        })
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn compatible(self) -> bool {
        self.source != Void
            && self.target != Void
            && (self.source == Boolean) == (self.target == Boolean)
    }

    pub fn always(self) -> bool {
        self.source.widens_to(self.target)
            && !matches!(
                (self.source, self.target),
                (Int, Float) | (Long, Float | Double)
            )
    }

    pub fn emit(self, local: u32, code: &mut Vec<W<'static>>) {
        if !self.compatible() || self.always() {
            code.push(W::I32Const(i32::from(self.compatible())));
            return;
        }
        let get = W::LocalGet(local);
        code.push(get.clone());
        self.source.convert(self.target, code);
        // Narrow integral selectors already hold their full value in i32.
        // Casting back to byte/short/char would erase a sign change.
        if self.source.value() == Some(Value::Int) && self.target.value() == Some(Value::Int) {
            code.extend([get, W::I32Eq]);
            return;
        }
        self.target.convert(self.source, code);
        code.extend([
            get.clone(),
            match self.source.value().unwrap() {
                Value::Int => W::I32Eq,
                Value::Long => W::I64Eq,
                Value::Float => W::F32Eq,
                Value::Double => W::F64Eq,
                _ => unreachable!("expected a numeric testing conversion"),
            },
        ]);

        // Saturation can make a rounded positive overflow appear to round-trip.
        match (self.source, self.target) {
            (Int, Float) => code.extend([get.clone(), W::I32Const(i32::MAX), W::I32Ne, W::I32And]),
            (Long, Float | Double) => {
                code.extend([get.clone(), W::I64Const(i64::MAX), W::I64Ne, W::I32And])
            }
            (Float, Int) => code.extend([
                get.clone(),
                W::F32Const(((1u32 << 31) as f32).into()),
                W::F32Ne,
                W::I32And,
            ]),
            (Float, Long) => code.extend([
                get.clone(),
                W::F32Const(((1u64 << 63) as f32).into()),
                W::F32Ne,
                W::I32And,
            ]),
            (Double, Long) => code.extend([
                get.clone(),
                W::F64Const(((1u64 << 63) as f64).into()),
                W::F64Ne,
                W::I32And,
            ]),
            _ => {}
        }

        match (self.source, self.target) {
            (Double, Float) => code.extend([get.clone(), get, W::F64Ne, W::I32Or]),
            (Double, _) => code.extend([
                get,
                W::I64ReinterpretF64,
                W::I64Const(i64::MIN),
                W::I64Ne,
                W::I32And,
            ]),
            (Float, _) => code.extend([
                get,
                W::I32ReinterpretF32,
                W::I32Const(i32::MIN),
                W::I32Ne,
                W::I32And,
            ]),
            _ => {}
        }
    }
}
