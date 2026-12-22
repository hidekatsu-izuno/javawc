//! Custom JCE SPI base classes (CipherSpi, MacSpi) and SPI delegation for Mac
//! and SecretKeyFactory.
use super::*;
use crate::wasm::bytecode::crypto::{self, Op as CryptoOp};
use crate::wasm::bytecode::nio::{self, Layout};

const NULL: W<'static> = RefNull(HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::None,
});
const MAC_SPI: Builtin = Builtin::Crypto(MacSpi);
const CIPHER_SPI: Builtin = Builtin::Crypto(CipherSpi);
const SKF_SPI: Builtin = Builtin::Crypto(SecretKeyFactorySpi);
const BUFFER: Builtin = Builtin::Nio(nio::Class::ByteBuffer);
const SECURITY: Builtin = Builtin::SecurityDomain(Security::Security);
const SERVICE: Builtin = Builtin::SecurityDomain(Security::ProviderService);

// Mac struct slots (slots 0..=3 match crypto.rs):
// 0: EXTERN (native handle), 1: PAYLOAD (algorithm), 2: I32 (native length),
// 3: I32 (initialized), 4: PAYLOAD (provider), 5: PAYLOAD (MacSpi),
// 6: PAYLOAD (cloned native key bytes), 7: I32 (native dirty).
pub(in crate::wasm::bytecode::crypto) const MAC_PROVIDER: u32 = 4;
pub(in crate::wasm::bytecode::crypto) const MAC_SPI_SLOT: u32 = 5;
pub(in crate::wasm::bytecode::crypto) const MAC_KEY_BYTES: u32 = 6;
pub(in crate::wasm::bytecode::crypto) const MAC_DIRTY: u32 = 7;
const MAC_PENDING: u32 = 8;

// SecretKeyFactory struct slots (slots 0..=1 match key_specs.rs):
// 0: PAYLOAD (algorithm), 1: I32 (native kind), 2: PAYLOAD (provider), 3: PAYLOAD (SecretKeyFactorySpi).
const SKF_PROVIDER: u32 = 2;
const SKF_SPI_SLOT: u32 = 3;

#[derive(Clone, Copy)]
pub(in super::super) enum SpiOp {
    InitEmpty,
    Abstract,
    Unsupported,
    CipherBuffer(bool),
    MacBuffer,
    MacSpiClone,
    MacConstruct,
    MacOpen(u8),
    MacClone,
    SkfConstruct,
    SkfOpen(u8),
    ProviderOf(Class),
}

impl SpiOp {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CipherSpi | MacSpi, "<init>", "()V") => Self::InitEmpty,
        (CipherSpi, "engineSetMode", "(Ljava/lang/String;)V") => Self::Abstract,
        (CipherSpi, "engineSetPadding", "(Ljava/lang/String;)V") => Self::Abstract,
        (CipherSpi, "engineGetBlockSize", "()I") => Self::Abstract,
        (CipherSpi, "engineGetOutputSize", "(I)I") => Self::Abstract,
        (CipherSpi, "engineGetIV", "()[B") => Self::Abstract,
        (CipherSpi, "engineGetParameters", "()Ljava/security/AlgorithmParameters;") => Self::Abstract,
        (CipherSpi, "engineInit", "(ILjava/security/Key;Ljava/security/SecureRandom;)V"
            | "(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/SecureRandom;)V"
            | "(ILjava/security/Key;Ljava/security/AlgorithmParameters;Ljava/security/SecureRandom;)V") => Self::Abstract,
        (CipherSpi, "engineUpdate", "([BII)[B" | "([BII[BI)I") => Self::Abstract,
        (CipherSpi, "engineUpdate", "(Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;)I") => Self::CipherBuffer(false),
        (CipherSpi, "engineDoFinal", "([BII)[B" | "([BII[BI)I") => Self::Abstract,
        (CipherSpi, "engineDoFinal", "(Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;)I") => Self::CipherBuffer(true),
        (CipherSpi, "engineWrap", "(Ljava/security/Key;)[B") => Self::Unsupported,
        (CipherSpi, "engineUnwrap", "([BLjava/lang/String;I)Ljava/security/Key;") => Self::Unsupported,
        (CipherSpi, "engineGetKeySize", "(Ljava/security/Key;)I") => Self::Unsupported,
        (CipherSpi, "engineUpdateAAD", "([BII)V" | "(Ljava/nio/ByteBuffer;)V") => Self::Unsupported,
        (MacSpi, "engineGetMacLength", "()I") => Self::Abstract,
        (MacSpi, "engineInit", "(Ljava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;)V") => Self::Abstract,
        (MacSpi, "engineUpdate", "(B)V" | "([BII)V") => Self::Abstract,
        (MacSpi, "engineUpdate", "(Ljava/nio/ByteBuffer;)V") => Self::MacBuffer,
        (MacSpi, "engineDoFinal", "()[B") => Self::Abstract,
        (MacSpi, "engineReset", "()V") => Self::Abstract,
        (MacSpi, "clone", "()Ljava/lang/Object;") => Self::MacSpiClone,
        (Mac, "<init>", "(Ljavax/crypto/MacSpi;Ljava/security/Provider;Ljava/lang/String;)V") => Self::MacConstruct,
        (Mac, "getInstance", "(Ljava/lang/String;)Ljavax/crypto/Mac;") => Self::MacOpen(0),
        (Mac, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/Mac;") => Self::MacOpen(1),
        (Mac, "getInstance", "(Ljava/lang/String;Ljava/security/Provider;)Ljavax/crypto/Mac;") => Self::MacOpen(2),
        (Mac, "clone", "()Ljava/lang/Object;") => Self::MacClone,
        (SecretKeyFactory, "<init>", "(Ljavax/crypto/SecretKeyFactorySpi;Ljava/security/Provider;Ljava/lang/String;)V") => Self::SkfConstruct,
        (SecretKeyFactory, "getInstance", "(Ljava/lang/String;)Ljavax/crypto/SecretKeyFactory;") => Self::SkfOpen(0),
        (SecretKeyFactory, "getInstance", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/SecretKeyFactory;") => Self::SkfOpen(1),
        (SecretKeyFactory, "getInstance", "(Ljava/lang/String;Ljava/security/Provider;)Ljavax/crypto/SecretKeyFactory;") => Self::SkfOpen(2),
        (Cipher | Mac | SecretKeyFactory, "getProvider", "()Ljava/security/Provider;") => Self::ProviderOf(class),
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::InitEmpty | Self::MacSpiClone => PUBLIC,
            Self::Abstract => PROTECTED | ABSTRACT,
            Self::Unsupported | Self::CipherBuffer(_) | Self::MacBuffer
            | Self::MacConstruct | Self::SkfConstruct => PROTECTED,
            Self::MacOpen(_) | Self::SkfOpen(_) => PUBLIC | STATIC | FINAL,
            Self::MacClone | Self::ProviderOf(_) => PUBLIC | FINAL,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::InitEmpty => {}
            Self::Abstract => c.push(Unreachable),
            Self::Unsupported => throw(Builtin::UnsupportedOperationException, l, c),
            Self::CipherBuffer(is_final) => return cipher_spi_buffer(is_final, id, l, c),
            Self::MacBuffer => return mac_spi_buffer(id, l, c),
            Self::MacSpiClone => c.extend([LocalGet(0), Call(l.object_clone())]),
            Self::MacConstruct => {
                set_field(id, MAC_SPI_SLOT, [LocalGet(1)], c);
                set_field(id, MAC_PROVIDER, [LocalGet(2)], c);
                set_field(id, 1, [LocalGet(3)], c);
            }
            Self::SkfConstruct => {
                set_field(id, SKF_SPI_SLOT, [LocalGet(1)], c);
                set_field(id, SKF_PROVIDER, [LocalGet(2)], c);
                set_field(id, 0, [LocalGet(3)], c);
            }
            Self::MacOpen(mode) => return open_mac(mode, id, l, c),
            Self::MacClone => return clone_mac(id, l, c),
            Self::SkfOpen(mode) => return open_skf(mode, id, l, c),
            Self::ProviderOf(owner) => provider_of(owner, id, l, c)?,
        }
        Ok(vec![])
    }
}

fn provider_of<R: Read + Seek>(owner: Class, id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let (prov_slot, spi_slot) = match owner {
        Cipher => (2, 3),
        Mac => (MAC_PROVIDER, MAC_SPI_SLOT),
        SecretKeyFactory => (SKF_PROVIDER, SKF_SPI_SLOT),
        _ => unreachable!(),
    };
    if owner == Mac {
        select_mac(id, ProviderException, l, c)?;
    }
    if owner == Cipher {
        set_field(id, crate::wasm::bytecode::crypto::cipher::PROVIDER_PENDING, [I32Const(0)], c);
        c.extend([
            LocalGet(0),
            RefTestNonNull(HeapType::Concrete(
                l.classes.load_builtin(Builtin::Crypto(NullCipher)),
            )),
            If(E),
            NULL,
            Return,
            End,
        ]);
    }
    field(id, prov_slot, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    field(id, prov_slot, 0, c);
    c.extend([Return, End]);
    field(id, spi_slot, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E), NULL, Return, End]);
    sun_provider(id, l, c)?;
    Ok(())
}

fn cipher_spi_buffer<R: Read + Seek>(
    is_final: bool,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let layout = Layout::load(l)?;
    let bytes = l.classes.load("[B")?;
    let engine = virtual_call_from(
        id,
        CIPHER_SPI,
        if is_final { "engineDoFinal" } else { "engineUpdate" },
        "([BII[BI)I",
        l,
    )?;
    let (in_len, out_space, written, in_arr, out_arr) = (3, 4, 5, 6, 7);
    nonnull(1, l, c);
    nonnull(2, l, c);
    layout.require_writable(2, l, c);
    layout.remaining(1, c);
    c.push(LocalSet(in_len));
    if !is_final {
        c.extend([LocalGet(in_len), I32Eqz, If(E), I32Const(0), Return, End]);
    }
    layout.remaining(2, c);
    c.push(LocalSet(out_space));
    c.extend([
        LocalGet(in_len),
        ArrayNewDefault(bytes),
        LocalSet(in_arr),
        LocalGet(in_len),
        If(E),
        LocalGet(in_arr),
        cast(bytes),
        I32Const(0),
    ]);
    layout.positioned_contents(1, c);
    c.extend([
        LocalGet(in_len),
        copy(bytes),
        End,
        LocalGet(out_space),
        ArrayNewDefault(bytes),
        LocalSet(out_arr),
        LocalGet(0),
        LocalGet(in_arr),
        I32Const(0),
        LocalGet(in_len),
        LocalGet(out_arr),
        I32Const(0),
        Call(engine),
        LocalTee(written),
        LocalGet(out_space),
        I32GtU,
    ]);
    fail_if(Builtin::Crypto(ShortBuffer), l, c);
    c.extend([LocalGet(written), I32Const(0), I32GtS, If(E)]);
    layout.positioned_contents(2, c);
    c.extend([
        LocalGet(out_arr),
        cast(bytes),
        I32Const(0),
        LocalGet(written),
        copy(bytes),
    ]);
    layout.set(2, nio::POSITION, c, |c| {
        layout.get(2, nio::POSITION, c);
        c.extend([LocalGet(written), I32Add]);
    });
    c.push(End);
    layout.set(1, nio::POSITION, c, |c| layout.get(1, nio::LIMIT, c));
    c.push(LocalGet(written));
    Ok(vec![ValType::I32, ValType::I32, ValType::I32, PAYLOAD, PAYLOAD])
}

fn mac_spi_buffer<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let layout = Layout::load(l)?;
    let bytes = l.classes.load("[B")?;
    let update = virtual_call_from(id, MAC_SPI, "engineUpdate", "([BII)V", l)?;
    let has_array = virtual_call(BUFFER, "hasArray", "()Z", l)?;
    let (rem, buf) = (2, 3);
    nonnull(1, l, c);
    layout.remaining(1, c);
    c.extend([LocalTee(rem), I32Eqz, If(E), Return, End]);
    c.extend([LocalGet(1), Call(has_array), If(E), LocalGet(0)]);
    layout.positioned_contents(1, c);
    c.extend([LocalGet(rem), Call(update)]);
    layout.set(1, nio::POSITION, c, |c| layout.get(1, nio::LIMIT, c));
    c.extend([Return, End]);
    c.extend([
        LocalGet(rem),
        ArrayNewDefault(bytes),
        LocalTee(buf),
        cast(bytes),
        I32Const(0),
    ]);
    layout.positioned_contents(1, c);
    c.extend([LocalGet(rem), copy(bytes)]);
    layout.set(1, nio::POSITION, c, |c| layout.get(1, nio::LIMIT, c));
    c.extend([LocalGet(0), LocalGet(buf), I32Const(0), LocalGet(rem), Call(update)]);
    Ok(vec![ValType::I32, PAYLOAD])
}

// SunJCE HmacCore needs a MessageDigest when the implementation is
// selected. Explicit providers select immediately, implicit ones on use.
fn require_mac_digest<R: Read + Seek>(
    id: u32,
    error: Class,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        literal("SUN", l),
        Call(static_call(id, SECURITY, "getProvider", "(Ljava/lang/String;)Ljava/security/Provider;", l)?),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(Builtin::SecurityDomain(Security::SunProvider)))),
        I32Eqz,
    ]);
    fail_if(Builtin::Crypto(error), l, c);
    Ok(())
}

fn select_mac<R: Read + Seek>(
    id: u32,
    error: Class,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    field(id, MAC_PENDING, 0, c);
    c.push(If(E));
    require_mac_digest(id, error, l, c)?;
    set_field(id, MAC_PENDING, [I32Const(0)], c);
    c.push(End);
    Ok(())
}

fn open_mac<R: Read + Seek>(
    mode: u8,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let provider = if mode == 0 { 1 } else { 2 };
    let service = provider + 1;
    let providers = service + 1;
    let index = providers + 1;
    let length = index + 1;
    let handle = length + 1;
    let mac_ty = instance(Mac, l);
    let missing = Builtin::Crypto(NoAlgorithm);
    let get_service = virtual_call(
        PROVIDER,
        "getService",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
        l,
    )?;
    let create = virtual_call(SERVICE, "newInstance", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    if mode != 0 {
        let concat = virtual_call(
            Builtin::String,
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?;
        factory::resolve_provider(id, mode, [1, provider, service], concat, l, c)?;
    }
    nonnull(0, l, c);
    if mode == 0 {
        let storage = l.classes.load("[Ljava/security/Provider;")?;
        c.extend([
            Call(static_call(id, SECURITY, "getProviders", "()[Ljava/security/Provider;", l)?),
            LocalSet(providers),
            Block(E),
            Loop(E),
            LocalGet(index),
            LocalGet(providers),
            cast(storage),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(providers),
            cast(storage),
            LocalGet(index),
            ArrayGet(storage),
            LocalSet(provider),
            LocalGet(index),
            I32Const(1),
            I32Add,
            LocalSet(index),
        ]);
    }
    // Check SunJCE native HMAC first if this provider is SunJCE.
    c.push(LocalGet(provider));
    let native = l.classes.load_builtin(Builtin::SecurityDomain(Security::SunJce));
    c.extend([RefTestNonNull(HeapType::Concrete(native)), If(E)]);
    c.push(I32Const(jca::HMAC));
    text(0, l, c)?;
    c.extend([
        Call(l.import(Import::DigestOpen)),
        LocalSet(handle),
        LocalSet(length),
        LocalGet(handle),
        RefIsNull,
        I32Eqz,
        If(E),
    ]);
    if mode != 0 {
        require_mac_digest(id, NoAlgorithm, l, c)?;
    }
    c.extend([
        LocalGet(handle),
        LocalGet(0),
        LocalGet(length),
        I32Const(0),
        LocalGet(provider),
        NULL,
        NULL,
        I32Const(0),
        I32Const(i32::from(mode == 0)),
        StructNew(mac_ty),
        Return,
        End,
        Else,
        LocalGet(provider),
        literal("Mac", l),
        LocalGet(0),
        Call(get_service),
        LocalTee(service),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(service),
        NULL,
        Call(create),
        LocalTee(service),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(MAC_SPI))),
        If(E),
        RefNull(HeapType::EXTERN),
        LocalGet(0),
        I32Const(0),
        I32Const(0),
        LocalGet(provider),
        LocalGet(service),
        NULL,
        I32Const(0),
        I32Const(0),
        StructNew(mac_ty),
        Return,
        End,
        End,
        End,
    ]);
    if mode == 0 {
        c.extend([Br(0), End, End]);
    }
    throw(missing, l, c);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        EXTERN,
    ])
}

fn clone_mac<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let bytes = l.classes.load("[B")?;
    select_mac(id, ProviderException, l, c)?;
    let (cloned, extra, length, handle) = (1, 2, 3, 4);
    field(id, MAC_SPI_SLOT, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    c.extend([
        LocalGet(0),
        Call(l.object_clone()),
        LocalSet(cloned),
    ]);
    field(id, MAC_SPI_SLOT, 0, c);
    c.extend([
        Call(virtual_call_from(id, MAC_SPI, "clone", "()Ljava/lang/Object;", l)?),
        LocalSet(extra),
        LocalGet(cloned),
        cast(id),
        LocalGet(extra),
        StructSet {
            struct_type_index: id,
            field_index: MAC_SPI_SLOT,
        },
        LocalGet(cloned),
        Return,
        End,
    ]);
    // Native SunJCE Mac: mid-stream state cannot be duplicated without a native ctx dup.
    field(id, MAC_DIRTY, 0, c);
    fail_if(Builtin::CloneNotSupportedException, l, c);
    field(id, 1, 0, c);
    c.push(LocalSet(cloned));
    open_digest(cloned, length, handle, jca::HMAC, l, c)?;
    field(id, 3, 0, c);
    c.extend([If(E)]);
    field(id, MAC_KEY_BYTES, 0, c);
    c.extend([
        LocalSet(extra),
        LocalGet(handle),
        RefAsNonNull,
        LocalGet(extra),
        cast(bytes),
        Call(l.import(Import::DigestInit)),
    ]);
    fail_if(Builtin::Crypto(ProviderException), l, c);
    c.extend([End, LocalGet(handle)]);
    field(id, 1, 0, c);
    c.push(LocalGet(length));
    field(id, 3, 0, c);
    field(id, MAC_PROVIDER, 0, c);
    c.push(NULL);
    field(id, MAC_KEY_BYTES, 0, c);
    c.extend([I32Const(0), I32Const(0), StructNew(instance(Mac, l))]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, EXTERN])
}

pub(in crate::wasm::bytecode::crypto) fn dispatch_mac<R: Read + Seek>(
    op: CryptoOp,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    match op {
        CryptoOp::Length
        | CryptoOp::InitMac(_)
        | CryptoOp::UpdateByte
        | CryptoOp::UpdateArray(_)
        | CryptoOp::UpdateBuffer
        | CryptoOp::Finish(_)
        | CryptoOp::FinishInto
        | CryptoOp::Reset => {}
        _ => return Ok(()),
    }
    let error = if matches!(op, CryptoOp::InitMac(_)) { InvalidKey } else { ProviderException };
    select_mac(class, error, l, c)?;
    let bytes = l.classes.load("[B")?;
    field(class, MAC_SPI_SLOT, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    match op {
        CryptoOp::Length => {
            field(class, MAC_SPI_SLOT, 0, c);
            c.extend([
                Call(virtual_call_from(class, MAC_SPI, "engineGetMacLength", "()I", l)?),
                Return,
            ]);
        }
        CryptoOp::InitMac(with_params) => {
            set_field(class, 3, [I32Const(0)], c);
            field(class, MAC_SPI_SLOT, 0, c);
            c.push(LocalGet(1));
            c.push(if with_params { LocalGet(2) } else { NULL });
            c.push(Call(virtual_call_from(
                class,
                MAC_SPI,
                "engineInit",
                "(Ljava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;)V",
                l,
            )?));
            set_field(class, 3, [I32Const(1)], c);
            c.push(Return);
        }
        CryptoOp::UpdateByte => {
            require_mac(true, class, l, c);
            field(class, MAC_SPI_SLOT, 0, c);
            c.extend([
                LocalGet(1),
                Call(virtual_call_from(class, MAC_SPI, "engineUpdate", "(B)V", l)?),
                Return,
            ]);
        }
        CryptoOp::UpdateArray(range) => {
            require_mac(true, class, l, c);
            c.extend([LocalGet(1), RefIsNull, If(E), Return, End]);
            if range {
                verify_range(bytes, 2, 3, Builtin::IllegalArgumentException, l, c);
            }
            field(class, MAC_SPI_SLOT, 0, c);
            c.push(LocalGet(1));
            if range {
                c.extend([LocalGet(2), LocalGet(3)]);
            } else {
                c.push(I32Const(0));
                array_length(1, bytes, c);
            }
            c.extend([
                Call(virtual_call_from(class, MAC_SPI, "engineUpdate", "([BII)V", l)?),
                Return,
            ]);
        }
        CryptoOp::UpdateBuffer => {
            require_mac(true, class, l, c);
            nonnull_with(1, Builtin::IllegalArgumentException, l, c);
            field(class, MAC_SPI_SLOT, 0, c);
            c.extend([
                LocalGet(1),
                Call(virtual_call_from(
                    class,
                    MAC_SPI,
                    "engineUpdate",
                    "(Ljava/nio/ByteBuffer;)V",
                    l,
                )?),
                Return,
            ]);
        }
        CryptoOp::Finish(with_input) => {
            require_mac(true, class, l, c);
            if with_input {
                c.extend([LocalGet(1), RefIsNull, I32Eqz, If(E)]);
                field(class, MAC_SPI_SLOT, 0, c);
                c.extend([LocalGet(1), I32Const(0)]);
                array_length(1, bytes, c);
                c.extend([
                    Call(virtual_call_from(class, MAC_SPI, "engineUpdate", "([BII)V", l)?),
                    End,
                ]);
            }
            field(class, MAC_SPI_SLOT, 0, c);
            c.extend([
                Call(virtual_call_from(class, MAC_SPI, "engineDoFinal", "()[B", l)?),
                Return,
            ]);
        }
        CryptoOp::FinishInto => {
            // Op::FinishInto in crypto.rs allocates local 3 (PAYLOAD) and local 4 (I32) for Mac.
            require_mac(true, class, l, c);
            nonnull_with(1, Builtin::Crypto(ShortBuffer), l, c);
            field(class, MAC_SPI_SLOT, 0, c);
            c.extend([
                Call(virtual_call_from(class, MAC_SPI, "engineGetMacLength", "()I", l)?),
                LocalSet(4),
            ]);
            verify_range(bytes, 2, 4, Builtin::Crypto(ShortBuffer), l, c);
            field(class, MAC_SPI_SLOT, 0, c);
            c.extend([
                Call(virtual_call_from(class, MAC_SPI, "engineDoFinal", "()[B", l)?),
                LocalSet(3),
            ]);
            array_length(3, bytes, c);
            c.push(LocalSet(4));
            verify_range(bytes, 2, 4, Builtin::Crypto(ShortBuffer), l, c);
            c.extend([
                LocalGet(1),
                cast(bytes),
                LocalGet(2),
                LocalGet(3),
                cast(bytes),
                I32Const(0),
                LocalGet(4),
                copy(bytes),
                Return,
            ]);
        }
        CryptoOp::Reset => {
            field(class, MAC_SPI_SLOT, 0, c);
            c.extend([
                Call(virtual_call_from(class, MAC_SPI, "engineReset", "()V", l)?),
                Return,
            ]);
        }
        _ => {}
    }
    c.push(End);
    Ok(())
}

fn open_skf<R: Read + Seek>(
    mode: u8,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let provider = if mode == 0 { 1 } else { 2 };
    let service = provider + 1;
    let providers = service + 1;
    let index = providers + 1;
    let kind = index + 1;
    let skf_ty = instance(SecretKeyFactory, l);
    let missing = Builtin::Crypto(NoAlgorithm);
    let get_service = virtual_call(
        PROVIDER,
        "getService",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
        l,
    )?;
    let create = virtual_call(SERVICE, "newInstance", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?;
    if mode != 0 {
        let concat = virtual_call(
            Builtin::String,
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?;
        factory::resolve_provider(id, mode, [1, provider, service], concat, l, c)?;
    }
    nonnull(0, l, c);
    if mode == 0 {
        let storage = l.classes.load("[Ljava/security/Provider;")?;
        c.extend([
            Call(static_call(id, SECURITY, "getProviders", "()[Ljava/security/Provider;", l)?),
            LocalSet(providers),
            Block(E),
            Loop(E),
            LocalGet(index),
            LocalGet(providers),
            cast(storage),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(providers),
            cast(storage),
            LocalGet(index),
            ArrayGet(storage),
            LocalSet(provider),
            LocalGet(index),
            I32Const(1),
            I32Add,
            LocalSet(index),
        ]);
    }
    c.push(LocalGet(provider));
    let native = l.classes.load_builtin(Builtin::SecurityDomain(Security::SunJce));
    c.extend([RefTestNonNull(HeapType::Concrete(native)), If(E)]);
    text(0, l, c)?;
    c.extend([
        NULL,
        I32Const(i32::from(l.classes.target_release())),
        Call(l.import(Import::PbkdfOpen)),
        LocalSet(kind),
        I32Eqz,
        If(E),
        LocalGet(0),
        LocalGet(kind),
        LocalGet(provider),
        NULL,
        StructNew(skf_ty),
        Return,
        End,
        Else,
        LocalGet(provider),
        literal("SecretKeyFactory", l),
        LocalGet(0),
        Call(get_service),
        LocalTee(service),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(service),
        NULL,
        Call(create),
        LocalTee(service),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(SKF_SPI))),
        If(E),
        LocalGet(0),
        I32Const(0),
        LocalGet(provider),
        LocalGet(service),
        StructNew(skf_ty),
        Return,
        End,
        End,
        End,
    ]);
    if mode == 0 {
        c.extend([Br(0), End, End]);
    }
    throw(missing, l, c);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

pub(in crate::wasm::bytecode::crypto) fn dispatch_secret_key_factory<R: Read + Seek>(
    op: CryptoOp,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let (name, desc, argc) = match op {
        CryptoOp::KeySpecs(crypto::key_specs::Op::Generate) => (
            "engineGenerateSecret",
            "(Ljava/security/spec/KeySpec;)Ljavax/crypto/SecretKey;",
            1,
        ),
        CryptoOp::KeySpecs(crypto::key_specs::Op::Spec) => (
            "engineGetKeySpec",
            "(Ljavax/crypto/SecretKey;Ljava/lang/Class;)Ljava/security/spec/KeySpec;",
            2,
        ),
        CryptoOp::KeySpecs(crypto::key_specs::Op::Translate) => (
            "engineTranslateKey",
            "(Ljavax/crypto/SecretKey;)Ljavax/crypto/SecretKey;",
            1,
        ),
        _ => return Ok(()),
    };
    field(class, SKF_SPI_SLOT, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    field(class, SKF_SPI_SLOT, 0, c);
    c.extend((1..=argc).map(LocalGet));
    c.extend([
        Call(virtual_call_from(class, SKF_SPI, name, desc, l)?),
        Return,
        End,
    ]);
    Ok(())
}
