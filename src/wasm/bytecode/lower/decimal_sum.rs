//! A fixed-scale sum over an int array fits in i64 even at maximum Java
//! array length. For long arrays, resume the verified loop in arbitrary
//! precision immediately after the first overflowing operation.
use super::*;
use crate::java::classfile::Number;

pub(super) struct Sum {
    array: u32,
    subtract: bool,
    wide: Option<Wide>,
    owner: Option<u32>,
    verified: usize,
    rate: Option<Rate>,
    rounding_init: Option<u32>,
}

#[derive(Clone, Copy)]
struct Rate {
    factor: i64,
    divisor: i64,
    rounding: Rounding,
}

#[derive(Clone, Copy)]
enum Rounding {
    HalfEven,
    Bias { positive: i64, negative: i64 },
}

struct Wide {
    head: usize,
    scale: i32,
    factory: Option<u32>,
    operation: Option<u32>,
}

impl Sum {
    pub(super) fn recognize<R: Read + Seek>(
        ops: &[(usize, Op)],
        signature: &Signature,
        link: &Linker<R>,
    ) -> Option<Self> {
        use Op::*;
        use Value::{Int, Long, Ref};
        let [Ref(array)] = signature.params.as_slice() else {
            return None;
        };
        let Some(Component::Primitive(kind @ (b'I' | b'J'))) = link.classes.component(*array)
        else {
            return None;
        };
        if signature.result != Some(Long) {
            return None;
        }
        let [
            (_, Constant(Number::Long(0))),
            (_, Constant(Number::Int(scale))),
            (_, first),
            (_, Store(Ref(_), 1)),
            (_, Constant(Number::Int(0))),
            (_, Store(Int, 2)),
            (head, Load(Int, 2)),
            (_, Load(Ref(_), 0)),
            (_, ArrayLength),
            (
                _,
                Branch {
                    target,
                    comparison:
                        Comparison::Int {
                            instruction: W::I32GeS,
                            unary: false,
                        },
                },
            ),
            (_, Load(Ref(_), 1)),
            (_, Load(Ref(_), 0)),
            (_, Load(Int, 2)),
            (
                _,
                ArrayAccess {
                    element: Element::Primitive(load),
                    write: false,
                },
            ),
            operands @ ..,
            (_, add),
            (_, Store(Ref(_), 1)),
            (_, Increment(2, 1)),
            (_, Jump(back)),
            (exit, Load(Ref(_), 1)),
            (_, Constant(Number::Int(power))),
            (_, shift),
            (_, exact),
            (_, Return(Some(Long))),
        ] = ops
        else {
            return None;
        };
        let operands = match (kind, operands) {
            (b'I', [(_, Numeric { instructions, .. }), rest @ ..])
                if matches!(instructions.as_slice(), [W::I64ExtendI32S]) =>
            {
                rest
            }
            (b'J', [_, _]) => operands,
            _ => return None,
        };
        let [(_, Constant(Number::Int(item))), (_, second), extra @ ..] = operands else {
            return None;
        };
        if *load != kind || head != back || exit != target || scale != item || scale != power {
            return None;
        }
        let decimal_call = |op: &Op, name: &str, desc: &str| {
            let Call {
                kind,
                method,
                interface: false,
                ..
            } = op
            else {
                return false;
            };
            method.class == "java/math/BigDecimal"
                && method.name == name
                && method.descriptor == desc
                && if name == "valueOf" {
                    matches!(kind, CallKind::Static)
                } else {
                    matches!(kind, CallKind::Virtual)
                }
        };
        const BINARY: &str = "(Ljava/math/BigDecimal;)Ljava/math/BigDecimal;";
        let subtract = decimal_call(add, "subtract", BINARY);
        if !subtract && !decimal_call(add, "add", BINARY) {
            return None;
        }
        for (op, name, desc) in [
            (first, "valueOf", "(JI)Ljava/math/BigDecimal;"),
            (second, "valueOf", "(JI)Ljava/math/BigDecimal;"),
            (shift, "scaleByPowerOfTen", "(I)Ljava/math/BigDecimal;"),
            (exact, "longValueExact", "()J"),
        ] {
            if !decimal_call(op, name, desc) {
                return None;
            }
        }
        let rate = match extra {
            [] => None,
            [
                (_, Constant(Number::Long(factor))),
                (_, Constant(Number::Int(places @ 1..=9))),
                (_, factory),
                (_, multiply),
                (_, Constant(Number::Int(output))),
                (
                    _,
                    Field {
                        field,
                        write: false,
                        is_static: true,
                        ..
                    },
                ),
                (_, round),
            ] if scale == output
                && scale.checked_add(*places).is_some()
                && field.class == "java/math/RoundingMode"
                && field.descriptor == "Ljava/math/RoundingMode;"
                && decimal_call(factory, "valueOf", "(JI)Ljava/math/BigDecimal;")
                && decimal_call(
                    multiply,
                    "multiply",
                    "(Ljava/math/BigDecimal;)Ljava/math/BigDecimal;",
                )
                && decimal_call(
                    round,
                    "setScale",
                    "(ILjava/math/RoundingMode;)Ljava/math/BigDecimal;",
                ) =>
            {
                let divisor = 10i64.pow(*places as u32);
                // At most 2^31 * 2 per row, strictly fewer than 2^31
                // rows. Even the unrounded product fits for 9 places.
                if factor.unsigned_abs() > (2 * divisor) as u64 {
                    return None;
                }
                // Signed division truncates toward zero. Adjust the dividend
                // by at most divisor - 1, safely below the i64 limit above.
                let away = divisor - 1;
                let half = divisor / 2;
                let bias = |positive, negative| Rounding::Bias { positive, negative };
                let rounding = match field.name.as_str() {
                    "HALF_EVEN" => Rounding::HalfEven,
                    "HALF_UP" => bias(half, -half),
                    "HALF_DOWN" => bias(half - 1, 1 - half),
                    "UP" => bias(away, -away),
                    "DOWN" => bias(0, 0),
                    "CEILING" => bias(away, 0),
                    "FLOOR" => bias(0, -away),
                    _ => return None, // UNNECESSARY can throw on any row.
                };
                Some(Rate {
                    factor: *factor,
                    divisor,
                    rounding,
                })
            }
            _ => return None,
        };
        Some(Self {
            array: *array,
            subtract,
            wide: (kind == b'J').then_some(Wide {
                head: *head,
                scale: *scale,
                factory: None,
                operation: None,
            }),
            owner: None,
            verified: 0,
            rate,
            rounding_init: None,
        })
    }

    // Wait for normal resolution of both factories and all virtual calls.
    pub(super) fn observe<R: Read + Seek>(
        &mut self,
        op: &Op,
        emitted: &[W<'static>],
        link: &Linker<R>,
    ) {
        if let (Op::Field { .. }, [W::Call(init), W::GlobalGet(_)]) = (op, emitted) {
            self.rounding_init = Some(*init);
        }
        let Op::Call { kind, method, .. } = op else {
            return;
        };
        let [.., W::Call(f)] = emitted else { return };
        if matches!(kind, CallKind::Static) {
            let Some(Temporary::Decimal {
                owner,
                scaled: true,
            }) = link.temporary_result(*f)
            else {
                return;
            };
            if emitted.len() != 1 || *self.owner.get_or_insert(owner) != owner {
                return;
            }
        } else if !link.checks_virtual_receiver(*f) {
            return;
        }
        if let Some(wide) = &mut self.wide {
            match method.name.as_str() {
                "valueOf" => wide.factory = Some(*f),
                "add" | "subtract" => wide.operation = Some(*f),
                _ => {}
            }
        }
        self.verified += 1;
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        locals: &mut Locals,
        link: &mut Linker<R>,
        labels: &BTreeMap<usize, u32>,
    ) -> Instructions {
        let mut code = Instructions::new();
        let required = if self.rate.is_some() {
            if self.rounding_init.is_none() {
                return code;
            }
            8
        } else {
            5
        };
        let Some(owner) = self.owner.filter(|_| self.verified == required) else {
            return code;
        };
        let i = locals.index(Location::Temporary(0), Value::Int);
        let total = locals.index(Location::Temporary(1), Value::Long);
        let cast = || W::RefCastNonNull(HeapType::Concrete(self.array));
        // On null or concurrent access leave all locals untouched and let
        // the original method handle scheduling, checks and diagnostics.
        code.extend([
            W::Block(BlockType::Empty),
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(self.array)),
            W::I32Eqz,
            W::BrIf(0),
            W::Call(link.single_threaded_scan()),
            W::I32Eqz,
            W::BrIf(0),
            W::Call(link.initialize(owner)),
        ]);
        if let Some(init) = self.rounding_init {
            // An empty input never reaches the RoundingMode field read.
            code.extend([
                W::LocalGet(0),
                cast(),
                W::ArrayLen,
                W::If(BlockType::Empty),
                W::Call(init),
                W::End,
            ]);
        }
        code.extend([
            W::I32Const(0),
            W::LocalSet(i),
            W::I64Const(0),
            W::LocalSet(total),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(i),
            W::LocalGet(0),
            cast(),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(total),
            W::LocalGet(0),
            cast(),
            W::LocalGet(i),
            W::ArrayGet(self.array),
        ]);
        let op = if self.subtract { W::I64Sub } else { W::I64Add };
        if let Some(wide) = self.wide {
            let (Some(factory), Some(operation), Some(&resume)) =
                (wide.factory, wide.operation, labels.get(&wide.head))
            else {
                return vec![];
            };
            let item = locals.index(Location::Temporary(2), Value::Long);
            let result = locals.index(Location::Temporary(3), Value::Long);
            let accumulator = locals.index(Location::Java(1), Value::Ref(owner));
            let next = locals.index(Location::Java(2), Value::Int);
            let pc = locals.index(Location::ProgramCounter, Value::Int);
            // Signed overflow: (a ^ r) & (b ^ r) for addition,
            // (a ^ r) & (a ^ b) for subtraction. Keep a and b intact.
            code.extend([
                W::LocalTee(item),
                op,
                W::LocalSet(result),
                W::LocalGet(total),
                W::LocalGet(result),
                W::I64Xor,
                W::LocalGet(item),
                W::LocalGet(if self.subtract { total } else { result }),
                W::I64Xor,
                W::I64And,
                W::I64Const(0),
                W::I64LtS,
                W::If(BlockType::Empty),
                W::LocalGet(total),
                W::I32Const(wide.scale),
                W::Call(factory),
                W::LocalGet(item),
                W::I32Const(wide.scale),
                W::Call(factory),
                W::Call(operation),
                W::LocalSet(accumulator),
                W::LocalGet(i),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(next),
                W::I32Const(resume as i32),
                W::LocalSet(pc),
                W::Br(3),
                W::End,
                W::LocalGet(result),
            ]);
        } else {
            code.push(W::I64ExtendI32S);
            if let Some(rate) = self.rate {
                rounded_product(rate, locals, &mut code);
            }
            code.push(op);
        }
        code.extend([
            W::LocalSet(total),
            W::LocalGet(i),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(i),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(total),
            W::Return,
            W::End,
        ]);
        code
    }
}

fn rounded_product(rate: Rate, locals: &mut Locals, code: &mut Instructions) {
    let Rate {
        factor,
        divisor,
        rounding,
    } = rate;
    let x = locals.index(Location::Temporary(2), Value::Long);
    code.extend([W::I64Const(factor), W::I64Mul]);
    if let Rounding::Bias { positive, negative } = rounding {
        if positive != 0 || negative != 0 {
            code.extend([
                W::LocalTee(x),
                W::I64Const(negative),
                W::I64Const(positive),
                W::LocalGet(x),
                W::I64Const(0),
                W::I64LtS,
                W::Select,
                W::I64Add,
            ]);
        }
        code.extend([W::I64Const(divisor), W::I64DivS]);
        return;
    }
    // For HALF_EVEN, 2*abs(remainder) + (quotient & 1) > divisor
    // selects exactly the cases rounded away from zero, including odd ties.
    let q = locals.index(Location::Temporary(3), Value::Long);
    let sign = locals.index(Location::Temporary(4), Value::Long);
    code.extend([
        W::LocalTee(x),
        W::I64Const(63),
        W::I64ShrS,
        W::LocalSet(sign),
        W::LocalGet(x),
        W::I64Const(divisor),
        W::I64DivS,
        W::LocalSet(q),
        W::LocalGet(x),
        W::I64Const(divisor),
        W::I64RemS,
        W::LocalGet(sign),
        W::I64Xor,
        W::LocalGet(sign),
        W::I64Sub,
        W::I64Const(1),
        W::I64Shl,
        W::LocalGet(q),
        W::I64Const(1),
        W::I64And,
        W::I64Add,
        W::I64Const(divisor),
        W::I64GtS,
        W::If(BlockType::Result(ValType::I64)),
        W::LocalGet(q),
        W::LocalGet(sign),
        W::I64Const(1),
        W::I64Or,
        W::I64Add,
        W::Else,
        W::LocalGet(q),
        W::End,
    ]);
}
