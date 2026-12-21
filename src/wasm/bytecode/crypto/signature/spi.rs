//! Java providers use virtual engine methods. The native implementation has
//! a non-null OpenSSL handle and stays on the direct import path.
use super::*;
use crate::java::classfile::{MethodRef, PROTECTED};
use crate::wasm::bytecode::{
    collections,
    documents::throw,
    exceptions::{self, TAG, throw_new_with_message},
};
use W::*;
const SPI: Builtin = Builtin::Crypto(SignatureSpi);
const E: BlockType = BlockType::Empty;
pub(super) const SIGN: i32 = 2;
const VERIFY: i32 = 3;
const ONE: &str = "(Ljava/security/PrivateKey;)V";
const RANDOM: &str = "(Ljava/security/PrivateKey;Ljava/security/SecureRandom;)V";
const VERIFY_KEY: &str = "(Ljava/security/PublicKey;)V";
const BUFFER: &str = "(Ljava/nio/ByteBuffer;)V";
const RANGE: &str = "([BII)V";
const PARAM: &str = "(Ljava/security/spec/AlgorithmParameterSpec;)V";
const GET: &str = "()Ljava/security/AlgorithmParameters;";
const LEGACY_SET: &str = "(Ljava/lang/String;Ljava/lang/Object;)V";
const LEGACY_GET: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
type Code = Vec<W<'static>>;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::crypto) enum Method {
    New,
    Init,
    Abstract,
    Random,
    Buffer,
    Sign,
    Verify,
    Unsupported,
}
impl Method {
    runtime_methods! {
      [pub(super) fn] class,name,descriptor => Self;
      (Signature, "<init>", "(Ljava/lang/String;)V") => Self::Init,
      (SignatureSpi,"<init>","()V")=>Self::New,
      (SignatureSpi,"engineInitVerify",VERIFY_KEY)=>Self::Abstract,
      (SignatureSpi,"engineInitSign",ONE)=>Self::Abstract,
      (SignatureSpi,"engineInitSign",RANDOM)=>Self::Random,
      (SignatureSpi,"engineUpdate","(B)V"|RANGE)=>Self::Abstract,
      (SignatureSpi,"engineUpdate",BUFFER)=>Self::Buffer,
      (SignatureSpi,"engineSign","()[B")=>Self::Abstract,
      (SignatureSpi,"engineSign","([BII)I")=>Self::Sign,
      (SignatureSpi,"engineVerify","([B)Z")=>Self::Abstract,
      (SignatureSpi,"engineVerify","([BII)Z")=>Self::Verify,
      (SignatureSpi,"engineGetParameter",LEGACY_GET)=>Self::Abstract,
      (SignatureSpi,"engineSetParameter",LEGACY_SET)=>Self::Abstract,
      (SignatureSpi,"engineSetParameter",PARAM)=>Self::Unsupported,
      (SignatureSpi,"engineGetParameters",GET)=>Self::Unsupported,
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::New => PUBLIC,
            Self::Abstract => PROTECTED | ABSTRACT,
            _ => PROTECTED,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::New => {}
            Self::Init => set_field(class, 2, [LocalGet(1)], c),
            Self::Abstract => c.push(Unreachable),
            Self::Unsupported => throw(Builtin::UnsupportedOperationException, l, c),
            Self::Random => {
                set_field(class, 1, [LocalGet(2)], c);
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    Call(engine(class, "engineInitSign", ONE, l)?),
                ]);
            }
            Self::Buffer => {
                let update = engine(class, "engineUpdate", RANGE, l)?;
                exceptions::open_catch(c);
                let mut locals = super::super::digest::update_buffer(update, l, c)?;
                c.push(Return);
                exceptions::close_catch(c);
                let (err, init) = collections::constructor(
                    class,
                    PROVIDER_ERROR,
                    "(Ljava/lang/String;Ljava/lang/Throwable;)V",
                    l,
                )?;
                c.extend([
                    LocalTee(6),
                    RefTestNonNull(HeapType::Concrete(l.exception(SIGNATURE_ERROR))),
                    I32Eqz,
                    If(E),
                    LocalGet(6),
                    Throw(TAG),
                    End,
                    StructNewDefault(err),
                    LocalTee(7),
                    literal("update() failed", l),
                    LocalGet(6),
                    Call(init),
                    LocalGet(7),
                    Throw(TAG),
                ]);
                locals.extend([PAYLOAD, PAYLOAD]);
                return Ok(locals);
            }
            Self::Sign | Self::Verify => {
                let bytes = l.classes.load("[B")?;
                let copy = static_call(
                    class,
                    Builtin::System,
                    "arraycopy",
                    "(Ljava/lang/Object;ILjava/lang/Object;II)V",
                    l,
                )?;
                if matches!(self, Self::Verify) {
                    c.extend([LocalGet(3), I32Const(0), I32LtS]);
                    fail_if(Builtin::NegativeArraySizeException, l, c);
                    c.extend([
                        LocalGet(1),
                        LocalGet(2),
                        LocalGet(3),
                        ArrayNewDefault(bytes),
                        LocalTee(4),
                        I32Const(0),
                        LocalGet(3),
                        Call(copy),
                        LocalGet(0),
                        LocalGet(4),
                        Call(engine(class, "engineVerify", "([B)Z", l)?),
                    ]);
                    return Ok(vec![PAYLOAD]);
                }
                c.extend([
                    LocalGet(0),
                    Call(engine(class, "engineSign", "()[B", l)?),
                    LocalSet(4),
                ]);
                nonnull(4, l, c);
                array_length(4, bytes, c);
                c.extend([LocalTee(5), LocalGet(3), I32GtS, If(E)]);
                throw_new_with_message(
                    l.exception(SIGNATURE_ERROR),
                    literal("partial signatures not returned", l),
                    c,
                );
                c.push(End);
                nonnull(1, l, c);
                array_length(1, bytes, c);
                c.extend([LocalGet(2), I32Sub, LocalGet(5), I32LtS, If(E)]);
                throw_new_with_message(
                    l.exception(SIGNATURE_ERROR),
                    literal(
                        "insufficient space in the output buffer to store the signature",
                        l,
                    ),
                    c,
                );
                c.extend([
                    End,
                    LocalGet(4),
                    I32Const(0),
                    LocalGet(1),
                    LocalGet(2),
                    LocalGet(5),
                    Call(copy),
                    LocalGet(5),
                ]);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
        }
        Ok(vec![])
    }
}
fn engine<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    l: &mut Linker<R>,
) -> Result<u32> {
    Ok(l.virtual_call(
        class,
        &MethodRef {
            class: SPI.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )?
    .0)
}
fn guest(class: u32, c: &mut Code) {
    field(class, 0, 0, c);
    c.extend([RefIsNull, If(E), LocalGet(0)]);
}
pub(super) fn state(direction: i32) -> i32 {
    if direction == sig::SIGN { SIGN } else { VERIFY }
}
pub(super) fn set_state(class: u32, direction: i32, c: &mut Code) {
    set_field(class, 4, [I32Const(state(direction))], c);
}
pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    direction: i32,
    random: bool,
    key: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    guest(class, c);
    c.push(LocalGet(key));
    let (name, desc) = if direction == sig::VERIFY {
        ("engineInitVerify", VERIFY_KEY)
    } else if random {
        c.push(LocalGet(2));
        ("engineInitSign", RANDOM)
    } else {
        ("engineInitSign", ONE)
    };
    c.push(Call(engine(class, name, desc, l)?));
    set_state(class, direction, c);
    c.extend([Return, End]);
    Ok(())
}
pub(super) fn dispatch<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let (name, desc, count) = match op {
        Op::Provider => {
            field(class, 0, 0, c);
            c.extend([RefIsNull, If(E), NULL, Return, End]);
            return Ok(());
        }
        Op::GetParameters => ("engineGetParameters", GET, 0),
        Op::SetParameters => ("engineSetParameter", PARAM, 1),
        Op::Legacy(true) => ("engineSetParameter", LEGACY_SET, 2),
        Op::Legacy(false) => ("engineGetParameter", LEGACY_GET, 1),
        _ => return Ok(()),
    };
    guest(class, c);
    c.extend((1..=count).map(LocalGet));
    c.extend([Call(engine(class, name, desc, l)?), Return, End]);
    Ok(())
}
pub(super) fn update<R: Read + Seek>(
    class: u32,
    input: Input,
    bytes: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    guest(class, c);
    c.push(LocalGet(1));
    let desc = match input {
        Input::Array => {
            c.push(I32Const(0));
            array_length(1, bytes, c);
            RANGE
        }
        Input::Range => {
            c.extend([LocalGet(2), LocalGet(3)]);
            RANGE
        }
        Input::Byte => "(B)V",
        Input::Buffer => BUFFER,
    };
    c.extend([Call(engine(class, "engineUpdate", desc, l)?), Return, End]);
    Ok(())
}
pub(super) fn finish<R: Read + Seek>(
    class: u32,
    verify: bool,
    range: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    guest(class, c);
    if verify || range {
        c.push(LocalGet(1));
    }
    if range {
        c.extend([LocalGet(2), LocalGet(3)]);
    }
    let (name, desc) = match (verify, range) {
        (true, true) => ("engineVerify", "([BII)Z"),
        (true, false) => ("engineVerify", "([B)Z"),
        (false, true) => ("engineSign", "([BII)I"),
        (false, false) => ("engineSign", "()[B"),
    };
    c.extend([Call(engine(class, name, desc, l)?), Return, End]);
    Ok(())
}
