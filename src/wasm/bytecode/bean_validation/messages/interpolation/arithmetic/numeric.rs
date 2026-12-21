//! Numeric promotion belongs to the operator, not to the whole expression.
//! EL rounds arbitrary-precision division to the scale of its left operand.
use super::*;
use crate::wasm::bytecode::crypto;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::wasm::bytecode::bean_validation::messages::interpolation) enum Kind {
    Long,
    Double,
    Integer,
    Decimal,
    Dynamic,
}
use Kind::*;

const BIG_INT: Builtin = Builtin::Crypto(crypto::Class::BigInteger);
const BIG_DEC: Builtin = Builtin::Crypto(crypto::Class::BigDecimal);

impl Kind {
    pub(super) fn promote(self, right: Self, op: char) -> Self {
        let has = |kind| self == kind || right == kind;
        match op {
            _ if has(Dynamic) => Dynamic,
            '%' if has(Decimal) || has(Double) => Double,
            '/' if has(Decimal) || has(Integer) => Decimal,
            '/' => Double,
            _ if has(Decimal) => Decimal,
            '=' if has(Double) => Double,
            _ if has(Integer) && has(Double) => Decimal,
            _ if has(Double) => Double,
            _ if has(Integer) => Integer,
            _ => Long,
        }
    }

    pub(in crate::wasm::bytecode::bean_validation::messages::interpolation) fn big(
        ty: &str,
    ) -> Option<Self> {
        match ty {
            "Ljava/math/BigDecimal;" => Some(Decimal),
            "Ljava/math/BigInteger;" => Some(Integer),
            _ => None,
        }
    }

    fn owner(self) -> Builtin {
        match self {
            Decimal => BIG_DEC,
            Integer => BIG_INT,
            _ => unreachable!(),
        }
    }

    pub(super) fn append<R: Read + Seek>(
        self,
        source: Self,
        mut body: Code,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        // Preserve the fresh receiver on the operand stack. Evaluating the
        // operand can itself call getters and reuse TEMP.
        let ctor = match (source, self) {
            (Double, Decimal) => Some("(D)V"),
            (Integer, Decimal) => Some("(Ljava/math/BigInteger;)V"),
            _ => None,
        };
        if let Some(descriptor) = ctor {
            let (class, init) = collections::constructor(0, BIG_DEC, descriptor, l)?;
            c.extend([
                W::StructNewDefault(class),
                W::LocalTee(TEMP),
                W::LocalGet(TEMP),
            ]);
            c.append(&mut body);
            c.push(W::Call(init));
            return Ok(());
        }
        c.append(&mut body);
        if source != self {
            match (source, self) {
                (Long, Double) => c.push(W::F64ConvertI64S),
                (Integer | Decimal, Double) => c.push(W::Call(virtual_call(
                    Builtin::Number,
                    "doubleValue",
                    "()D",
                    l,
                )?)),
                (Long, Integer | Decimal) => self.from_long(l, c)?,
                _ => unreachable!(),
            }
        }
        Ok(())
    }

    pub(in crate::wasm::bytecode::bean_validation::messages::interpolation) fn from_long<
        R: Read + Seek,
    >(
        self,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        let engine = l.builtin_instance(B(Engine));
        let descriptor = if self == Integer {
            "(J)Ljava/math/BigInteger;"
        } else {
            "(J)Ljava/math/BigDecimal;"
        };
        c.push(W::Call(static_call(
            engine,
            self.owner(),
            "valueOf",
            descriptor,
            l,
        )?));
        Ok(())
    }

    pub(super) fn negate<R: Read + Seek>(self, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
        let descriptor = if self == Integer {
            "()Ljava/math/BigInteger;"
        } else {
            "()Ljava/math/BigDecimal;"
        };
        c.push(W::Call(virtual_call(
            self.owner(),
            "negate",
            descriptor,
            l,
        )?));
        Ok(())
    }

    pub(super) fn binary<R: Read + Seek>(
        self,
        op: char,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        let name = match op {
            '+' => "add",
            '-' => "subtract",
            '*' => "multiply",
            '%' => "remainder",
            '/' => "divide",
            _ => unreachable!(),
        };
        let descriptor = if op == '/' {
            c.push(W::I32Const(4)); // BigDecimal.ROUND_HALF_UP
            "(Ljava/math/BigDecimal;I)Ljava/math/BigDecimal;"
        } else if self == Integer {
            "(Ljava/math/BigInteger;)Ljava/math/BigInteger;"
        } else {
            "(Ljava/math/BigDecimal;)Ljava/math/BigDecimal;"
        };
        c.push(W::Call(virtual_call(self.owner(), name, descriptor, l)?));
        Ok(())
    }

    pub(in crate::wasm::bytecode::bean_validation::messages::interpolation) fn compare<
        R: Read + Seek,
    >(
        self,
        equality: bool,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        // BigDecimal.equals is scale-sensitive. Relational tests use compareTo.
        if equality {
            c.push(W::Call(virtual_call(
                self.owner(),
                "equals",
                "(Ljava/lang/Object;)Z",
                l,
            )?));
            c.push(W::I32Eqz);
        } else {
            let desc = if self == Integer {
                "(Ljava/math/BigInteger;)I"
            } else {
                "(Ljava/math/BigDecimal;)I"
            };
            c.push(W::Call(virtual_call(self.owner(), "compareTo", desc, l)?));
        }
        c.extend([W::I64ExtendI32S, W::I64Const(0)]);
        Ok(())
    }
}
