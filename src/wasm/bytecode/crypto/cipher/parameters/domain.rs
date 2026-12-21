//! DH and DSA share the provider plumbing and snapshot their parameter specs.
use super::*;
use W::*;
const E: BlockType = BlockType::Empty;
const PRIME_SIZE: u32 = 3;
const SUBPRIME_OR_EXPONENT: u32 = 4;
const GENERATOR_KIND: u32 = 5;

pub(super) fn generator<R: Read + Seek>(
    kind: i32,
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let dsa = kind == jce::PARAM_DSA;
    field(class, GENERATOR_KIND, 0, c);
    c.extend([I32Const(kind), I32Eq, If(E)]);
    if let Op::Generate(spec, _) = op {
        let error = if spec {
            Builtin::Crypto(InvalidParameters)
        } else {
            Builtin::Crypto(InvalidParameter)
        };
        if spec {
            let (spec_class, prime, second) = if dsa {
                (DsaGenParameterSpec, "getPrimePLength", "getSubprimeQLength")
            } else {
                (DhGenParameters, "getPrimeSize", "getExponentSize")
            };
            let ty = instance(spec_class, l);
            c.push(LocalGet(1));
            l.type_test(ty, c);
            c.push(I32Eqz);
            fail_if(error, l, c);
            for (slot, method) in [(3, prime), (4, second)] {
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(Builtin::Crypto(spec_class), method, "()I", l)?),
                    LocalSet(slot),
                ]);
            }
        } else {
            c.extend([LocalGet(1), LocalSet(3)]);
            if dsa {
                c.push(I32Const(0));
            } else {
                field(class, SUBPRIME_OR_EXPONENT, 0, c);
            }
            c.push(LocalSet(4));
        }
        c.extend([
            LocalGet(3),
            I32Const(512),
            I32Sub,
            I32Const(512),
            I32LeU,
            LocalGet(3),
            I32Const(63),
            I32And,
            I32Eqz,
            I32And,
            LocalGet(3),
            I32Const(2048),
            I32Eq,
            I32Or,
            LocalGet(3),
            I32Const(3072),
            I32Eq,
            I32Or,
            I32Eqz,
        ]);
        if spec {
            c.extend([LocalGet(4), LocalGet(3), I32GtU, I32Or]);
        }
        fail_if(error, l, c);
        set_field(class, PRIME_SIZE, [LocalGet(3)], c);
        set_field(class, SUBPRIME_OR_EXPONENT, [LocalGet(4)], c);
    } else {
        c.extend([literal(if dsa { "DSA" } else { "DH" }, l), I32Const(kind)]);
        field(class, PRIME_SIZE, 0, c);
        field(class, SUBPRIME_OR_EXPONENT, 0, c);
        c.push(NULL);
        parameters(dsa, 1, 2, Builtin::Crypto(ProviderException), l, c);
        c.push(I32Const(0));
        field(class, 1, 0, c);
        c.extend([NULL, StructNew(instance(AlgorithmParameters, l))]);
    }
    c.extend([Return, End]);
    Ok(())
}

fn parameters<R: Read + Seek>(
    dsa: bool,
    g: u32,
    length: u32,
    error: Builtin,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let big = instance(BigInteger, l);
    if dsa {
        // The second reference scratch slot follows the integer locals.
        let q = if g == 1 { 3 } else { g + 3 };
        c.extend([
            Call(l.import(Import::DsaParameters)),
            StructNew(big),
            LocalSet(g),
            StructNew(big),
            LocalSet(q),
        ]);
        field(big, 0, g, c);
        c.push(RefIsNull);
        fail_if(error, l, c);
        c.extend([
            StructNew(big),
            LocalGet(q),
            LocalGet(g),
            StructNew(instance(DsaParameterSpec, l)),
        ]);
        return;
    }
    c.extend([
        Call(l.import(Import::DhParameters)),
        LocalSet(length),
        StructNew(big),
        LocalSet(g),
    ]);
    field(big, 0, g, c);
    c.push(RefIsNull);
    fail_if(error, l, c);
    c.extend([
        StructNew(big),
        LocalGet(g),
        LocalGet(length),
        StructNew(instance(DhParameters, l)),
    ]);
}

pub(super) fn dispatch<R: Read + Seek>(
    kind: i32,
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, KIND, 0, c);
    c.extend([I32Const(kind), I32Eq, If(E)]);
    let dsa = kind == jce::PARAM_DSA;
    let owner = if dsa { DsaParameterSpec } else { DhParameters };
    let spec = instance(owner, l);
    match op {
        Op::InitSpec => {
            check_spec(owner, l, c);
            c.extend([LocalGet(0), cast(class)]);
            let getters = if dsa {
                [
                    ("getP", "()Ljava/math/BigInteger;"),
                    ("getQ", "()Ljava/math/BigInteger;"),
                    ("getG", "()Ljava/math/BigInteger;"),
                ]
            } else {
                [
                    ("getP", "()Ljava/math/BigInteger;"),
                    ("getG", "()Ljava/math/BigInteger;"),
                    ("getL", "()I"),
                ]
            };
            for (name, desc) in getters {
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(Builtin::Crypto(owner), name, desc, l)?),
                ]);
            }
            c.extend([
                StructNew(spec),
                StructSet {
                    struct_type_index: class,
                    field_index: IV,
                },
            ]);
        }
        Op::GetSpec => {
            c.extend([
                LocalGet(1),
                Call(l.class_mirror(spec).1),
                Call(virtual_call(
                    Builtin::Class,
                    "isAssignableFrom",
                    "(Ljava/lang/Class;)Z",
                    l,
                )?),
                I32Eqz,
            ]);
            fail_if(SPEC_ERROR, l, c);
            field(class, IV, 0, c);
            c.push(LocalSet(2));
            for i in 0..3 {
                field(spec, i, 2, c);
            }
            c.push(StructNew(spec));
        }
        Op::Decode(format) => {
            nonnull(1, l, c);
            let scratch = if format { 3 } else { 2 };
            c.extend([
                LocalGet(0),
                cast(class),
                I32Const(0),
                I32Const(0),
                LocalGet(1),
                cast(l.classes.load("[B")?),
            ]);
            parameters(dsa, scratch, scratch + 1, Builtin::IOException, l, c);
            c.push(StructSet {
                struct_type_index: class,
                field_index: IV,
            });
        }
        Op::Describe | Op::Encode(_) => {
            let big = instance(BigInteger, l);
            for i in 0..3 {
                field(class, IV, 0, c);
                c.extend([
                    cast(spec),
                    StructGet {
                        struct_type_index: spec,
                        field_index: i,
                    },
                ]);
                if dsa || i < 2 {
                    c.extend([
                        cast(big),
                        StructGet {
                            struct_type_index: big,
                            field_index: 0,
                        },
                        RefAsNonNull,
                    ]);
                }
            }
            c.push(I32Const(0));
            if let Op::Encode(format) = op {
                let out = if format { 2 } else { 1 };
                c.extend([
                    ArrayNewDefault(l.classes.load("[B")?),
                    Call(l.import(if dsa {
                        Import::DsaParameterDer
                    } else {
                        Import::DhParameterDer
                    })),
                    LocalTee(out),
                    RefIsNull,
                ]);
                fail_if(Builtin::IOException, l, c);
                c.push(LocalGet(out));
            } else {
                c.extend([
                    ArrayNewDefault(l.classes.load("[C")?),
                    Call(l.import(if dsa {
                        Import::DsaParameterText
                    } else {
                        Import::DhParameterText
                    })),
                    StructNew(l.runtime_string()),
                ]);
            }
        }
        _ => unreachable!(),
    }
    c.extend([Return, End]);
    Ok(())
}
