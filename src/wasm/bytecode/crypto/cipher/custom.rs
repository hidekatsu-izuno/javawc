//! Custom CipherSpi delegation, Cipher.init(Certificate), Cipher.toString(),
//! and provider-aware Cipher.getInstance lookup.
use super::*;
use crate::wasm::bytecode::{
    collections::constructor,
    crypto::{factory, literal},
    documents::virtual_call_from,
    instant::static_call,
    security_domain::Class as Security,
};
use W::*;

const E: BlockType = BlockType::Empty;
const PROVIDER: Builtin = Builtin::SecurityDomain(Security::Provider);
const SECURITY: Builtin = Builtin::SecurityDomain(Security::Security);
const SERVICE: Builtin = Builtin::SecurityDomain(Security::ProviderService);
const SPI: Builtin = Builtin::Crypto(CipherSpi);
const RANDOM: Builtin = Builtin::Crypto(SecureRandom);

// Cipher struct slots:
// 0: EXTERN (native handle), 1: PAYLOAD (transformation),
// 2: PAYLOAD (provider), 3: PAYLOAD (CipherSpi), 4: I32 (opmode)
pub(super) const PROVIDER_SLOT: u32 = 2;
pub(super) const SPI_SLOT: u32 = 3;
pub(super) const OPMODE_SLOT: u32 = 4;

pub(super) fn construct(class: u32, code: &mut Vec<W<'static>>) {
    set_field(class, SPI_SLOT, [LocalGet(1)], code);
    set_field(class, PROVIDER_SLOT, [LocalGet(2)], code);
    set_field(class, 1, [LocalGet(3)], code);
}

pub(super) fn is_custom(class: u32, code: &mut Vec<W<'static>>) {
    field(class, SPI_SLOT, 0, code);
    code.extend([RefIsNull, I32Eqz]);
}

pub(super) fn require_custom_mode<R: Read + Seek>(
    class: u32,
    action: Option<i32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, OPMODE_SLOT, 0, code);
    match action {
        None => code.push(I32Eqz),
        Some(jce::WRAP) => code.extend([I32Const(3), I32Ne]),
        Some(jce::UNWRAP) => code.extend([I32Const(4), I32Ne]),
        Some(_) => code.extend([I32Const(1), I32Sub, I32Const(1), I32GtU]),
    }
    fail_if(STATE, linker, code);
}

pub(super) fn init_certificate<R: Read + Seek>(
    class: u32,
    with_random: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // params: 0=this, 1=opmode, 2=certificate, [3=random]
    if !with_random {
        let (rng_ty, rng_init) = constructor(class, RANDOM, "()V", linker)?;
        code.extend([
            StructNewDefault(rng_ty),
            LocalTee(3),
            Call(rng_init),
            LocalGet(0),
            LocalGet(1),
            LocalGet(2),
            LocalGet(3),
            Call(virtual_call(
                Builtin::Crypto(Cipher),
                "init",
                "(ILjava/security/cert/Certificate;Ljava/security/SecureRandom;)V",
                linker,
            )?),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    // Check X509Certificate key usage (index 3 = dataEncipherment for ENCRYPT_MODE,
    // index 2 = keyEncipherment for WRAP_MODE) when getKeyUsage() is non-null.
    let x509 = linker.classes.load_builtin(Builtin::Crypto(X509Certificate));
    let bools = linker.classes.load("[Z")?;
    let key = 4;
    let usage = 5;
    code.push(LocalGet(2));
    linker.type_test(x509, code);
    code.extend([
        If(E),
        LocalGet(2),
        Call(virtual_call(
            Builtin::Crypto(X509Certificate),
            "getKeyUsage",
            "()[Z",
            linker,
        )?),
        LocalTee(usage),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(1),
        I32Const(1),
        I32Eq,
        If(E),
        LocalGet(usage),
        cast(bools),
        ArrayLen,
        I32Const(3),
        I32GtS,
        If(E),
        LocalGet(usage),
        cast(bools),
        I32Const(3),
        ArrayGetU(bools),
        I32Eqz,
    ]);
    fail_if(Builtin::Crypto(InvalidKey), linker, code);
    code.extend([
        End,
        End,
        LocalGet(1),
        I32Const(3),
        I32Eq,
        If(E),
        LocalGet(usage),
        cast(bools),
        ArrayLen,
        I32Const(2),
        I32GtS,
        If(E),
        LocalGet(usage),
        cast(bools),
        I32Const(2),
        ArrayGetU(bools),
        I32Eqz,
    ]);
    fail_if(Builtin::Crypto(InvalidKey), linker, code);
    code.extend([
        End,
        End,
        End,
        End,
    ]);
    // Extract publicKey (null if certificate == null) and delegate to init(opmode, Key, SecureRandom).
    code.extend([
        LocalGet(2),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        NULL,
        Else,
        LocalGet(2),
        Call(virtual_call(
            Builtin::Crypto(Certificate),
            "getPublicKey",
            "()Ljava/security/PublicKey;",
            linker,
        )?),
        End,
        LocalSet(key),
        LocalGet(0),
        LocalGet(1),
        LocalGet(key),
        LocalGet(3),
        Call(virtual_call(
            Builtin::Crypto(Cipher),
            "init",
            "(ILjava/security/Key;Ljava/security/SecureRandom;)V",
            linker,
        )?),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

pub(super) fn to_string<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // "Cipher." + transformation + ", mode: " + modeStr + ", algorithm from: " + providerName
    let int_str = static_call(
        class,
        Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let prov_name = virtual_call(PROVIDER, "getName", "()Ljava/lang/String;", linker)?;
    code.push(literal("Cipher.", linker));
    field(class, 1, 0, code);
    code.extend([
        LocalTee(1),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        literal("null", linker),
        Else,
        LocalGet(1),
        End,
        literal(", mode: ", linker),
    ]);
    field(class, OPMODE_SLOT, 0, code);
    code.extend([
        LocalTee(2),
        I32Eqz,
        If(BlockType::Result(PAYLOAD)),
        literal("not initialized", linker),
        Else,
        LocalGet(2),
        I32Const(1),
        I32Eq,
        If(BlockType::Result(PAYLOAD)),
        literal("encryption", linker),
        Else,
        LocalGet(2),
        I32Const(2),
        I32Eq,
        If(BlockType::Result(PAYLOAD)),
        literal("decryption", linker),
        Else,
        LocalGet(2),
        I32Const(3),
        I32Eq,
        If(BlockType::Result(PAYLOAD)),
        literal("key wrapping", linker),
        Else,
        LocalGet(2),
        I32Const(4),
        I32Eq,
        If(BlockType::Result(PAYLOAD)),
        literal("key unwrapping", linker),
        Else,
        literal("error:", linker),
        LocalGet(2),
        Call(int_str),
        Call(linker.concatenate_strings(2)),
        End,
        End,
        End,
        End,
        End,
        literal(", algorithm from: ", linker),
    ]);
    // toString must not trigger getProvider() and commit the pending choice.
    field(class, PROVIDER_PENDING, 0, code);
    field(class, PROVIDER_SLOT, 0, code);
    code.extend([
        LocalTee(1),
        RefIsNull,
        I32Or,
        If(BlockType::Result(PAYLOAD)),
        literal("(no provider)", linker),
        Else,
        LocalGet(1),
        Call(prov_name),
        End,
        Call(linker.concatenate_strings(6)),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(super) fn custom_init<R: Read + Seek>(
    class: u32,
    parameters: ParameterInput,
    random: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let random_local = if parameters == ParameterInput::None {
        3
    } else {
        4
    };
    let rng_slot = random_local;
    let desc = match parameters {
        ParameterInput::None => "(ILjava/security/Key;Ljava/security/SecureRandom;)V",
        ParameterInput::Spec => {
            "(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/SecureRandom;)V"
        }
        ParameterInput::Object => {
            "(ILjava/security/Key;Ljava/security/AlgorithmParameters;Ljava/security/SecureRandom;)V"
        }
    };
    is_custom(class, code);
    code.extend([
        If(E),
        LocalGet(1),
        I32Const(1),
        I32Sub,
        I32Const(3),
        I32GtU,
    ]);
    fail_if(Builtin::Crypto(InvalidParameter), linker, code);
    set_field(class, OPMODE_SLOT, [I32Const(0)], code);
    if !random {
        let (rng_ty, rng_init) = constructor(class, RANDOM, "()V", linker)?;
        code.extend([StructNewDefault(rng_ty), LocalTee(rng_slot), Call(rng_init)]);
    }
    field(class, SPI_SLOT, 0, code);
    code.extend([LocalGet(1), LocalGet(2)]);
    if parameters != ParameterInput::None {
        code.push(LocalGet(3));
    }
    code.push(LocalGet(rng_slot));
    code.push(Call(virtual_call_from(
        class,
        SPI,
        "engineInit",
        desc,
        linker,
    )?));
    set_field(class, OPMODE_SLOT, [LocalGet(1)], code);
    code.extend([Return, End]);
    Ok(())
}

pub(super) fn custom_arrays<R: Read + Seek>(
    class: u32,
    action: i32,
    shape: Arrays,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let len = shape.locals_start();
    let input = !matches!(shape, Arrays::OnlyOutput | Arrays::NoInput);
    let sliced = input && shape != Arrays::Whole;
    let output = shape.output();
    is_custom(class, code);
    code.push(If(E));
    field(class, SPI_SLOT, 0, code);
    if input {
        code.push(LocalGet(1));
    } else {
        code.push(NULL);
    }
    code.extend([
        if sliced { LocalGet(2) } else { I32Const(0) },
        if input { LocalGet(len) } else { I32Const(0) },
    ]);
    if action == jce::AAD {
        code.push(Call(virtual_call_from(
            class,
            SPI,
            "engineUpdateAAD",
            "([BII)V",
            linker,
        )?));
    } else if let Some((out, offset)) = output {
        code.push(LocalGet(out));
        code.push(offset.map_or(I32Const(0), LocalGet));
        let name = if action == jce::UPDATE {
            "engineUpdate"
        } else {
            "engineDoFinal"
        };
        code.push(Call(virtual_call_from(
            class,
            SPI,
            name,
            "([BII[BI)I",
            linker,
        )?));
    } else {
        let name = if action == jce::UPDATE {
            "engineUpdate"
        } else {
            "engineDoFinal"
        };
        code.push(Call(virtual_call_from(
            class,
            SPI,
            name,
            "([BII)[B",
            linker,
        )?));
    }
    code.extend([Return, End]);
    Ok(())
}

pub(super) fn custom_buffers<R: Read + Seek>(
    class: u32,
    action: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    is_custom(class, code);
    code.push(If(E));
    field(class, SPI_SLOT, 0, code);
    code.push(LocalGet(1));
    if action == jce::AAD {
        code.push(Call(virtual_call_from(
            class,
            SPI,
            "engineUpdateAAD",
            "(Ljava/nio/ByteBuffer;)V",
            linker,
        )?));
    } else {
        code.push(LocalGet(2));
        let name = if action == jce::UPDATE {
            "engineUpdate"
        } else {
            "engineDoFinal"
        };
        code.push(Call(virtual_call_from(
            class,
            SPI,
            name,
            "(Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;)I",
            linker,
        )?));
    }
    code.extend([Return, End]);
    Ok(())
}

pub(super) fn custom_key_transfer<R: Read + Seek>(
    class: u32,
    wrap: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    is_custom(class, code);
    code.push(If(E));
    require_custom_mode(class, Some(if wrap { jce::WRAP } else { jce::UNWRAP }), linker, code);
    if !wrap {
        code.extend([
            LocalGet(3),
            I32Const(1),
            I32Sub,
            I32Const(2),
            I32GtU,
        ]);
        fail_if(Builtin::Crypto(InvalidParameter), linker, code);
    }
    field(class, SPI_SLOT, 0, code);
    code.push(LocalGet(1));
    if wrap {
        code.push(Call(virtual_call_from(
            class,
            SPI,
            "engineWrap",
            "(Ljava/security/Key;)[B",
            linker,
        )?));
    } else {
        code.extend([LocalGet(2), LocalGet(3)]);
        code.push(Call(virtual_call_from(
            class,
            SPI,
            "engineUnwrap",
            "([BLjava/lang/String;I)Ljava/security/Key;",
            linker,
        )?));
    }
    code.extend([Return, End]);
    Ok(())
}

pub(super) fn open<R: Read + Seek>(
    mode: u8,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // mode 0: getInstance(String)
    // mode 1: getInstance(String, String)
    // mode 2: getInstance(String, Provider)
    let base = if mode == 0 { 1 } else { 2 };
    let (provider, service, providers, alg, mode_str, pad_str) =
        (base, base + 1, base + 2, base + 3, base + 4, base + 5);
    let (index, status, saw_padding, slash1, slash2) =
        (base + 6, base + 7, base + 8, base + 9, base + 10);
    let handle = base + 11;

    let cipher_ty = instance(Cipher, linker);
    let spi_ty = linker.classes.load_builtin(SPI);
    let get_prov = static_call(
        class,
        SECURITY,
        "getProvider",
        "(Ljava/lang/String;)Ljava/security/Provider;",
        linker,
    )?;
    let get_service = virtual_call(
        PROVIDER,
        "getService",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
        linker,
    )?;
    let create = virtual_call(
        SERVICE,
        "newInstance",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    let concat = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let index_of = virtual_call(Builtin::String, "indexOf", "(II)I", linker)?;
    let substr2 = virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", linker)?;
    let substr1 = virtual_call(Builtin::String, "substring", "(I)Ljava/lang/String;", linker)?;
    let str_len = virtual_call(Builtin::String, "length", "()I", linker)?;
    let set_mode = virtual_call_from(class, SPI, "engineSetMode", "(Ljava/lang/String;)V", linker)?;
    let set_pad =
        virtual_call_from(class, SPI, "engineSetPadding", "(Ljava/lang/String;)V", linker)?;

    if mode != 0 {
        factory::resolve_provider(class, mode, [1, provider, service], concat, linker, code)?;
    }
    nonnull_with(0, Builtin::Crypto(NoAlgorithm), linker, code);

    if mode == 0 {
        let storage = linker.classes.load("[Ljava/security/Provider;")?;
        code.extend([
            Call(static_call(
                class,
                SECURITY,
                "getProviders",
                "()[Ljava/security/Provider;",
                linker,
            )?),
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

    // Check SunJCE native cipher if provider == SunJCE.
    code.extend([
        LocalGet(provider),
        literal("SunJCE", linker),
        Call(get_prov),
        RefEq,
        If(E),
    ]);
    chars(0, linker, code)?;
    code.extend([
        NULL,
        Call(linker.import(Import::CipherOpen)),
        LocalSet(handle),
        LocalTee(status),
        I32Eqz,
        If(E),
        LocalGet(handle),
        LocalGet(0),
        LocalGet(provider),
        NULL,
        I32Const(0),
        I32Const(i32::from(mode == 0)),
        StructNew(cipher_ty),
        Return,
        End,
        LocalGet(status),
        I32Const(jce::PADDING),
        I32Eq,
        If(E),
        I32Const(1),
        LocalSet(saw_padding),
        End,
        Else,
    ]);

    // Custom provider lookup:
    // 1. Exact transformation match.
    code.extend([
        LocalGet(provider),
        literal("Cipher", linker),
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
        RefTestNonNull(HeapType::Concrete(spi_ty)),
        If(E),
        RefNull(HeapType::EXTERN),
        LocalGet(0),
        LocalGet(provider),
        LocalGet(service),
        I32Const(0),
        I32Const(i32::from(mode == 0)),
        StructNew(cipher_ty),
        Return,
        End,
        End,
    ]);

    // 2. If transformation is alg/mode/padding, try alg/mode, alg//padding, alg.
    code.extend([
        LocalGet(0),
        I32Const(b'/' as i32),
        I32Const(0),
        Call(index_of),
        LocalTee(slash1),
        I32Const(0),
        I32GtS,
        If(E),
        LocalGet(0),
        I32Const(b'/' as i32),
        LocalGet(slash1),
        I32Const(1),
        I32Add,
        Call(index_of),
        LocalTee(slash2),
        LocalGet(slash1),
        I32Const(1),
        I32Add,
        I32GtS,
        LocalGet(slash2),
        I32Const(1),
        I32Add,
        LocalGet(0),
        Call(str_len),
        I32LtS,
        I32And,
        LocalGet(0),
        I32Const(b'/' as i32),
        LocalGet(slash2),
        I32Const(1),
        I32Add,
        Call(index_of),
        I32Const(0),
        I32LtS,
        I32And,
        If(E),
        // Split alg, mode, padding.
        LocalGet(0),
        I32Const(0),
        LocalGet(slash1),
        Call(substr2),
        LocalSet(alg),
        LocalGet(0),
        LocalGet(slash1),
        I32Const(1),
        I32Add,
        LocalGet(slash2),
        Call(substr2),
        LocalSet(mode_str),
        LocalGet(0),
        LocalGet(slash2),
        I32Const(1),
        I32Add,
        Call(substr1),
        LocalSet(pad_str),
        // 2a: alg/mode -> engineSetPadding(padding)
        LocalGet(provider),
        literal("Cipher", linker),
        LocalGet(alg),
        literal("/", linker),
        LocalGet(mode_str),
        Call(linker.concatenate_strings(3)),
        Call(get_service),
        LocalTee(service),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(service),
        NULL,
        Call(create),
        LocalTee(service),
        RefTestNonNull(HeapType::Concrete(spi_ty)),
        If(E),
        LocalGet(service),
        LocalGet(pad_str),
        Call(set_pad),
        RefNull(HeapType::EXTERN),
        LocalGet(0),
        LocalGet(provider),
        LocalGet(service),
        I32Const(0),
        I32Const(i32::from(mode == 0)),
        StructNew(cipher_ty),
        Return,
        End,
        End,
        // 2b: alg//padding -> engineSetMode(mode)
        LocalGet(provider),
        literal("Cipher", linker),
        LocalGet(alg),
        literal("//", linker),
        LocalGet(pad_str),
        Call(linker.concatenate_strings(3)),
        Call(get_service),
        LocalTee(service),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(service),
        NULL,
        Call(create),
        LocalTee(service),
        RefTestNonNull(HeapType::Concrete(spi_ty)),
        If(E),
        LocalGet(service),
        LocalGet(mode_str),
        Call(set_mode),
        RefNull(HeapType::EXTERN),
        LocalGet(0),
        LocalGet(provider),
        LocalGet(service),
        I32Const(0),
        I32Const(i32::from(mode == 0)),
        StructNew(cipher_ty),
        Return,
        End,
        End,
        // 2c: alg -> engineSetMode(mode), engineSetPadding(padding)
        LocalGet(provider),
        literal("Cipher", linker),
        LocalGet(alg),
        Call(get_service),
        LocalTee(service),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(service),
        NULL,
        Call(create),
        LocalTee(service),
        RefTestNonNull(HeapType::Concrete(spi_ty)),
        If(E),
        LocalGet(service),
        LocalGet(mode_str),
        Call(set_mode),
        LocalGet(service),
        LocalGet(pad_str),
        Call(set_pad),
        RefNull(HeapType::EXTERN),
        LocalGet(0),
        LocalGet(provider),
        LocalGet(service),
        I32Const(0),
        I32Const(i32::from(mode == 0)),
        StructNew(cipher_ty),
        Return,
        End,
        End,
        End,
        End,
        End,
    ]);

    if mode == 0 {
        code.extend([Br(0), End, End]);
    }
    code.push(LocalGet(saw_padding));
    fail_if(Builtin::Crypto(NoPadding), linker, code);
    throw(Builtin::Crypto(NoAlgorithm), linker, code);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        EXTERN,
    ])
}
