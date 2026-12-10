//! DoubleSummaryStatistics and the floating-point compensation used by DoubleStream.

use super::*;
use crate::wasm::bytecode::{concat, instant::static_call, language};

const COUNT: u32 = 0;
const SUM: u32 = 1;
const COMPENSATION: u32 = 2;
const SIMPLE_SUM: u32 = 3;
const MIN: u32 = 4;
const MAX: u32 = 5;

pub(super) const FIELDS: &[ValType] = &[
    ValType::I64,
    ValType::F64,
    ValType::F64,
    ValType::F64,
    ValType::F64,
    ValType::F64,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Accept,
    Combine,
    Field(u32),
    Sum,
    Average,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (DoubleSummaryStatistics, "<init>", "()V") => Self::Init(false),
        (DoubleSummaryStatistics, "<init>", "(JDDD)V") => Self::Init(true),
        (DoubleSummaryStatistics, "accept", "(D)V") => Self::Accept,
        (DoubleSummaryStatistics, "combine", "(Ljava/util/DoubleSummaryStatistics;)V") => Self::Combine,
        (DoubleSummaryStatistics, "getCount", "()J") => Self::Field(COUNT),
        (DoubleSummaryStatistics, "getSum", "()D") => Self::Sum,
        (DoubleSummaryStatistics, "getMin", "()D") => Self::Field(MIN),
        (DoubleSummaryStatistics, "getMax", "()D") => Self::Field(MAX),
        (DoubleSummaryStatistics, "getAverage", "()D") => Self::Average,
        (DoubleSummaryStatistics, "toString", "()Ljava/lang/String;") => Self::Text,
    }

    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Field(_) | Self::Sum | Self::Average) {
            FINAL
        } else {
            0
        }
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Init(true)) {
            10
        } else {
            8
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let class = instance(DoubleSummaryStatistics, linker);
        let locals = match self {
            Self::Init(explicit) => init(class, explicit, linker, &mut code),
            Self::Accept | Self::Combine => {
                let combine = matches!(self, Self::Combine);
                update(class, combine, linker, &mut code)?;
                vec![ValType::F64; 2]
            }
            Self::Field(slot) => {
                code.extend(field(class, 0, slot));
                vec![]
            }
            Self::Sum => {
                sum(class, 1, linker, &mut code);
                vec![ValType::F64]
            }
            Self::Average => {
                average(class, 1, linker, &mut code);
                vec![ValType::F64]
            }
            Self::Text => {
                text(class, linker, &mut code)?;
                vec![ValType::F64]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn empty(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I64Const(0),
        W::F64Const(0.0.into()),
        W::F64Const(0.0.into()),
        W::F64Const(0.0.into()),
        W::F64Const(f64::INFINITY.into()),
        W::F64Const(f64::NEG_INFINITY.into()),
        W::StructNew(class),
    ]);
}

fn init<R: Read + Seek>(
    class: u32,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const NANS: u32 = 5;
    code.extend(write(class, 0, MIN, W::F64Const(f64::INFINITY.into())));
    code.extend(write(class, 0, MAX, W::F64Const(f64::NEG_INFINITY.into())));
    if !explicit {
        return vec![];
    }
    let exception = linker.exception(Builtin::IllegalArgumentException);
    code.extend([
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        exception,
        W::Call(concat::word("Negative count value", linker)),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(1),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(2),
        W::LocalGet(3),
        W::F64Gt,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        exception,
        W::Call(concat::word("Minimum greater than maximum", linker)),
        code,
    );
    code.push(W::End);
    for param in 2..=4 {
        code.extend([W::LocalGet(param), W::LocalGet(param), W::F64Ne]);
    }
    code.extend([
        W::I32Add,
        W::I32Add,
        W::LocalTee(NANS),
        W::I32Const(0),
        W::I32GtU,
        W::LocalGet(NANS),
        W::I32Const(3),
        W::I32LtU,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        exception,
        W::Call(concat::word(
            "Some, not all, of the minimum, maximum, or sum is NaN",
            linker,
        )),
        code,
    );
    code.push(W::End);
    for (slot, parameter) in [(COUNT, 1), (MIN, 2), (MAX, 3), (SUM, 4), (SIMPLE_SUM, 4)] {
        code.extend(write(class, 0, slot, W::LocalGet(parameter)));
    }
    vec![ValType::I32]
}

fn update<R: Read + Seek>(
    class: u32,
    combine: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if combine {
        nonnull(1, linker, code);
    }
    let incoming = |slot, code: &mut Vec<W<'static>>| {
        if combine {
            code.extend(field(class, 1, slot));
        } else if slot == COUNT {
            code.push(W::I64Const(1));
        } else {
            code.push(W::LocalGet(1));
        }
    };
    for (slot, add) in [(COUNT, W::I64Add), (SIMPLE_SUM, W::F64Add)] {
        code.extend([W::LocalGet(0), cast(class)]);
        code.extend(field(class, 0, slot));
        incoming(slot, code);
        code.extend([
            add,
            W::StructSet {
                struct_type_index: class,
                field_index: slot,
            },
        ]);
    }
    let modern = linker.classes.target_release() >= 9;
    for slot in [SUM, COMPENSATION] {
        if slot == COMPENSATION && !combine {
            break;
        }
        const ADJUSTED: u32 = 2;
        const NEXT: u32 = 3;
        code.extend([W::LocalGet(0), cast(class)]);
        incoming(slot, code);
        // Read the second contribution after updating the first. The two
        // operands can be the same statistics instance.
        if slot == COMPENSATION && modern {
            code.push(W::F64Neg);
        }
        compensation(
            field(class, 0, SUM),
            field(class, 0, COMPENSATION),
            ADJUSTED,
            NEXT,
            code,
        );
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: COMPENSATION,
        });
        code.extend(write(class, 0, SUM, W::LocalGet(NEXT)));
    }
    for (slot, operation) in [(MIN, "min"), (MAX, "max")] {
        let math = Builtin::Language(language::Class::Math);
        let minmax = static_call(class, math, operation, "(DD)D", linker)?;
        code.extend([W::LocalGet(0), cast(class)]);
        code.extend(field(class, 0, slot));
        incoming(slot, code);
        code.extend([
            W::Call(minmax),
            W::StructSet {
                struct_type_index: class,
                field_index: slot,
            },
        ]);
    }
    Ok(())
}

// The input is on the stack. Leave the new residual on the stack and the
// updated running sum in `next`, for callers using either locals or fields.
pub(super) fn compensation(
    sum: impl IntoIterator<Item = W<'static>> + Clone,
    residual: impl IntoIterator<Item = W<'static>>,
    adjusted: u32,
    next: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend(residual);
    code.extend([W::F64Sub, W::LocalSet(adjusted)]);
    code.extend(sum.clone());
    code.extend([W::LocalGet(adjusted), W::F64Add, W::LocalTee(next)]);
    code.extend(sum);
    code.extend([W::F64Sub, W::LocalGet(adjusted), W::F64Sub]);
}

pub(super) fn compensated_total(
    sum: impl IntoIterator<Item = W<'static>>,
    residual: impl IntoIterator<Item = W<'static>>,
    simple: impl IntoIterator<Item = W<'static>> + Clone,
    total: u32,
    modern: bool,
    code: &mut Vec<W<'static>>,
) {
    code.extend(simple.clone());
    code.extend(sum);
    code.extend(residual);
    // The simple sum preserves a single sign of infinity when compensation
    // produces NaN. Java 8 uses the opposite residual sign in the final sum.
    code.extend([
        if modern { W::F64Sub } else { W::F64Add },
        W::LocalTee(total),
        W::LocalGet(total),
        W::LocalGet(total),
        W::F64Ne,
    ]);
    code.extend(simple);
    code.extend([
        W::F64Abs,
        W::F64Const(f64::INFINITY.into()),
        W::F64Eq,
        W::I32And,
        W::Select,
    ]);
}

fn sum<R: Read + Seek>(class: u32, total: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    compensated_total(
        field(class, 0, SUM),
        field(class, 0, COMPENSATION),
        field(class, 0, SIMPLE_SUM),
        total,
        linker.classes.target_release() >= 9,
        code,
    );
}

fn average<R: Read + Seek>(
    class: u32,
    total: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(field(class, 0, COUNT));
    code.extend([
        W::I64Const(0),
        W::I64GtS,
        W::If(BlockType::Result(ValType::F64)),
    ]);
    sum(class, total, linker, code);
    code.extend(field(class, 0, COUNT));
    code.extend([
        W::F64ConvertI64S,
        W::F64Div,
        W::Else,
        W::F64Const(0.0.into()),
        W::End,
    ]);
}

fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let format = concat::word("%s{count=%d, sum=%f, min=%f, average=%f, max=%f}", linker);
    let class_of = call(
        "java/lang/Object",
        "getClass",
        "()Ljava/lang/Class;",
        linker,
    )?;
    let simple_name = call(
        "java/lang/Class",
        "getSimpleName",
        "()Ljava/lang/String;",
        linker,
    )?;
    let long_box = linker.wrapper_factory(Primitive::Long);
    let double_box = linker.wrapper_factory(Primitive::Double);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let string_format = static_call(
        class,
        Builtin::String,
        "format",
        "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::Call(format),
        W::LocalGet(0),
        W::Call(class_of),
        W::Call(simple_name),
    ]);
    code.extend(field(class, 0, COUNT));
    code.push(W::Call(long_box));
    sum(class, 1, linker, code);
    code.push(W::Call(double_box));
    code.extend(field(class, 0, MIN));
    code.push(W::Call(double_box));
    average(class, 1, linker, code);
    code.push(W::Call(double_box));
    code.extend(field(class, 0, MAX));
    code.extend([
        W::Call(double_box),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 6,
        },
        W::Call(string_format),
    ]);
    Ok(())
}
