//! java.util.LongSummaryStatistics over four WasmGC i64 fields.

use super::*;
use crate::wasm::bytecode::concat;

pub(super) const COUNT: u32 = 0;
pub(super) const SUM: u32 = 1;
pub(super) const MIN: u32 = 2;
pub(super) const MAX: u32 = 3;
pub(super) const EMPTY_MIN: i64 = i64::MAX;
pub(super) const EMPTY_MAX: i64 = i64::MIN;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    AcceptInt,
    AcceptLong,
    Combine,
    Field(u32),
    Average,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (LongSummaryStatistics, "<init>", "()V") => Self::Init(false),
        (LongSummaryStatistics, "<init>", "(JJJJ)V") => Self::Init(true),
        (LongSummaryStatistics, "accept", "(I)V") => Self::AcceptInt,
        (LongSummaryStatistics, "accept", "(J)V") => Self::AcceptLong,
        (LongSummaryStatistics, "combine", "(Ljava/util/LongSummaryStatistics;)V") => Self::Combine,
        (LongSummaryStatistics, "getCount", "()J") => Self::Field(COUNT),
        (LongSummaryStatistics, "getSum", "()J") => Self::Field(SUM),
        (LongSummaryStatistics, "getMin", "()J") => Self::Field(MIN),
        (LongSummaryStatistics, "getMax", "()J") => Self::Field(MAX),
        (LongSummaryStatistics, "getAverage", "()D") => Self::Average,
        (LongSummaryStatistics, "toString", "()Ljava/lang/String;") => Self::Text,
    }

    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Field(_) | Self::Average) {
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
        let class = linker
            .classes
            .load_builtin(Builtin::Streams(LongSummaryStatistics));
        match self {
            Self::Init(explicit) => {
                for (slot, value) in [(COUNT, 0), (SUM, 0), (MIN, EMPTY_MIN), (MAX, EMPTY_MAX)] {
                    code.extend(write(class, 0, slot, W::I64Const(value)));
                }
                if explicit {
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
                        &mut code,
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
                        W::I64GtS,
                        W::If(BlockType::Empty),
                    ]);
                    exceptions::throw_new_with_message(
                        exception,
                        W::Call(concat::word("Minimum greater than maximum", linker)),
                        &mut code,
                    );
                    code.push(W::End);
                    for (slot, parameter) in [(COUNT, 1), (SUM, 4), (MIN, 2), (MAX, 3)] {
                        code.extend(write(class, 0, slot, W::LocalGet(parameter)));
                    }
                }
            }
            Self::AcceptInt => {
                let accept = call(LongSummaryStatistics.name(), "accept", "(J)V", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I64ExtendI32S,
                    W::Call(accept),
                ]);
            }
            Self::AcceptLong | Self::Combine => {
                let combine = matches!(self, Self::Combine);
                if combine {
                    nonnull(1, linker, &mut code);
                }
                for slot in [COUNT, SUM, MIN, MAX] {
                    let current = field(class, 0, slot);
                    let incoming = if combine {
                        field(class, 1, slot).to_vec()
                    } else if slot == COUNT {
                        vec![W::I64Const(1)]
                    } else {
                        vec![W::LocalGet(1)]
                    };
                    code.extend([W::LocalGet(0), cast(class)]);
                    code.extend(current.clone());
                    code.extend(incoming.iter().cloned());
                    match comparison(slot) {
                        Some(compare) => {
                            code.extend(current);
                            code.extend(incoming);
                            code.extend([compare, W::Select]);
                        }
                        None => code.push(W::I64Add),
                    }
                    code.push(W::StructSet {
                        struct_type_index: class,
                        field_index: slot,
                    });
                }
            }
            Self::Field(slot) => code.extend(field(class, 0, slot)),
            Self::Average => average(class, &mut code),
            Self::Text => text(class, linker, &mut code)?,
        }
        code.push(W::End);
        Ok(Body::new([], code))
    }
}

fn comparison(field: u32) -> Option<W<'static>> {
    match field {
        MIN => Some(W::I64LtS),
        MAX => Some(W::I64GtS),
        _ => None,
    }
}

pub(super) fn divide(
    sum: impl IntoIterator<Item = W<'static>>,
    count: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(sum);
    code.push(W::F64ConvertI64S);
    code.extend(count);
    code.extend([W::F64ConvertI64S, W::F64Div]);
}

fn average(class: u32, code: &mut Vec<W<'static>>) {
    code.extend(field(class, 0, COUNT));
    code.extend([
        W::I64Const(0),
        W::I64GtS,
        W::If(BlockType::Result(ValType::F64)),
    ]);
    divide(field(class, 0, SUM), field(class, 0, COUNT), code);
    code.extend([W::Else, W::F64Const(0.0.into()), W::End]);
}

fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let format = concat::word("%s{count=%d, sum=%d, min=%d, average=%f, max=%d}", linker);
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
    let string_format = linker.call(
        class,
        &MethodRef {
            class: "java/lang/String".into(),
            name: "format".into(),
            descriptor: "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.extend([
        W::Call(format),
        W::LocalGet(0),
        W::Call(class_of),
        W::Call(simple_name),
    ]);
    for slot in [COUNT, SUM, MIN] {
        code.extend(field(class, 0, slot));
        code.push(W::Call(long_box));
    }
    average(class, code);
    code.push(W::Call(double_box));
    code.extend(field(class, 0, MAX));
    code.extend([
        W::Call(long_box),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 6,
        },
        W::Call(string_format),
    ]);
    Ok(())
}
