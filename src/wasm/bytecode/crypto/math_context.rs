//! Immutable precision and rounding policies for Java decimal arithmetic.

use super::{
    Builtin, Class, Class::MathContext, Linker, PAYLOAD, Read, Result, Seek, ValType, W, set_field,
};
use crate::wasm::{
    archive_runtime::{Import, big_decimal::Rounding},
    bytecode::{
        concat::word,
        documents::{field, virtual_call},
        exceptions::throw_new_with_message,
        instant::static_call,
        standard,
    },
};
use wasm_encoder::{BlockType, HeapType};

pub(super) const OWNER: Builtin = Builtin::Crypto(MathContext);
const MODE: Builtin = Builtin::Crypto(Class::RoundingMode);
pub(super) const PRECISION: u32 = 0;
pub(super) const ROUNDING: u32 = 1;
const MODE_DESC: &str = "()Ljava/math/RoundingMode;";
const INVALID: Builtin = Builtin::IllegalArgumentException;
const NULL: Builtin = Builtin::NullPointerException;

pub(in crate::wasm::bytecode) const CONSTANTS: &[&str] =
    &["UNLIMITED", "DECIMAL32", "DECIMAL64", "DECIMAL128"];
pub(super) const FIELDS: &[ValType] = &[ValType::I32, PAYLOAD];

#[derive(Clone, Copy)]
pub(super) enum Op {
    Init(bool),
    Parse,
    Read(u32),
    Equals,
    Hash,
    Text,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (MathContext, "<init>", "(I)V") => Self::Init(false),
        (MathContext, "<init>", "(ILjava/math/RoundingMode;)V") => Self::Init(true),
        (MathContext, "<init>", "(Ljava/lang/String;)V") => Self::Parse,
        (MathContext, "getPrecision", "()I") => Self::Read(PRECISION),
        (MathContext, "getRoundingMode", MODE_DESC) => Self::Read(ROUNDING),
        (MathContext, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (MathContext, "hashCode", "()I") => Self::Hash,
        (MathContext, "toString", "()Ljava/lang/String;") => Self::Text,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(explicit) => {
                require_precision(1, linker, code);
                if explicit {
                    require_value(2, "null RoundingMode", linker, code);
                    set_field(class, ROUNDING, [W::LocalGet(2)], code);
                } else {
                    let mut round = Vec::new();
                    load_rounding(Rounding::HalfUp, linker, &mut round);
                    set_field(class, ROUNDING, round, code);
                }
                set_field(class, PRECISION, [W::LocalGet(1)], code);
            }
            Self::Parse => {
                require_value(1, "null String", linker, code);
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                code.extend(standard::text(1, string, chars));
                code.extend([
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::Call(linker.import(Import::MathContextParse)),
                    W::LocalSet(3),
                    W::LocalSet(2),
                    W::LocalGet(3),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                fail(INVALID, "bad string format", linker, code);
                code.push(W::End);
                require_precision(2, linker, code);
                let rounding = static_call(
                    class,
                    MODE,
                    "valueOf",
                    "(I)Ljava/math/RoundingMode;",
                    linker,
                )?;
                let mode = linker.classes.load_builtin(MODE);
                code.push(W::Call(linker.initialize(mode)));
                set_field(class, PRECISION, [W::LocalGet(2)], code);
                set_field(class, ROUNDING, [W::LocalGet(3), W::Call(rounding)], code);
                return Ok(vec![ValType::I32; 2]);
            }
            Self::Read(slot) => field(class, slot, 0, code),
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                field(class, PRECISION, 0, code);
                field(class, PRECISION, 1, code);
                code.push(W::I32Eq);
                field(class, ROUNDING, 0, code);
                field(class, ROUNDING, 1, code);
                code.extend([W::RefEq, W::I32And, W::Else, W::I32Const(0), W::End]);
            }
            Self::Hash => {
                let hash = virtual_call(Builtin::Object, "hashCode", "()I", linker)?;
                field(class, PRECISION, 0, code);
                field(class, ROUNDING, 0, code);
                code.extend([W::Call(hash), W::I32Const(59), W::I32Mul, W::I32Add]);
            }
            Self::Text => {
                let decimal = static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    linker,
                )?;
                let name = virtual_call(Builtin::Enum, "name", "()Ljava/lang/String;", linker)?;
                code.push(W::Call(word("precision=", linker)));
                field(class, PRECISION, 0, code);
                code.extend([W::Call(decimal), W::Call(word(" roundingMode=", linker))]);
                field(class, ROUNDING, 0, code);
                code.extend([W::Call(name), W::Call(linker.concatenate_strings(4))]);
            }
        }
        Ok(vec![])
    }
}

pub(in crate::wasm::bytecode) fn constant<R: Read + Seek>(
    class: u32,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let precision = match name {
        "UNLIMITED" => 0,
        "DECIMAL32" => 7,
        "DECIMAL64" => 16,
        "DECIMAL128" => 34,
        _ => unreachable!("MathContext constant"),
    };
    code.push(W::I32Const(precision));
    let mode = if precision == 0 {
        Rounding::HalfUp
    } else {
        Rounding::HalfEven
    };
    load_rounding(mode, linker, code);
    code.push(W::StructNew(class));
}

fn load_rounding<R: Read + Seek>(
    mode: Rounding,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let slot = linker.object_constant(MODE, Rounding::NAMES[mode as usize]);
    code.extend([
        W::Call(linker.initialize(slot.owner)),
        W::GlobalGet(slot.index),
    ]);
}

fn require_precision<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    fail(INVALID, "Digits < 0", linker, code);
    code.push(W::End);
}

fn require_value<R: Read + Seek>(
    local: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(NULL, message, linker, code);
    code.push(W::End);
}

fn fail<R: Read + Seek>(
    error: Builtin,
    text: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let error = linker.exception(error);
    throw_new_with_message(error, W::Call(word(text, linker)), code);
}
