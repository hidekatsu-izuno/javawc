use anyhow::{Context, Result, bail, ensure};
use wasm_encoder::Instruction as W;

use crate::java::classfile::{ClassFile, FieldRef, Literal, MethodRef, Number, Reader};

use super::Value;
use super::{
    arrays::{self, Element},
    classes::OBJECT,
};

#[derive(Clone)]
pub(super) enum Op {
    Nop,
    Null,
    New {
        name: String,
        index: u16,
    },
    NewArray(String),
    NewReferenceArray {
        component: String,
        index: u16,
    },
    MultiArray {
        class: String,
        index: u16,
        dimensions: u8,
    },
    ArrayLength,
    ArrayAccess {
        element: Element,
        write: bool,
    },
    Constant(Number),
    String(Vec<u16>),
    ClassLiteral {
        name: String,
        index: u16,
    },
    MethodHandleLiteral(u16),
    MethodTypeLiteral(u16, String),
    DynamicConstant(u16),
    Load(Value, u16),
    Store(Value, u16),
    Increment(u16, i32),
    Drop(usize),
    Duplicate {
        width: usize,
        beneath: usize,
    },
    Swap,
    Throw,
    Monitor(super::monitor::Operation),
    Divide {
        value: Value,
        remainder: bool,
    },
    Numeric {
        left: Value,
        right: Option<Value>,
        output: Value,
        instructions: Vec<W<'static>>,
    },
    Compare(Value, i32),
    Call {
        kind: CallKind,
        method: MethodRef,
        interface: bool,
        index: u16,
        class_index: u16,
    },
    InvokeDynamic(u16),
    Field {
        field: FieldRef,
        index: u16,
        class_index: u16,
        write: bool,
        is_static: bool,
    },
    Cast {
        class: String,
        index: u16,
        test: bool,
    },
    Jump(usize),
    Jsr {
        target: usize,
        resume: usize,
    },
    Ret(u16),
    EnterSubroutine {
        address: usize,
        target: usize,
    },
    Branch {
        target: usize,
        comparison: Comparison,
    },
    Switch(Switch),
    Return(Option<Value>),
}

#[derive(Clone)]
pub(super) struct Switch {
    pub default: usize,
    pub cases: SwitchCases,
}

#[derive(Clone)]
pub(super) enum SwitchCases {
    Table { low: i32, targets: Vec<usize> },
    Lookup(Vec<(i32, usize)>),
}

#[derive(Clone)]
pub(super) enum CallKind {
    Static,
    Special,
    Virtual,
    Interface(u8),
}

#[derive(Clone)]
pub(super) enum Comparison {
    Int {
        instruction: W<'static>,
        unary: bool,
    },
    Reference {
        equal: bool,
        unary: bool,
    },
}

impl Op {
    pub fn ends_block(&self) -> bool {
        matches!(
            self,
            Self::Jump(_)
                | Self::Jsr { .. }
                | Self::Ret(_)
                | Self::EnterSubroutine { .. }
                | Self::Branch { .. }
                | Self::Switch(_)
                | Self::Return(_)
                | Self::Throw
        )
    }

    pub fn targets(&self) -> impl Iterator<Item = usize> + '_ {
        let (target, table, pairs) = match self {
            Self::Jump(target)
            | Self::Jsr { target, .. }
            | Self::EnterSubroutine { target, .. }
            | Self::Branch { target, .. } => (Some(*target), &[][..], &[][..]),
            Self::Switch(Switch {
                default,
                cases: SwitchCases::Table { targets, .. },
            }) => (Some(*default), targets.as_slice(), &[][..]),
            Self::Switch(Switch {
                default,
                cases: SwitchCases::Lookup(pairs),
            }) => (Some(*default), &[][..], pairs.as_slice()),
            _ => (None, &[][..], &[][..]),
        };
        target
            .into_iter()
            .chain(table.iter().copied())
            .chain(pairs.iter().map(|&(_, target)| target))
    }
}

pub(super) fn instructions(class: &ClassFile, bytes: &[u8]) -> Result<Vec<(usize, Op)>> {
    let mut reader = Reader::new(bytes);
    let mut instructions = Vec::new();
    while !reader.is_empty() {
        let offset = reader.offset();
        let op = instruction(class, &mut reader, offset)
            .with_context(|| format!("bytecode offset {offset}"))?;
        instructions.push((offset, op));
    }
    Ok(instructions)
}

fn instruction(class: &ClassFile, input: &mut Reader<'_>, offset: usize) -> Result<Op> {
    use Value::{Double, Float, Int, Long};
    let opcode = input.u8()?;
    let primitive = [Int, Long, Float, Double];
    let reference = Value::Ref(OBJECT);
    let num = |instructions, left, right, output| Op::Numeric {
        instructions,
        left,
        right,
        output,
    };
    Ok(match opcode {
        0x00 => Op::Nop,
        0x01 => Op::Null,
        0x02..=0x08 => Op::Constant(Number::Int(i32::from(opcode) - 3)),
        0x09..=0x0a => Op::Constant(Number::Long(i64::from(opcode - 0x09))),
        0x0b..=0x0d => Op::Constant(Number::Float(f32::from(opcode - 0x0b).to_bits())),
        0x0e..=0x0f => Op::Constant(Number::Double(f64::from(opcode - 0x0e).to_bits())),
        0x10 => Op::Constant(Number::Int(i32::from(input.u8()? as i8))),
        0x11 => Op::Constant(Number::Int(i32::from(input.u16()? as i16))),
        0x12..=0x14 => {
            let index = if opcode == 0x12 {
                u16::from(input.u8()?)
            } else {
                input.u16()?
            };
            if let Some(constant) = class.dynamic_constant(index)? {
                ensure!(
                    class.version.major >= 55,
                    "dynamic constants require Java 11 classfiles"
                );
                ensure!(
                    matches!(constant.descriptor.as_str(), "J" | "D") == (opcode == 0x14),
                    "invalid dynamic constant width for ldc"
                );
                Op::DynamicConstant(index)
            } else if class.is_method_handle_constant(index)? {
                ensure!(
                    class.version.major >= 51 && opcode != 0x14,
                    "invalid ldc of a method handle"
                );
                Op::MethodHandleLiteral(index)
            } else if let Some(descriptor) = class.method_type_constant(index)? {
                ensure!(
                    class.version.major >= 51,
                    "method type constants require Java 7 classfiles"
                );
                ensure!(opcode != 0x14, "ldc2_w cannot load a method type");
                Op::MethodTypeLiteral(index, descriptor)
            } else {
                match class.literal(index)? {
                    Literal::Number(number) => {
                        ensure!(
                            matches!(number, Number::Long(_) | Number::Double(_))
                                == (opcode == 0x14),
                            "invalid constant width for ldc"
                        );
                        Op::Constant(number)
                    }
                    Literal::String(units) => {
                        ensure!(opcode != 0x14, "ldc2_w cannot load a string");
                        Op::String(units)
                    }
                    Literal::Class(class) => {
                        ensure!(opcode != 0x14, "ldc2_w cannot load a class mirror");
                        Op::ClassLiteral { name: class, index }
                    }
                }
            }
        }
        0x15..=0x18 => Op::Load(
            primitive[usize::from(opcode - 0x15)],
            u16::from(input.u8()?),
        ),
        0x19 => Op::Load(reference, u16::from(input.u8()?)),
        0x1a..=0x29 => {
            let index = opcode - 0x1a;
            Op::Load(primitive[usize::from(index / 4)], u16::from(index % 4))
        }
        0x2a..=0x2d => Op::Load(reference, u16::from(opcode - 0x2a)),
        0x2e..=0x35 => Op::ArrayAccess {
            element: Element::opcode(opcode - 0x2e),
            write: false,
        },
        0x36..=0x39 => Op::Store(
            primitive[usize::from(opcode - 0x36)],
            u16::from(input.u8()?),
        ),
        0x3a => Op::Store(reference, u16::from(input.u8()?)),
        0x3b..=0x4a => {
            let index = opcode - 0x3b;
            Op::Store(primitive[usize::from(index / 4)], u16::from(index % 4))
        }
        0x4b..=0x4e => Op::Store(reference, u16::from(opcode - 0x4b)),
        0x4f..=0x56 => Op::ArrayAccess {
            element: Element::opcode(opcode - 0x4f),
            write: true,
        },
        0x57 | 0x58 => Op::Drop(usize::from(opcode - 0x56)),
        0x59..=0x5e => {
            let index = usize::from(opcode - 0x59);
            Op::Duplicate {
                width: 1 + index / 3,
                beneath: index % 3,
            }
        }
        0x5f => Op::Swap,
        0x60..=0x6b => {
            let index = usize::from(opcode - 0x60);
            let operation = [
                W::I32Add,
                W::I64Add,
                W::F32Add,
                W::F64Add,
                W::I32Sub,
                W::I64Sub,
                W::F32Sub,
                W::F64Sub,
                W::I32Mul,
                W::I64Mul,
                W::F32Mul,
                W::F64Mul,
            ][index]
                .clone();
            let kind = primitive[index % 4];
            num(vec![operation], kind, Some(kind), kind)
        }
        0x6e => num(vec![W::F32Div], Float, Some(Float), Float),
        0x6f => num(vec![W::F64Div], Double, Some(Double), Double),
        0x6c | 0x6d | 0x70..=0x73 => Op::Divide {
            value: primitive[usize::from(opcode % 4)],
            remainder: opcode >= 0x70,
        },
        0x74 => num(vec![W::I32Const(-1), W::I32Mul], Int, None, Int),
        0x75 => num(vec![W::I64Const(-1), W::I64Mul], Long, None, Long),
        0x76 => num(vec![W::F32Neg], Float, None, Float),
        0x77 => num(vec![W::F64Neg], Double, None, Double),
        0x78..=0x83 => {
            let instructions = [
                W::I32Shl,
                W::I64Shl,
                W::I32ShrS,
                W::I64ShrS,
                W::I32ShrU,
                W::I64ShrU,
                W::I32And,
                W::I64And,
                W::I32Or,
                W::I64Or,
                W::I32Xor,
                W::I64Xor,
            ];
            let ty = if opcode % 2 == 0 { Int } else { Long };
            let shift = opcode < 0x7e;
            let mut steps = Vec::new();
            if shift && ty == Long {
                steps.push(W::I64ExtendI32U);
            }
            steps.push(instructions[usize::from(opcode - 0x78)].clone());
            num(steps, ty, Some(if shift { Int } else { ty }), ty)
        }
        0x84 => Op::Increment(u16::from(input.u8()?), i32::from(input.u8()? as i8)),
        0x85..=0x93 => {
            let (left, output, steps) = conversion(opcode);
            num(steps, left, None, output)
        }
        0x94 => Op::Compare(Long, 0),
        0x95..=0x98 => Op::Compare(
            if opcode < 0x97 { Float } else { Double },
            if opcode % 2 == 1 { -1 } else { 1 },
        ),
        0x99..=0xa4 => {
            let delta = i32::from(input.u16()? as i16);
            let comparisons = [
                W::I32Eq,
                W::I32Ne,
                W::I32LtS,
                W::I32GeS,
                W::I32GtS,
                W::I32LeS,
            ];
            Op::Branch {
                target: target(offset, delta)?,
                comparison: Comparison::Int {
                    instruction: comparisons[usize::from(opcode - 0x99) % comparisons.len()]
                        .clone(),
                    unary: opcode < 0x9f,
                },
            }
        }
        0xa5 | 0xa6 | 0xc6 | 0xc7 => Op::Branch {
            target: target(offset, i32::from(input.u16()? as i16))?,
            comparison: Comparison::Reference {
                equal: matches!(opcode, 0xa5 | 0xc6),
                unary: opcode >= 0xc6,
            },
        },
        0xa7 => Op::Jump(target(offset, i32::from(input.u16()? as i16))?),
        0xa8 => jsr(
            class,
            offset,
            i32::from(input.u16()? as i16),
            input.offset(),
        )?,
        0xa9 => ret(class, u16::from(input.u8()?))?,
        0xaa | 0xab => Op::Switch(read_switch(input, offset, opcode == 0xaa)?),
        0xac..=0xaf => Op::Return(Some(primitive[usize::from(opcode - 0xac)])),
        0xb0 => Op::Return(Some(reference)),
        0xb1 => Op::Return(None),
        0xb2..=0xb5 => {
            let index = input.u16()?;
            let (field, class_index) = class.field_ref_with_class(index)?;
            Op::Field {
                field,
                index,
                class_index,
                write: opcode % 2 == 1,
                is_static: opcode <= 0xb3,
            }
        }
        0xba => {
            let index = input.u16()?;
            ensure!(
                class.version.major >= 51 && input.u16()? == 0,
                "invalid invokedynamic operands"
            );
            Op::InvokeDynamic(index)
        }
        0xb6..=0xb9 => {
            let index = input.u16()?;
            let (method, interface, class_index) = class.method_ref_with_class(index)?;
            let kind = match opcode {
                0xb6 => {
                    ensure!(
                        !interface,
                        "invokevirtual requires a class method reference"
                    );
                    CallKind::Virtual
                }
                0xb9 => {
                    ensure!(
                        interface,
                        "invokeinterface requires an interface method reference"
                    );
                    let count = input.u8()?;
                    ensure!(
                        count != 0 && input.u8()? == 0,
                        "invalid invokeinterface operands"
                    );
                    CallKind::Interface(count)
                }
                _ => {
                    ensure!(
                        !interface || class.version.major >= 52,
                        "static or special interface calls require classfile version 52 or later"
                    );
                    if opcode == 0xb7 {
                        CallKind::Special
                    } else {
                        CallKind::Static
                    }
                }
            };
            ensure!(
                method.name != "<init>" || !interface && matches!(kind, CallKind::Special),
                "only invokespecial with a class method reference may call a constructor"
            );
            Op::Call {
                kind,
                method,
                interface,
                index,
                class_index,
            }
        }
        0xbb => {
            let index = input.u16()?;
            Op::New {
                name: class.class_ref(index)?,
                index,
            }
        }
        0xbc => Op::NewArray(arrays::primitive_descriptor(input.u8()?)?.into()),
        0xbd => {
            let index = input.u16()?;
            Op::NewReferenceArray {
                component: class.class_ref(index)?,
                index,
            }
        }
        0xbe => Op::ArrayLength,
        0xbf => Op::Throw,
        0xc0 | 0xc1 => {
            let index = input.u16()?;
            Op::Cast {
                class: class.class_ref(index)?,
                index,
                test: opcode == 0xc1,
            }
        }
        0xc2 => Op::Monitor(super::monitor::Operation::Tracking(
            super::monitor::TraceAction::Enter(false),
        )),
        0xc3 => Op::Monitor(super::monitor::Operation::ExitTracked),
        0xc4 => {
            let wide = input.u8()?;
            let slot = input.u16()?;
            match wide {
                0x15..=0x18 => Op::Load(primitive[usize::from(wide - 0x15)], slot),
                0x19 => Op::Load(reference, slot),
                0x36..=0x39 => Op::Store(primitive[usize::from(wide - 0x36)], slot),
                0x3a => Op::Store(reference, slot),
                0x84 => Op::Increment(slot, i32::from(input.u16()? as i16)),
                0xa9 => ret(class, slot)?,
                _ => bail!("unsupported wide opcode {wide:#04x}"),
            }
        }
        0xc5 => {
            let index = input.u16()?;
            Op::MultiArray {
                class: class.class_ref(index)?,
                index,
                dimensions: input.u8()?,
            }
        }
        0xc8 => Op::Jump(target(offset, input.u32()? as i32)?),
        0xc9 => jsr(class, offset, input.u32()? as i32, input.offset())?,
        _ => bail!("unsupported JVM opcode {opcode:#04x}"),
    })
}

fn jsr(class: &ClassFile, offset: usize, delta: i32, resume: usize) -> Result<Op> {
    ensure!(
        class.version.major <= 50,
        "jsr is forbidden in classfile version 51 or later"
    );
    Ok(Op::Jsr {
        target: target(offset, delta)?,
        resume,
    })
}

fn ret(class: &ClassFile, slot: u16) -> Result<Op> {
    ensure!(
        class.version.major <= 50,
        "ret is forbidden in classfile version 51 or later"
    );
    Ok(Op::Ret(slot))
}

fn target(offset: usize, delta: i32) -> Result<usize> {
    offset
        .checked_add_signed(delta as isize)
        .context("branch target outside Code")
}

fn read_switch(input: &mut Reader<'_>, offset: usize, dense: bool) -> Result<Switch> {
    input.bytes((4 - input.offset() % 4) % 4)?;
    let default = target(offset, input.u32()? as i32)?;
    let cases = if dense {
        let low = input.u32()? as i32;
        let high = input.u32()? as i32;
        ensure!(low <= high, "tableswitch low exceeds high");
        let count = i64::from(high) - i64::from(low) + 1;
        let mut entries = switch_entries(input, count, 4)?;
        let targets = (0..count)
            .map(|_| target(offset, entries.u32()? as i32))
            .collect::<Result<Vec<_>>>()?;
        SwitchCases::Table { low, targets }
    } else {
        let count = i64::from(input.u32()? as i32);
        let mut entries = switch_entries(input, count, 8)?;
        let mut pairs = Vec::new();
        for _ in 0..count {
            let key = entries.u32()? as i32;
            ensure!(
                pairs.last().is_none_or(|&(previous, _)| previous < key),
                "lookupswitch keys must be strictly increasing"
            );
            pairs.push((key, target(offset, entries.u32()? as i32)?));
        }
        SwitchCases::Lookup(pairs)
    };
    Ok(Switch { default, cases })
}

fn switch_entries<'a>(input: &mut Reader<'a>, count: i64, width: usize) -> Result<Reader<'a>> {
    let length = usize::try_from(count)
        .ok()
        .and_then(|count| count.checked_mul(width))
        .context("invalid switch entry count")?;
    Ok(Reader::new(input.bytes(length)?))
}

fn conversion(opcode: u8) -> (Value, Value, Vec<W<'static>>) {
    use Value::{Double, Float, Int, Long};
    let (source, target, instruction) = match opcode {
        0x85 => (Int, Long, W::I64ExtendI32S),
        0x86 => (Int, Float, W::F32ConvertI32S),
        0x87 => (Int, Double, W::F64ConvertI32S),
        0x88 => (Long, Int, W::I32WrapI64),
        0x89 => (Long, Float, W::F32ConvertI64S),
        0x8a => (Long, Double, W::F64ConvertI64S),
        0x8b => (Float, Int, W::I32TruncSatF32S),
        0x8c => (Float, Long, W::I64TruncSatF32S),
        0x8d => (Float, Double, W::F64PromoteF32),
        0x8e => (Double, Int, W::I32TruncSatF64S),
        0x8f => (Double, Long, W::I64TruncSatF64S),
        0x90 => (Double, Float, W::F32DemoteF64),
        0x91 => (Int, Int, W::I32Extend8S),
        0x92 => return (Int, Int, vec![W::I32Const(65535), W::I32And]),
        0x93 => (Int, Int, W::I32Extend16S),
        _ => unreachable!("conversion opcode checked by decoder"),
    };
    (source, target, vec![instruction])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_switch_tables_before_lowering() {
        let decode = |opcode, words: &[i32]| {
            let mut bytes = vec![0x1a, opcode, 0, 0];
            bytes.extend(words.iter().flat_map(|word| word.to_be_bytes()));
            let mut reader = Reader::new(&bytes);
            reader.bytes(2).unwrap();
            read_switch(&mut reader, 1, opcode == 0xaa).err().unwrap()
        };
        let reversed = decode(0xaa, &[3, 5, 4]);
        assert!(format!("{reversed:#}").contains("low exceeds high"));
        let oversized = decode(0xaa, &[3, i32::MIN, i32::MAX]);
        assert!(format!("{oversized:#}").contains("truncated classfile data"));
        let duplicate = decode(0xab, &[3, 2, 1, 3, 1, 3]);
        assert!(format!("{duplicate:#}").contains("keys must be strictly increasing"));
    }
}
