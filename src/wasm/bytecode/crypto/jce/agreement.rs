//! Two-party key agreement. Keys remain in their OpenSSL handles. The result
//! is consumed once, retaining the private key for the next exchange.
use super::*;
const PRIVATE: u32 = 0;
const RESULT: u32 = 1;

pub(super) fn emit<R: Read + Seek>(
    kind: Class,
    desc: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let bytes = l.classes.load("[B")?;
    let private = l.classes.load_builtin(Builtin::Crypto(PrivateKeyImpl));
    let invalid = Builtin::Crypto(InvalidKey);
    match desc {
        WITH_RANDOM | SPEC_RANDOM => {
            if desc == SPEC_RANDOM {
                c.extend([LocalGet(2), RefIsNull, I32Eqz]);
                fail_if(Builtin::Crypto(InvalidParameters), l, c);
            }
            c.extend([
                LocalGet(1),
                RefTestNonNull(HeapType::Concrete(private)),
                I32Eqz,
            ]);
            fail_if(invalid, l, c);
            field(private, 0, 1, c);
            let algorithm = match kind {
                DhAgreement => 0,
                EcAgreement => 1,
                XdhAgreement => 2,
                X25519Agreement => 3,
                X448Agreement => 4,
                _ => unreachable!(),
            };
            c.extend([
                RefAsNonNull,
                I32Const(algorithm),
                Call(l.import(Import::AgreementAccepts)),
                I32Eqz,
            ]);
            fail_if(invalid, l, c);
            field(id, RESULT, 0, c);
            c.extend([RefIsNull, I32Eqz, If(E)]);
            field(id, RESULT, 0, c);
            c.extend([cast(bytes), I32Const(0), I32Const(0)]);
            field(id, RESULT, 0, c);
            c.extend([cast(bytes), ArrayLen, ArrayFill(bytes), End]);
            set_field(id, RESULT, [RefNull(NULL_REF)], c);
            set_field(id, PRIVATE, [LocalGet(1)], c);
        }
        PHASE => {
            field(id, PRIVATE, 0, c);
            c.extend([LocalTee(3), RefIsNull, LocalGet(2), I32Eqz, I32Or]);
            field(id, RESULT, 0, c);
            c.extend([RefIsNull, I32Eqz, I32Or]);
            fail_if(Builtin::IllegalStateException, l, c);
            let public = l.classes.load_builtin(Builtin::Crypto(PublicKeyImpl));
            c.extend([
                LocalGet(1),
                RefTestNonNull(HeapType::Concrete(public)),
                I32Eqz,
            ]);
            fail_if(invalid, l, c);
            field(private, 0, 3, c);
            c.push(RefAsNonNull);
            field(public, 0, 1, c);
            c.extend([
                RefAsNonNull,
                I32Const(0),
                ArrayNewDefault(bytes),
                Call(l.import(Import::AgreementDerive)),
                LocalTee(3),
                RefIsNull,
            ]);
            fail_if(invalid, l, c);
            set_field(id, RESULT, [LocalGet(3)], c);
            c.push(RefNull(NULL_REF));
            return Ok(vec![PAYLOAD]);
        }
        _ => {
            let slot = match desc {
                "()[B" => 1,
                SECRET => 2,
                "([BI)I" => 3,
                _ => unreachable!(),
            };
            if desc == SECRET {
                nonnull_with(1, Builtin::Crypto(NoAlgorithm), l, c);
                let equals = virtual_call(
                    Builtin::String,
                    "equalsIgnoreCase",
                    "(Ljava/lang/String;)Z",
                    l,
                )?;
                c.extend([
                    LocalGet(1),
                    literal("TlsPremasterSecret", l),
                    Call(equals),
                    LocalTee(4),
                ]);
                if l.classes.target_release() >= 25 {
                    c.extend([LocalGet(1), literal("Generic", l), Call(equals), I32Or]);
                }
                c.push(I32Eqz);
                fail_if(Builtin::Crypto(NoAlgorithm), l, c);
            }
            field(id, RESULT, 0, c);
            c.extend([LocalTee(slot), RefIsNull]);
            fail_if(Builtin::IllegalStateException, l, c);
            if slot == 1 {
                set_field(id, RESULT, [RefNull(NULL_REF)], c);
                c.push(LocalGet(slot));
                return Ok(vec![PAYLOAD]);
            }
            if desc == SECRET {
                // TLS uses the unsigned DH value without modulus padding.
                // The raw and Generic forms keep the full OpenSSL output width.
                if kind == DhAgreement {
                    c.extend([
                        LocalGet(4),
                        If(E),
                        Block(E),
                        Loop(E),
                        LocalGet(5),
                        I32Const(1),
                        I32Add,
                    ]);
                    array_length(slot, bytes, c);
                    c.extend([
                        I32GeU,
                        BrIf(1),
                        LocalGet(slot),
                        cast(bytes),
                        LocalGet(5),
                        ArrayGetU(bytes),
                        BrIf(1),
                        LocalGet(5),
                        I32Const(1),
                        I32Add,
                        LocalSet(5),
                        Br(0),
                        End,
                        End,
                        literal("TlsPremasterSecret", l),
                        LocalSet(1),
                        End,
                    ]);
                }
                let (ty, init) = constructor(
                    id,
                    Builtin::Crypto(SecretKeySpec),
                    "([BIILjava/lang/String;)V",
                    l,
                )?;
                c.extend([
                    StructNewDefault(ty),
                    LocalTee(3),
                    LocalGet(slot),
                    LocalGet(5),
                ]);
                array_length(slot, bytes, c);
                c.extend([LocalGet(5), I32Sub, LocalGet(1), Call(init), LocalGet(3)]);
            } else {
                nonnull_with(1, Builtin::Crypto(ShortBuffer), l, c);
                array_length(1, bytes, c);
                c.extend([LocalGet(2), I32LtU]);
                fail_if(Builtin::Crypto(ShortBuffer), l, c);
                array_length(1, bytes, c);
                c.extend([LocalGet(2), I32Sub]);
                array_length(slot, bytes, c);
                c.push(I32LtU);
                fail_if(Builtin::Crypto(ShortBuffer), l, c);
                c.extend([
                    LocalGet(1),
                    cast(bytes),
                    LocalGet(2),
                    LocalGet(slot),
                    cast(bytes),
                    I32Const(0),
                ]);
                array_length(slot, bytes, c);
                c.push(ArrayCopy {
                    array_type_index_dst: bytes,
                    array_type_index_src: bytes,
                });
                array_length(slot, bytes, c);
            }
            c.extend([LocalGet(slot), cast(bytes), I32Const(0), I32Const(0)]);
            array_length(slot, bytes, c);
            c.push(ArrayFill(bytes));
            set_field(id, RESULT, [RefNull(NULL_REF)], c);
            return Ok(if desc == SECRET {
                vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]
            } else {
                vec![PAYLOAD]
            });
        }
    }
    Ok(vec![])
}
