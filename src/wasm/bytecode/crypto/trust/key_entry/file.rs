//! File-backed KeyStore factories. Files.readAllBytes respects the guest's
//! filesystem grants and closes the descriptor before parsing the snapshot.
use super::*;
use crate::wasm::bytecode::{filesystem::path, sasl};
use W::*;
const E: BlockType = BlockType::Empty;
const ERROR: Builtin = Builtin::Crypto(KeyStoreException);
const CALLBACK: Builtin = Builtin::Crypto(CallbackProtection);
const PROMPT: Builtin = Builtin::Sasl(sasl::Class::PasswordCallback);
const OPEN: &str = "(Ljava/lang/String;)Ljava/security/KeyStore;";
const LOAD: &str = "(Ljava/io/InputStream;[C)V";
const TYPE: u32 = 0;
const PROVIDER: u32 = 1;
const FILE: u32 = 2;
const PROTECTION: u32 = 3;
const CACHED: u32 = 4;
const KEY_PROTECTION: u32 = 5;
const FAILURE: u32 = 6;

fn check_file<R: Read + Seek>(file: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(file, l, c);
    c.extend([
        LocalGet(file),
        Call(virtual_call(Builtin::File, "isFile", "()Z", l)?),
        I32Eqz,
        If(E),
        literal(
            "File does not exist or it does not refer to a normal file: ",
            l,
        ),
        LocalGet(file),
        Call(virtual_call(Builtin::File, "toString", STRING, l)?),
        Call(l.concatenate_strings(2)),
    ]);
    // Leave the detail in a scratch local while constructing the exception.
    c.push(LocalSet(file));
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        LocalGet(file),
        c,
    );
    c.push(End);
    Ok(())
}

fn snapshot<R: Read + Seek>(
    caller: u32,
    file: u32,
    data: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        LocalGet(file),
        Call(virtual_call(
            Builtin::File,
            "toPath",
            "()Ljava/nio/file/Path;",
            l,
        )?),
        Call(static_call(
            caller,
            Builtin::NioPath(path::Class::Files),
            "readAllBytes",
            "(Ljava/nio/file/Path;)[B",
            l,
        )?),
        LocalSet(data),
    ]);
    Ok(())
}

fn stream<R: Read + Seek>(
    caller: u32,
    data: u32,
    input: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(caller, Builtin::ByteArrayInputStream, "([B)V", l)?;
    c.extend([
        StructNewDefault(ty),
        LocalTee(input),
        LocalGet(data),
        Call(init),
    ]);
    Ok(())
}

pub(super) fn open<R: Read + Seek>(
    class: u32,
    parameter: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // 2 bytes, 3 input, 4 store, 5 protection, 6 callback, 7 password, 8 format
    check_file(0, l, c)?;
    snapshot(class, 0, 2, l, c)?;
    c.extend([
        LocalGet(2),
        cast(l.classes.load("[B")?),
        Call(l.import(Import::KeyStoreProbe)),
        LocalTee(8),
        I32Eqz,
    ]);
    reject(
        ERROR,
        "Unrecognized keystore format. Please load it with a specified type",
        l,
        c,
    );
    c.extend([
        LocalGet(8),
        I32Const(1),
        I32Eq,
        If(BlockType::Result(PAYLOAD)),
        literal("JKS", l),
        Else,
        literal("PKCS12", l),
        End,
        Call(static_call(class, STORE, "getInstance", OPEN, l)?),
        LocalSet(4),
    ]);
    stream(class, 2, 3, l, c)?;
    if parameter {
        c.extend([
            LocalGet(1),
            RefIsNull,
            If(E),
            RefNull(NULL_REF),
            LocalSet(3),
            Else,
            LocalGet(1),
            Call(virtual_call(
                Builtin::Crypto(LoadStoreParameter),
                "getProtectionParameter",
                "()Ljava/security/KeyStore$ProtectionParameter;",
                l,
            )?),
            LocalSet(5),
        ]);
        password(None, 5, 6, 7, l, c)?;
        c.push(End);
    }
    c.extend([
        LocalGet(4),
        LocalGet(3),
        LocalGet(if parameter { 7 } else { 1 }),
        Call(virtual_call(STORE, "load", LOAD, l)?),
        LocalGet(4),
    ]);
    let mut locals = vec![PAYLOAD; 6];
    locals.push(ValType::I32);
    Ok(locals)
}

pub(super) fn builder<R: Read + Seek>(
    typed: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let file = if typed { 2 } else { 0 };
    let protection = file + 1;
    if typed {
        nonnull(0, l, c);
    }
    nonnull(file, l, c);
    nonnull(protection, l, c);
    c.extend([
        LocalGet(protection),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(PASSWORD))),
        LocalGet(protection),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(CALLBACK))),
        I32Or,
        I32Eqz,
    ]);
    reject(
        Builtin::IllegalArgumentException,
        "Protection must be PasswordProtection or CallbackHandlerProtection",
        l,
        c,
    );
    check_file(file, l, c)?;
    if typed {
        c.extend([LocalGet(0), LocalGet(1)]);
    } else {
        c.extend([literal("", l), RefNull(NULL_REF)]);
    }
    c.extend([
        LocalGet(file),
        LocalGet(protection),
        RefNull(NULL_REF),
        RefNull(NULL_REF),
        RefNull(NULL_REF),
        StructNew(instance(FileStoreBuilder, l)),
    ]);
    Ok(vec![])
}

pub(in crate::wasm::bytecode::crypto::trust) fn password<R: Read + Seek>(
    builder: Option<u32>,
    protection: u32,
    callback: u32,
    pass: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let no_algorithm = Builtin::Crypto(NoAlgorithm);
    c.extend([
        LocalGet(protection),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(PASSWORD))),
        If(E),
        LocalGet(protection),
        Call(virtual_call(PASSWORD, "getPassword", "()[C", l)?),
        LocalSet(pass),
    ]);
    if let Some(class) = builder {
        set_field(class, KEY_PROTECTION, [LocalGet(protection)], c);
    }
    c.extend([
        Else,
        LocalGet(protection),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(CALLBACK))),
        I32Eqz,
    ]);
    reject(
        no_algorithm,
        "ProtectionParameter must be PasswordProtection or CallbackHandlerProtection",
        l,
        c,
    );
    if let Some(class) = builder {
        c.push(literal("Password for keystore ", l));
        field(class, FILE, 0, c);
        c.extend([
            Call(virtual_call(Builtin::File, "getName", STRING, l)?),
            Call(l.concatenate_strings(2)),
        ]);
    } else {
        c.push(literal("Password: ", l));
    }
    c.extend([
        I32Const(0),
        RefNull(NULL_REF),
        StructNew(l.builtin_instance(PROMPT)),
        LocalSet(callback),
        LocalGet(protection),
        Call(virtual_call(
            CALLBACK,
            "getCallbackHandler",
            "()Ljavax/security/auth/callback/CallbackHandler;",
            l,
        )?),
        LocalGet(callback),
        ArrayNewFixed {
            array_type_index: l.classes.load("[Ljavax/security/auth/callback/Callback;")?,
            array_size: 1,
        },
        Call(virtual_call(
            Builtin::Sasl(sasl::Class::CallbackHandler),
            "handle",
            "([Ljavax/security/auth/callback/Callback;)V",
            l,
        )?),
        LocalGet(callback),
        Call(virtual_call(PROMPT, "getPassword", "()[C", l)?),
        LocalSet(pass),
        LocalGet(callback),
        Call(virtual_call(PROMPT, "clearPassword", "()V", l)?),
        LocalGet(pass),
        RefIsNull,
    ]);
    reject(
        if builder.is_some() {
            ERROR
        } else {
            no_algorithm
        },
        "No password provided",
        l,
        c,
    );
    if let Some(class) = builder {
        let (ty, init) = collections::constructor(class, PASSWORD, "([C)V", l)?;
        c.extend([
            StructNewDefault(ty),
            LocalTee(callback),
            LocalGet(pass),
            Call(init),
        ]);
        set_field(class, KEY_PROTECTION, [LocalGet(callback)], c);
    }
    c.push(End);
    Ok(())
}

fn wrap<R: Read + Seek>(msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend(exceptions::new_throwable(
        l.exception(ERROR),
        LocalGet(8),
        literal(msg, l),
        true,
    ));
    c.push(Throw(exceptions::TAG));
}

pub(super) fn get<R: Read + Seek>(
    class: u32,
    protection: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if protection {
        nonnull(1, l, c);
        field(class, CACHED, 0, c);
        c.push(RefIsNull);
        reject(
            Builtin::IllegalStateException,
            "getKeyStore() must be called first",
            l,
            c,
        );
        field(class, KEY_PROTECTION, 0, c);
        return Ok(vec![]);
    }
    // 1 file, 2 protection, 3 callback, 4 password, 5 bytes, 6 input, 7 store, 8 error, 9 attempts
    field(class, CACHED, 0, c);
    c.extend([
        LocalTee(7),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(7),
        Return,
        End,
    ]);
    field(class, FAILURE, 0, c);
    c.extend([LocalTee(8), RefIsNull, I32Eqz, If(E)]);
    wrap("Previous KeyStore instantiation failed", l, c);
    c.push(End);
    field(class, FILE, 0, c);
    c.push(LocalSet(1));
    field(class, PROTECTION, 0, c);
    c.extend([
        LocalSet(2),
        Loop(E),
        LocalGet(9),
        I32Const(1),
        I32Add,
        LocalSet(9),
    ]);
    exceptions::open_catch(c);
    password(Some(class), 2, 3, 4, l, c)?;
    field(class, TYPE, 0, c);
    c.extend([
        Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        If(E),
    ]);
    if l.classes.target_release() >= 9 {
        c.extend([
            LocalGet(1),
            LocalGet(4),
            Call(static_call(
                class,
                STORE,
                "getInstance",
                "(Ljava/io/File;[C)Ljava/security/KeyStore;",
                l,
            )?),
            LocalSet(7),
        ]);
    } else {
        fail(ERROR, "Empty keystore type", l, c);
    }
    c.push(Else);
    field(class, PROVIDER, 0, c);
    c.extend([RefIsNull, If(BlockType::Result(PAYLOAD))]);
    field(class, TYPE, 0, c);
    c.extend([
        Call(static_call(class, STORE, "getInstance", OPEN, l)?),
        Else,
    ]);
    field(class, TYPE, 0, c);
    field(class, PROVIDER, 0, c);
    c.extend([
        Call(static_call(
            class,
            STORE,
            "getInstance",
            "(Ljava/lang/String;Ljava/security/Provider;)Ljava/security/KeyStore;",
            l,
        )?),
        End,
        LocalSet(7),
    ]);
    snapshot(class, 1, 5, l, c)?;
    stream(class, 5, 6, l, c)?;
    c.extend([
        LocalGet(7),
        LocalGet(6),
        LocalGet(4),
        Call(virtual_call(STORE, "load", LOAD, l)?),
        End,
    ]);
    set_field(class, CACHED, [LocalGet(7)], c);
    c.extend([LocalGet(7), Return]);
    exceptions::close_catch(c);
    c.extend([
        LocalTee(8),
        RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Exception))),
        I32Eqz,
        If(E),
        LocalGet(8),
        Throw(exceptions::TAG),
        End,
        LocalGet(2),
        RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(CALLBACK))),
        LocalGet(9),
        I32Const(3),
        I32LtU,
        I32And,
        LocalGet(8),
        RefTestNonNull(HeapType::Concrete(l.exception(Builtin::IOException))),
        I32And,
        If(E),
        LocalGet(8),
        Call(virtual_call(
            Builtin::Throwable,
            "getCause",
            "()Ljava/lang/Throwable;",
            l,
        )?),
        RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::Crypto(UnrecoverableKey)),
        )),
        BrIf(1),
        End,
    ]);
    set_field(class, FAILURE, [LocalGet(8)], c);
    wrap("KeyStore instantiation failed", l, c);
    c.extend([End, Unreachable]);
    let mut locals = vec![PAYLOAD; 8];
    locals.push(ValType::I32);
    Ok(locals)
}
