//! Run the configured login modules in order, retaining the shared state and
//! individual module instances across commit, abort, logout and subsequent login.
use super::*;
use exceptions::TAG;

const SUBJECT: u32 = 0;
const HANDLER: u32 = 1;
const STACK: u32 = 2;
const INSTANCES: u32 = 3;
const STATE: u32 = 4;
const PROVIDED: u32 = 5;
const SUCCEEDED: u32 = 6;
const LOADER: u32 = 7;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, INT, PAYLOAD,
];

const JMODULE: Builtin = Builtin::Login(Module);
const JENTRY: Builtin = Builtin::Login(Entry);
const JSUBJECT: Builtin = Builtin::Auth(super::super::auth::Class::Subject);
const INIT: &str = "(Ljavax/security/auth/Subject;Ljavax/security/auth/callback/CallbackHandler;Ljava/util/Map;Ljava/util/Map;)V";

// Locals for a login/logout invocation.
const I: u32 = 1;
const OK: u32 = 2;
const FLAG: u32 = 3;
const CURRENT: u32 = 4;
const INSTANCE: u32 = 5;
const FIRST: u32 = 6;
const REQUIRED: u32 = 7;
const CAUGHT: u32 = 8;
const FAILURE: u32 = 9;
const NAME: u32 = 10;
const LOCALS: &[ValType] = &[
    INT, INT, INT, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
];

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match m.name {
        "<init>" => init(m.desc, class, l, c),
        "getSubject" => {
            field(class, PROVIDED, 0, c);
            field(class, SUCCEEDED, 0, c);
            c.extend([W::I32Or, W::If(BlockType::Result(PAYLOAD))]);
            field(class, SUBJECT, 0, c);
            c.extend([W::Else, NIL, W::End]);
            Ok(vec![])
        }
        "login" => {
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::I32Const(0),
                store(class, SUCCEEDED),
            ]);
            field(class, SUBJECT, 0, c);
            let (ty, init) = collections::constructor(class, JSUBJECT, "()V", l)?;
            c.extend([
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::StructNewDefault(ty),
                W::LocalTee(INSTANCE),
                W::Call(init),
            ]);
            set(class, SUBJECT, INSTANCE, c);
            c.push(W::End);
            exceptions::open_catch(c);
            phase("login", class, l, c)?;
            phase("commit", class, l, c)?;
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::I32Const(1),
                store(class, SUCCEEDED),
                W::Return,
            ]);
            exceptions::close_catch(c);
            c.push(W::LocalTee(FAILURE));
            let login_error = l.classes.load_builtin(LOGIN_ERROR);
            l.type_test(login_error, c);
            c.extend([W::If(BlockType::Empty), W::Block(BlockType::Empty)]);
            exceptions::open_catch(c);
            phase("abort", class, l, c)?;
            c.push(W::Br(2));
            exceptions::close_catch(c);
            c.push(W::LocalTee(CAUGHT));
            let error = l.classes.load_builtin(LOGIN_ERROR);
            l.type_test(error, c);
            c.extend([
                W::BrIf(0),
                W::LocalGet(CAUGHT),
                W::Throw(TAG),
                W::End,
                W::End,
                W::LocalGet(FAILURE),
                W::Throw(TAG),
            ]);
            Ok(LOCALS.to_vec())
        }
        "logout" => {
            field(class, SUBJECT, 0, c);
            c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
            fail("null subject - logout called before login", l, c);
            c.push(W::End);
            phase("logout", class, l, c)?;
            Ok(LOCALS.to_vec())
        }
        _ => unreachable!(),
    }
}
fn fail<R: Read + Seek>(detail: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_message(l.exception(LOGIN_ERROR), literal(detail, l), c)
}

fn init<R: Read + Seek>(
    desc: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let has_config = desc.contains("login/Configuration;");
    let has_subject = desc.contains("auth/Subject;");
    let handler = desc
        .contains("callback/CallbackHandler;")
        .then_some(if has_subject { 3 } else { 2 });
    let cfg = 2 + u32::from(has_config) + u32::from(has_subject) + u32::from(handler.is_some());
    let entries = cfg + 1;
    let copy = cfg + 2;
    let index = cfg + 3;
    l.classes.load("[Ljava/lang/Object;")?;
    let arr = l.classes.reference_array().expect("login module storage");
    c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    fail("Invalid null input: name", l, c);
    c.push(W::End);
    if has_config {
        c.extend([W::LocalGet(4), W::LocalSet(cfg)])
    }
    c.extend([
        W::LocalGet(cfg),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(static_call(class, CFG, "getConfiguration", CONFIG, l)?),
        W::LocalSet(cfg),
        W::End,
    ]);
    let lookup = virtual_call(CFG, "getAppConfigurationEntry", ENTRIES, l)?;
    c.extend([
        W::LocalGet(cfg),
        W::LocalGet(1),
        W::Call(lookup),
        W::LocalTee(entries),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(cfg),
        literal("other", l),
        W::Call(lookup),
        W::LocalTee(entries),
        W::RefIsNull,
        W::If(BlockType::Empty),
        literal("No LoginModules configured for ", l),
        W::LocalGet(1),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(copy),
    ]);
    exceptions::throw_new_with_message(l.exception(LOGIN_ERROR), W::LocalGet(copy), c);
    c.extend([W::End, W::End]);
    for (arg, slot, detail) in [
        (
            has_subject.then_some(2),
            SUBJECT,
            "invalid null Subject provided",
        ),
        (handler, HANDLER, "invalid null CallbackHandler provided"),
    ] {
        if let Some(arg) = arg {
            if !has_config {
                c.extend([W::LocalGet(arg), W::RefIsNull, W::If(BlockType::Empty)]);
                fail(detail, l, c);
                c.push(W::End)
            }
            set(class, slot, arg, c);
        }
    }
    if has_subject {
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            store(class, PROVIDED),
        ])
    }
    // Freeze which entries run at construction time. AppConfigurationEntry is
    // immutable but an application can return a mutable array or subclass.
    for slot in [STACK, INSTANCES] {
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(entries),
            cast(arr),
            W::ArrayLen,
            W::ArrayNewDefault(arr),
            store(class, slot),
        ]);
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(entries),
        cast(arr),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(entries),
        cast(arr),
        W::LocalGet(index),
        W::ArrayGet(arr),
        W::LocalSet(copy),
    ]);
    nonnull(copy, l, c);
    field(class, STACK, 0, c);
    c.extend([cast(arr), W::LocalGet(index)]);
    for (name, d) in [
        ("getLoginModuleName", "()Ljava/lang/String;"),
        (
            "getControlFlag",
            "()Ljavax/security/auth/login/AppConfigurationEntry$LoginModuleControlFlag;",
        ),
        ("getOptions", "()Ljava/util/Map;"),
    ] {
        c.extend([
            W::LocalGet(copy),
            W::Call(virtual_call(JENTRY, name, d, l)?),
        ]);
    }
    c.extend([
        W::StructNew(ty(Entry, l)),
        W::ArraySet(arr),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let (map, create) = collections::constructor(
        class,
        Builtin::Collections(collections::Class::HashMap),
        "()V",
        l,
    )?;
    c.extend([W::StructNewDefault(map), W::LocalTee(copy), W::Call(create)]);
    set(class, STATE, copy, c);
    c.extend([
        W::Call(static_call(
            class,
            Builtin::Thread,
            "currentThread",
            "()Ljava/lang/Thread;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Thread,
            "getContextClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        W::LocalTee(copy),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(static_call(
            class,
            Builtin::ClassLoader,
            "getSystemClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        W::LocalSet(copy),
        W::End,
    ]);
    set(class, LOADER, copy, c);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, INT])
}

// A false module return means abstention, even for a REQUIRED module.
// Preserve the first required failure; a later sufficient success cannot
// override it. Cleanup passes visit every module.
fn phase<R: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let forward = matches!(name, "login" | "commit");
    l.classes.load("[Ljava/lang/Object;")?;
    let arr = l.classes.reference_array().expect("login module storage");
    let entry = ty(Entry, l);
    let flag = ty(Flag, l);
    c.extend([
        W::I32Const(0),
        W::LocalSet(I),
        W::I32Const(0),
        W::LocalSet(OK),
        NIL,
        W::LocalSet(FIRST),
        NIL,
        W::LocalSet(REQUIRED),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
    ]);
    field(class, STACK, 0, c);
    c.extend([cast(arr), W::ArrayLen, W::I32GeU, W::BrIf(1)]);
    for (slot, local) in [(STACK, CURRENT), (INSTANCES, INSTANCE)] {
        field(class, slot, 0, c);
        c.extend([
            cast(arr),
            W::LocalGet(I),
            W::ArrayGet(arr),
            W::LocalSet(local),
        ]);
    }
    field(entry, 1, CURRENT, c);
    c.extend([
        cast(flag),
        W::StructGet {
            struct_type_index: flag,
            field_index: 0,
        },
        W::LocalSet(FLAG),
    ]);
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([W::LocalGet(INSTANCE), W::RefIsNull, W::If(BlockType::Empty)]);
    instantiate(class, entry, arr, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(INSTANCE),
        W::Call(virtual_call(JMODULE, name, "()Z", l)?),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(OK),
    ]);
    if forward {
        // success -> try -> catch label -> next -> loop -> phase end
        c.extend([
            W::LocalGet(FLAG),
            W::I32Const(2),
            W::I32Eq,
            W::LocalGet(REQUIRED),
            W::RefIsNull,
            W::I32And,
            W::BrIf(5),
        ]);
    }
    c.extend([W::End, W::Br(2)]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(CAUGHT));
    let exception = l.classes.load_builtin(Builtin::Exception);
    l.type_test(exception, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CAUGHT),
        W::Throw(TAG),
        W::End,
        W::LocalGet(CAUGHT),
    ]);
    let login = l.exception(LOGIN_ERROR);
    l.type_test(login, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty), W::LocalGet(CAUGHT)]);
    let missing = l.classes.load_builtin(Builtin::ClassNotFoundException);
    l.type_test(missing, c);
    c.extend([
        W::If(BlockType::Result(PAYLOAD)),
        literal("No LoginModule found for ", l),
        W::LocalGet(NAME),
        W::Call(l.concatenate_strings(2)),
        W::Else,
        literal("LoginModule invocation failed", l),
        W::End,
        W::LocalSet(CAUGHT),
    ]);
    c.extend(exceptions::new_throwable(
        login,
        NIL,
        W::LocalGet(CAUGHT),
        false,
    ));
    c.extend([W::LocalSet(CAUGHT), W::End]);
    // REQUIRED=0 and REQUISITE=1 are fatal. Only a REQUISITE failure
    // short-circuits invocation before the last module.
    c.extend([
        W::LocalGet(FLAG),
        W::I32Const(1),
        W::I32LeU,
        W::If(BlockType::Empty),
        W::LocalGet(REQUIRED),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(CAUGHT),
        W::LocalSet(REQUIRED),
        W::End,
    ]);
    if forward {
        c.extend([
            W::LocalGet(FLAG),
            W::I32Const(1),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(REQUIRED),
            W::Throw(TAG),
            W::End,
        ]);
    }
    c.extend([
        W::Else,
        W::LocalGet(FIRST),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(CAUGHT),
        W::LocalSet(FIRST),
        W::End,
        W::End,
        W::End,
    ]);
    c.extend([
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
    ]);
    c.extend([
        W::LocalGet(REQUIRED),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(REQUIRED),
        W::Throw(TAG),
        W::End,
        W::LocalGet(OK),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FIRST),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FIRST),
        W::Throw(TAG),
        W::End,
    ]);
    fail("Login Failure: all modules ignored", l, c);
    c.push(W::End);
    Ok(())
}

fn instantiate<R: Read + Seek>(
    class: u32,
    entry: u32,
    arr: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let for_name = static_call(
        class,
        Builtin::Class,
        "forName",
        "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
        l,
    )?;
    let lookup = virtual_call(
        Builtin::Class,
        "getConstructor",
        "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
        l,
    )?;
    let ctor = crate::java::classfile::MethodRef {
        class: Builtin::ReflectConstructor.name().into(),
        name: "newInstance".into(),
        descriptor: "([Ljava/lang/Object;)Ljava/lang/Object;".into(),
    };
    let create = l.virtual_call(class, &ctor, false)?.0;
    l.classes.load("[Ljava/lang/Class;")?;
    let refs = l
        .classes
        .reference_array()
        .expect("constructor parameter array");
    field(entry, 0, CURRENT, c);
    c.extend([W::LocalTee(NAME), W::I32Const(1)]);
    field(class, LOADER, 0, c);
    c.extend([
        W::Call(for_name),
        W::ArrayNewFixed {
            array_type_index: refs,
            array_size: 0,
        },
        W::Call(lookup),
        NIL,
        W::Call(create),
        W::LocalTee(INSTANCE),
    ]);
    let module = l.classes.load_builtin(JMODULE);
    l.type_test(module, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    fail("Class is not a LoginModule", l, c);
    c.push(W::End);
    field(class, INSTANCES, 0, c);
    c.extend([
        cast(arr),
        W::LocalGet(I),
        W::LocalGet(INSTANCE),
        W::ArraySet(arr),
        W::LocalGet(INSTANCE),
    ]);
    for slot in [SUBJECT, HANDLER, STATE] {
        field(class, slot, 0, c);
    }
    field(entry, 2, CURRENT, c);
    c.push(W::Call(virtual_call(JMODULE, "initialize", INIT, l)?));
    Ok(())
}
