//! Parameter and coordinate objects exposed through java.security.interfaces.
use super::*;

const BIG: &str = "()Ljava/math/BigInteger;";
const INTEGER: Builtin = Builtin::Crypto(BigInteger);
const INVALID: Builtin = Builtin::IllegalArgumentException;
const NULL: Builtin = Builtin::NullPointerException;

pub(super) fn fields(class: Class) -> &'static [ValType] {
    match class {
        DsaParameterSpec | RsaOtherPrimeInfo => &[PAYLOAD; 3],
        EcParameterSpec => &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
        EcPoint => &[PAYLOAD; 2],
        EcFieldFp => &[PAYLOAD],
        EllipticCurve => &[PAYLOAD; 4],
        EdEcPoint => &[ValType::I32, PAYLOAD],
        EcField => &[],
        _ => unreachable!(),
    }
}

#[derive(Clone, Copy)]
pub(super) enum Op {
    Abstract,
    Init(u32),
    Get(u32),
    Seed,
    Size,
    Equals,
    Hash,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (DsaParameterSpec | RsaOtherPrimeInfo, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;Ljava/math/BigInteger;)V") => Self::Init(3),
        (DsaParameterSpec | EcFieldFp, "getP", BIG) => Self::Get(0),
        (DsaParameterSpec, "getQ", BIG) => Self::Get(1),
        (DsaParameterSpec, "getG", BIG) => Self::Get(2),
        (RsaOtherPrimeInfo, "getPrime", BIG) => Self::Get(0),
        (RsaOtherPrimeInfo, "getExponent", BIG) => Self::Get(1),
        (RsaOtherPrimeInfo, "getCrtCoefficient", BIG) => Self::Get(2),
        (EdEcPoint, "<init>", "(ZLjava/math/BigInteger;)V") => Self::Init(2),
        (EdEcPoint, "isXOdd", "()Z") => Self::Get(0),
        (EdEcPoint, "getY", BIG) => Self::Get(1),
        (EcPoint, "<init>", "(Ljava/math/BigInteger;Ljava/math/BigInteger;)V") => Self::Init(2),
        (EcPoint, "getAffineX", BIG) => Self::Get(0),
        (EcPoint, "getAffineY", BIG) => Self::Get(1),
        (EcParameterSpec, "<init>", "(Ljava/security/spec/EllipticCurve;Ljava/security/spec/ECPoint;Ljava/math/BigInteger;I)V") => Self::Init(4),
        (EcParameterSpec, "getCurve", "()Ljava/security/spec/EllipticCurve;") => Self::Get(0),
        (EcParameterSpec, "getGenerator", "()Ljava/security/spec/ECPoint;") => Self::Get(1),
        (EcParameterSpec, "getOrder", BIG) => Self::Get(2),
        (EcParameterSpec, "getCofactor", "()I") => Self::Get(3),
        (EcField, "getFieldSize", "()I") => Self::Abstract,
        (EcFieldFp, "<init>", "(Ljava/math/BigInteger;)V") => Self::Init(1),
        (EcFieldFp, "getFieldSize", "()I") => Self::Size,
        (EllipticCurve, "<init>", "(Ljava/security/spec/ECField;Ljava/math/BigInteger;Ljava/math/BigInteger;)V") => Self::Init(3),
        (EllipticCurve, "<init>", "(Ljava/security/spec/ECField;Ljava/math/BigInteger;Ljava/math/BigInteger;[B)V") => Self::Init(4),
        (EllipticCurve, "getField", "()Ljava/security/spec/ECField;") => Self::Get(0),
        (EllipticCurve, "getA", BIG) => Self::Get(1),
        (EllipticCurve, "getB", BIG) => Self::Get(2),
        (EllipticCurve, "getSeed", "()[B") => Self::Seed,
        (EcPoint | EcFieldFp | EllipticCurve, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (EcPoint | EcFieldFp | EllipticCurve, "hashCode", "()I") => Self::Hash,
    }

    pub(super) fn flags(self, class: Class) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Get(_) if class == RsaOtherPrimeInfo => FINAL,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Init(n) => {
                validate(owner, l, c)?;
                let seed = owner == EllipticCurve && n == 4;
                for i in 0..(n - u32::from(seed)) {
                    set_field(class, i, [W::LocalGet(i + 1)], c);
                }
                if seed {
                    clone_array(l.classes.load("[B")?, 4, 5, 6, true, c);
                    set_field(class, 3, [W::LocalGet(5)], c);
                    return Ok(vec![PAYLOAD, ValType::I32]);
                }
            }
            Self::Get(i) => field(class, i, 0, c),
            Self::Seed => {
                field(class, 3, 0, c);
                c.push(W::LocalSet(1));
                clone_array(l.classes.load("[B")?, 1, 2, 3, true, c);
                c.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Size => {
                field(class, 0, 0, c);
                c.push(W::Call(virtual_call(INTEGER, "bitLength", "()I", l)?));
            }
            Self::Equals | Self::Hash => {
                let equals = matches!(self, Self::Equals);
                if equals {
                    c.extend([
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::RefEq,
                        W::If(BlockType::Empty),
                        W::I32Const(1),
                        W::Return,
                        W::End,
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(class)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                // POINT_INFINITY has no coordinates and only equals itself.
                if owner == EcPoint {
                    for local in 0..=u32::from(equals) {
                        field(class, 0, local, c);
                        c.extend([
                            W::RefIsNull,
                            W::If(BlockType::Empty),
                            W::I32Const(0),
                            W::Return,
                            W::End,
                        ]);
                    }
                }
                // Curve equality and hashing deliberately exclude the seed.
                let count = match owner {
                    EcPoint => 2,
                    EllipticCurve => 3,
                    _ => 1,
                };
                for i in 0..count {
                    let receiver = if owner == EllipticCurve && i == 0 {
                        Builtin::Object
                    } else {
                        INTEGER
                    };
                    field(class, i, 0, c);
                    if equals {
                        field(class, i, 1, c);
                        c.push(W::Call(virtual_call(
                            receiver,
                            "equals",
                            "(Ljava/lang/Object;)Z",
                            l,
                        )?));
                        if i + 1 < count {
                            c.extend([
                                W::I32Eqz,
                                W::If(BlockType::Empty),
                                W::I32Const(0),
                                W::Return,
                                W::End,
                            ]);
                        }
                    } else {
                        c.push(W::Call(virtual_call(receiver, "hashCode", "()I", l)?));
                        // JDK shifts the first component by the sum of the remaining terms.
                        match (owner, i) {
                            (EcPoint, 0) => c.push(W::I32Const(5)),
                            (EcPoint, 1) => c.extend([W::I32Add, W::I32Shl]),
                            (EllipticCurve, 0) => c.push(W::I32Const(6)),
                            (EllipticCurve, 1) => c.extend([W::I32Const(4), W::I32Shl, W::I32Add]),
                            (EllipticCurve, 2) => {
                                c.extend([W::I32Const(2), W::I32Shl, W::I32Add, W::I32Shl])
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        Ok(vec![])
    }
}

fn reject<R: Read + Seek>(
    exception: Builtin,
    msg: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(l.exception(exception), literal(msg, l), c);
    c.push(W::End);
}

fn validate<R: Read + Seek>(
    owner: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let required: &[(u32, &str)] = match owner {
        EcPoint => &[
            (1, "affine coordinate x or y is null"),
            (2, "affine coordinate x or y is null"),
        ],
        EcParameterSpec => &[(1, "curve is null"), (2, "g is null"), (3, "n is null")],
        EdEcPoint => &[(2, "y must not be null")],
        EllipticCurve => &[
            (1, "field is null"),
            (2, "first coefficient is null"),
            (3, "second coefficient is null"),
        ],
        RsaOtherPrimeInfo => &[
            (1, "the prime parameter must be non-null"),
            (2, "the primeExponent parameter must be non-null"),
            (3, "the crtCoefficient parameter must be non-null"),
        ],
        _ => &[],
    };
    for &(arg, msg) in required {
        c.extend([W::LocalGet(arg), W::RefIsNull]);
        reject(NULL, msg, l, c);
    }
    match owner {
        EcFieldFp | EcParameterSpec => {
            let (arg, msg) = if owner == EcFieldFp {
                nonnull(1, l, c);
                (1, "p is not positive")
            } else {
                (3, "n is not positive")
            };
            c.extend([
                W::LocalGet(arg),
                W::Call(virtual_call(INTEGER, "signum", "()I", l)?),
                W::I32Const(0),
                W::I32LeS,
            ]);
            reject(INVALID, msg, l, c);
            if owner == EcParameterSpec {
                c.extend([W::LocalGet(4), W::I32Const(0), W::I32LeS]);
                reject(INVALID, "h is not positive", l, c);
            }
        }
        EllipticCurve => {
            let fp = instance(EcFieldFp, l);
            let get_p = virtual_call(Builtin::Crypto(EcFieldFp), "getP", BIG, l)?;
            let compare = virtual_call(INTEGER, "compareTo", "(Ljava/math/BigInteger;)I", l)?;
            let sign = virtual_call(INTEGER, "signum", "()I", l)?;
            c.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(fp)),
                W::If(BlockType::Empty),
            ]);
            for (arg, name) in [(2, "first"), (3, "second")] {
                c.extend([
                    W::LocalGet(1),
                    W::Call(get_p),
                    W::LocalGet(arg),
                    W::Call(compare),
                    W::I32Const(0),
                    W::I32LeS,
                ]);
                reject(INVALID, &format!("{name} coefficient is too large"), l, c);
                c.extend([W::LocalGet(arg), W::Call(sign), W::I32Const(0), W::I32LtS]);
                reject(INVALID, &format!("{name} coefficient is negative"), l, c);
            }
            c.push(W::End);
        }
        _ => {}
    }
    Ok(())
}
