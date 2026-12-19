//! Cipher streams keep the JCE state in Cipher. Buffered input is the
//! unconsumed portion of one update or the final block, never the whole file.
use super::*;
use crate::wasm::bytecode::{collections, instant::static_call, link::NULL_REF};
use W::{Call, I32Const as I, LocalGet as Get, LocalSet as Set, LocalTee as Tee};
use crate::wasm::bytecode::Code;
const E: BlockType = BlockType::Empty;
const SOURCE: u32 = 0;
const CIPHER: Builtin = Builtin::Crypto(Cipher);
const INPUT_CIPHER: u32 = 1;
const INPUT: u32 = 2;
const BUFFER: u32 = 3;
const POS: u32 = 4;
const END: u32 = 5;
const DONE: u32 = 6;
const CLOSED: u32 = 7;
pub(super) const INPUT_FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];
const OUTPUT_CIPHER: u32 = 2;
const OUTPUT_CLOSED: u32 = 1;
const UPDATE: &str = "([BII)[B";
const READ: &str = "([BII)I";
const WRITE: &str = "([BII)V";

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init(bool),
    Read(bool),
    Write(bool),
    Whole,
    Close,
    Flush,
    Skip,
    Available,
    Mark,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (CipherInputStream,"<init>","(Ljava/io/InputStream;)V")=>Self::Init(true),
        (CipherOutputStream,"<init>","(Ljava/io/OutputStream;)V")=>Self::Init(true),
        (CipherInputStream,"<init>","(Ljava/io/InputStream;Ljavax/crypto/Cipher;)V")=>Self::Init(false),
        (CipherOutputStream,"<init>","(Ljava/io/OutputStream;Ljavax/crypto/Cipher;)V")=>Self::Init(false),
        (CipherInputStream,"read","()I"|READ)=>Self::Read(descriptor==READ),
        (CipherInputStream,"read","([B)I")=>Self::Whole,
        (CipherInputStream,"skip","(J)J")=>Self::Skip,
        (CipherInputStream,"available","()I")=>Self::Available,
        (CipherInputStream,"markSupported","()Z")=>Self::Mark,
        (CipherOutputStream,"write","(I)V"|WRITE)=>Self::Write(descriptor==WRITE),
        (CipherOutputStream,"write","([B)V")=>Self::Whole,
        (CipherOutputStream,"flush","()V")=>Self::Flush,
        (CipherInputStream|CipherOutputStream,"close","()V")=>Self::Close,
    }
    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Init(true)) {
            crate::java::classfile::PROTECTED
        } else {
            PUBLIC
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let input = owner == CipherInputStream;
        let cipher = if input { INPUT_CIPHER } else { OUTPUT_CIPHER };
        let bytes = l.classes.load("[B")?;
        match self {
            Self::Init(default) => {
                set_field(class, SOURCE, [Get(1)], c);
                if input {
                    let size = if l.classes.target_release() >= 21 {
                        8192
                    } else {
                        512
                    };
                    set_field(class, INPUT, [I(size), W::ArrayNewDefault(bytes)], c);
                }
                if default {
                    let (ty, init) =
                        collections::constructor(class, Builtin::Crypto(NullCipher), "()V", l)?;
                    c.extend([W::StructNewDefault(ty), Tee(2), Call(init)]);
                }
                set_field(class, cipher, [Get(2)], c);
                if default {
                    return Ok(vec![PAYLOAD]);
                }
            }
            Self::Whole => {
                nonnull(1, l, c);
                let (name, desc) = if input {
                    ("read", READ)
                } else {
                    ("write", WRITE)
                };
                c.extend([
                    Get(0),
                    Get(1),
                    I(0),
                    Get(1),
                    cast(bytes),
                    W::ArrayLen,
                    Call(virtual_call(Builtin::Crypto(owner), name, desc, l)?),
                ]);
            }
            Self::Mark => c.push(I(0)),
            Self::Available => remaining(class, c),
            Self::Skip => {
                c.extend([
                    Get(1),
                    W::I64Const(0),
                    W::I64LeS,
                    W::If(E),
                    W::I64Const(0),
                    W::Return,
                    W::End,
                ]);
                remaining(class, c);
                c.extend([
                    W::I64ExtendI32U,
                    Tee(2),
                    Get(1),
                    W::I64GtS,
                    W::If(E),
                    Get(1),
                    Set(2),
                    W::End,
                ]);
                advance(class, &[Get(2), W::I32WrapI64], c);
                c.push(Get(2));
                return Ok(vec![ValType::I64]);
            }
            Self::Read(range) => return read(class, range, bytes, l, c),
            Self::Write(range) => {
                let tmp = if range { 4 } else { 2 };
                field(class, cipher, 0, c);
                if range {
                    c.extend([Get(1), Get(2), Get(3)]);
                } else {
                    c.extend([
                        Get(1),
                        W::ArrayNewFixed {
                            array_type_index: bytes,
                            array_size: 1,
                        },
                        I(0),
                        I(1),
                    ]);
                }
                c.extend([Call(virtual_call(CIPHER, "update", UPDATE, l)?), Set(tmp)]);
                drain(class, tmp, bytes, l, c)?;
                return Ok(vec![PAYLOAD]);
            }
            Self::Flush => {
                field(class, SOURCE, 0, c);
                c.push(Call(virtual_call(
                    Builtin::OutputStream,
                    "flush",
                    "()V",
                    l,
                )?));
            }
            Self::Close => {
                let closed = if input { CLOSED } else { OUTPUT_CLOSED };
                field(class, closed, 0, c);
                c.extend([W::If(E), W::Return, W::End]);
                set_field(class, closed, [I(1)], c);
                if input {
                    field(class, SOURCE, 0, c);
                    c.push(Call(virtual_call(Builtin::InputStream, "close", "()V", l)?));
                    field(class, DONE, 0, c);
                    c.extend([W::I32Eqz, W::If(E)]);
                    finish(class, cipher, 1, 2, true, l, c)?;
                    c.push(W::End);
                    set_field(class, BUFFER, [W::RefNull(NULL_REF)], c);
                } else {
                    finish(class, cipher, 1, 2, true, l, c)?;
                    drain(class, 1, bytes, l, c)?;
                    c.push(W::Block(E));
                    exceptions::open_catch(c);
                    c.extend([
                        Get(0),
                        Call(virtual_call(Builtin::Crypto(owner), "flush", "()V", l)?),
                        W::Br(2),
                    ]);
                    exceptions::close_catch(c);
                    c.extend([
                        Tee(2),
                        W::RefTestNonNull(HeapType::Concrete(l.exception(Builtin::IOException))),
                        W::I32Eqz,
                        W::If(E),
                        Get(2),
                        W::Throw(exceptions::TAG),
                        W::End,
                        W::End,
                    ]);
                    field(class, SOURCE, 0, c);
                    c.push(Call(virtual_call(
                        Builtin::OutputStream,
                        "close",
                        "()V",
                        l,
                    )?));
                }
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        Ok(vec![])
    }
}

fn remaining(class: u32, c: &mut Code) {
    field(class, END, 0, c);
    field(class, POS, 0, c);
    c.push(W::I32Sub);
}
fn advance(class: u32, n: &[W<'static>], c: &mut Code) {
    c.extend([Get(0), cast(class)]);
    field(class, POS, 0, c);
    c.extend_from_slice(n);
    c.extend([
        W::I32Add,
        W::StructSet {
            struct_type_index: class,
            field_index: POS,
        },
    ]);
}

fn drain<R: Read + Seek>(
    class: u32,
    tmp: u32,
    bytes: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        Get(tmp),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        Get(tmp),
        cast(bytes),
        W::ArrayLen,
        W::If(E),
    ]);
    field(class, SOURCE, 0, c);
    c.extend([
        Get(tmp),
        I(0),
        Get(tmp),
        cast(bytes),
        W::ArrayLen,
        Call(virtual_call(Builtin::OutputStream, "write", WRITE, l)?),
        W::End,
        W::End,
    ]);
    Ok(())
}

// A read that consumes EOF reports invalid padding as an IOException. On
// early close JCE deliberately discards checked finalization failures.
fn finish<R: Read + Seek>(
    class: u32,
    cipher: u32,
    result: u32,
    error: u32,
    closing: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.push(W::Block(E));
    exceptions::open_catch(c);
    field(class, cipher, 0, c);
    c.extend([
        Call(virtual_call(CIPHER, "doFinal", "()[B", l)?),
        Set(result),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(Set(error));
    for (i, kind) in [BadPadding, IllegalBlockSize, ShortBuffer]
        .into_iter()
        .enumerate()
    {
        c.extend([
            Get(error),
            W::RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Crypto(kind)))),
        ]);
        if i != 0 {
            c.push(W::I32Or);
        }
    }
    c.extend([
        W::I32Eqz,
        W::If(E),
        Get(error),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    if !closing {
        let text = virtual_call(Builtin::Throwable, "toString", STRING, l)?;
        c.extend([Get(error), Call(text), Set(result)]);
        c.extend(exceptions::new_throwable(
            l.exception(Builtin::IOException),
            Get(error),
            Get(result),
            true,
        ));
        c.push(W::Throw(exceptions::TAG));
    }
    c.push(W::End);
    Ok(())
}

fn read<R: Read + Seek>(
    class: u32,
    range: bool,
    bytes: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let count = if range { 4 } else { 1 };
    let result = count + 1;
    let error = count + 2;
    c.extend([W::Block(E), W::Loop(E)]);
    remaining(class, c);
    c.push(W::BrIf(1));
    field(class, DONE, 0, c);
    c.extend([W::If(E), I(-1), W::Return, W::End]);
    field(class, SOURCE, 0, c);
    field(class, INPUT, 0, c);
    c.extend([
        Call(virtual_call(Builtin::InputStream, "read", "([B)I", l)?),
        Tee(count),
        I(-1),
        W::I32Eq,
        W::If(E),
    ]);
    set_field(class, DONE, [I(1)], c);
    finish(class, INPUT_CIPHER, result, error, false, l, c)?;
    c.push(W::Else);
    field(class, INPUT_CIPHER, 0, c);
    field(class, INPUT, 0, c);
    c.extend([
        I(0),
        Get(count),
        Call(virtual_call(CIPHER, "update", UPDATE, l)?),
        Set(result),
        W::End,
        Get(result),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    set_field(class, BUFFER, [Get(result)], c);
    set_field(class, POS, [I(0)], c);
    set_field(class, END, [Get(result), cast(bytes), W::ArrayLen], c);
    c.extend([W::Br(0), W::End, W::End]);
    if range {
        c.extend([Get(3), I(0), W::I32LeS, W::If(E), I(0), W::Return, W::End]);
        remaining(class, c);
        c.extend([
            Tee(count),
            Get(3),
            W::I32GtS,
            W::If(E),
            Get(3),
            Set(count),
            W::End,
            Get(1),
            W::RefIsNull,
            W::I32Eqz,
            W::If(E),
        ]);
        field(class, BUFFER, 0, c);
        field(class, POS, 0, c);
        c.extend([
            Get(1),
            Get(2),
            Get(count),
            Call(static_call(
                class,
                Builtin::System,
                "arraycopy",
                "(Ljava/lang/Object;ILjava/lang/Object;II)V",
                l,
            )?),
            W::End,
        ]);
        advance(class, &[Get(count)], c);
        c.push(Get(count));
    } else {
        field(class, BUFFER, 0, c);
        c.push(cast(bytes));
        field(class, POS, 0, c);
        c.extend([W::ArrayGetU(bytes), Set(count)]);
        advance(class, &[I(1)], c);
        c.push(Get(count));
    }
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}
