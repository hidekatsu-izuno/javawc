//! LogManager property configuration backed by Java Properties.

use super::logger;
use crate::wasm::bytecode::{
    collections,
    documents::{cast, nonnull},
    instant::static_call,
    security_domain::Class as Security,
};
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};
use wasm_encoder::BlockType;
const EMPTY: BlockType = BlockType::Empty;
const LISTENERS: u32 = 3;
const MAP: Builtin = Builtin::Collections(Collection::Map);
const SET: Builtin = Builtin::Collections(Collection::Set);
const COLL: Builtin = Builtin::Collections(Collection::Collection);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
use crate::wasm::bytecode::Code;

use crate::java::classfile::{MethodRef, PROTECTED, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    Value,
    collections::Class as Collection,
    concat::word,
    documents::{field, virtual_call},
    exceptions::{self, PAYLOAD},
    monitor,
};

use super::{Builtin, Class, Linker, Read, Result, Seek, ValType, W, put};

const OWNER: Builtin = Builtin::Logging(Class::LogManager);
const PROPERTIES: Builtin = Builtin::Collections(Collection::Properties);
const MANAGER: &str = "()Ljava/util/logging/LogManager;";
const STRING_PROPERTY: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const STREAM_CONFIG: &str = "(Ljava/io/InputStream;)V";
const CONFIG: u32 = 0;
const GLOBAL_MANAGER: u32 = 1;
const CONFIGURATION_LOCK: u32 = 2;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Global,
    CheckAccess,
    Property,
    ReadProperties,
    Permission,
    Abstract,
    Bean,
    Add,
    Find,
    Names,
    Listen(bool),
    Defaults,
    Update(bool),
    Reset,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::LoggingPermission,"<init>","(Ljava/lang/String;Ljava/lang/String;)V")=>Self::Permission,
        (Class::LoggingMXBean,"getLoggerNames","()Ljava/util/List;")=>Self::Abstract,
        (Class::LoggingMXBean,"getLoggerLevel"|"getParentLoggerName",STRING_PROPERTY)=>Self::Abstract,
        (Class::LoggingMXBean,"setLoggerLevel","(Ljava/lang/String;Ljava/lang/String;)V")=>Self::Abstract,
        (Class::LogManager,"getLoggingMXBean","()Ljava/util/logging/LoggingMXBean;")=>Self::Bean,
        (Class::LogManager,"getLogger","(Ljava/lang/String;)Ljava/util/logging/Logger;")=>Self::Find,
        (Class::LogManager,"addLogger","(Ljava/util/logging/Logger;)Z")=>Self::Add,
        (Class::LogManager,"getLoggerNames","()Ljava/util/Enumeration;")=>Self::Names,
        (Class::LogManager,"readConfiguration","()V")=>Self::Defaults,
        (Class::LogManager,"updateConfiguration","(Ljava/io/InputStream;Ljava/util/function/Function;)V")=>Self::Update(true),
        (Class::LogManager,"updateConfiguration","(Ljava/util/function/Function;)V")=>Self::Update(false),
        (Class::LogManager,"addConfigurationListener","(Ljava/lang/Runnable;)Ljava/util/logging/LogManager;")=>Self::Listen(true),
        (Class::LogManager,"removeConfigurationListener","(Ljava/lang/Runnable;)V")=>Self::Listen(false),
        (Class::LogManager, "<init>", "()V") => Self::Init,
        (Class::LogManager, "getLogManager", MANAGER) => Self::Global,
        (Class::LogManager, "checkAccess", "()V") => Self::CheckAccess,
        (Class::LogManager, "getProperty", STRING_PROPERTY) => Self::Property,
        (Class::LogManager, "readConfiguration", STREAM_CONFIG) => Self::ReadProperties,
        (Class::LogManager, "reset", "()V") => Self::Reset,
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Listen(_) | Self::Update(_)) {
            9
        } else {
            8
        }
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::Global | Self::Bean => PUBLIC | STATIC,
            Self::Abstract => PUBLIC | crate::java::classfile::ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Permission => permission(class, linker, code),
            Self::Abstract => {
                code.push(W::Unreachable);
                Ok(vec![])
            }
            Self::Bean => {
                crate::wasm::bytecode::language::management::platform_logging::singleton(
                    linker, code,
                );
                Ok(vec![])
            }
            Self::Add => logger::add_registered(linker, code),
            Self::Find => {
                nonnull(1, linker, code);
                logger::lookup_registered(1, 2, linker, code);
                code.push(Get(2));
                Ok(vec![PAYLOAD])
            }
            Self::Names => {
                let locals = logger::registered_names(class, linker, code)?;
                code.push(Call(static_call(
                    class,
                    Builtin::Collections(Collection::Collections),
                    "enumeration",
                    "(Ljava/util/Collection;)Ljava/util/Enumeration;",
                    linker,
                )?));
                Ok(locals)
            }
            Self::Listen(add) => listen(class, add, linker, code),
            Self::Update(_) | Self::Defaults | Self::ReadProperties => {
                configure(class, self, linker, code)
            }
            Self::Init => {
                allocate_properties(class, 1, linker, code)?;
                put(class, 0, CONFIG, [W::LocalGet(1)], code);
                put(class, 0, CONFIGURATION_LOCK, [new_lock(linker)], code);
                Ok(vec![PAYLOAD])
            }
            Self::Global => global(class, linker, code),
            Self::CheckAccess => Ok(vec![]),
            Self::Property => {
                field(class, CONFIG, 0, code);
                let get = virtual_call(PROPERTIES, "getProperty", STRING_PROPERTY, linker)?;
                code.extend([W::LocalGet(1), W::Call(get)]);
                Ok(vec![])
            }
            Self::Reset => reset(class, linker, code),
        }
    }
}

fn global<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let instance = linker.builtin_instance(OWNER);
    let global =
        linker.builtin_global("java/util/logging/LogManager/manager", Value::Ref(instance));
    code.extend([W::GlobalGet(global), W::RefIsNull, W::If(BlockType::Empty)]);
    allocate_properties(class, 0, linker, code)?;
    // Initial configuration errors leave an empty manager. An explicit
    // readConfiguration() still propagates the error to the caller.
    code.push(W::Block(EMPTY));
    exceptions::open_catch(code);
    load_configuration(class, 0, 1, 2, linker, code)?;
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.push(Tee(1));
    let exception = linker.exception(Builtin::Exception);
    linker.type_test(exception, code);
    code.extend([
        W::I32Eqz,
        W::If(EMPTY),
        Get(1),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
    ]);
    code.extend([
        W::LocalGet(0),
        W::I32Const(1),
        new_lock(linker),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::StructNew(instance),
        W::GlobalSet(global),
        W::End,
        W::GlobalGet(global),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn load_configuration<R: Read + Seek>(
    class: u32,
    properties: u32,
    data: u32,
    stream: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    use crate::wasm::{archive_runtime::Import, bytecode::resource};
    let property = static_call(class, Builtin::System, "getProperty", STRING_PROPERTY, l)?;
    let string = l.runtime_string();
    let chars = l.classes.load("[C")?;
    c.extend([Call(word("java.util.logging.config.file", l)), Call(property), Set(data)]);
    resource::optional_chars(data, string, chars, c);
    // Keep the existing ABI slot. The runtime resolves java.home at launch.
    c.push(W::RefNull(wasm_encoder::HeapType::Concrete(chars)));
    let bytes = l.classes.load("[B")?;
    c.extend([
        W::I32Const(i32::from(l.classes.target_release())),
        W::I32Const(0),
        W::ArrayNewDefault(bytes),
        Call(l.import(Import::LoggingConfiguration)),
        Tee(data),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::FileNotFoundException),
    ));
    let (ty, init) = collections::constructor(class, Builtin::ByteArrayInputStream, "([B)V", l)?;
    c.extend([
        W::End,
        W::StructNewDefault(ty),
        Tee(stream),
        Get(data),
        cast(bytes),
        Call(init),
        Get(properties),
        Get(stream),
        Call(virtual_call(PROPERTIES, "load", STREAM_CONFIG, l)?),
    ]);
    Ok(())
}

fn new_lock<R: Read + Seek>(linker: &mut Linker<R>) -> W<'static> {
    W::StructNewDefault(linker.classes.load_builtin(Builtin::Object))
}

fn reset<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let modern = linker.classes.target_release() >= 11;
    let monitor = modern.then(|| lock(class, linker, code));
    allocate_properties(class, 1, linker, code)?;
    if !modern {
        code.extend([
            W::LocalGet(0),
            W::Call(linker.monitor(monitor::Operation::Enter)),
        ]);
    }
    put(class, 0, CONFIG, [W::LocalGet(1)], code);
    if !modern {
        code.extend([
            W::LocalGet(0),
            W::Call(linker.monitor(monitor::Operation::Exit)),
        ]);
    }
    field(class, GLOBAL_MANAGER, 0, code);
    code.push(W::If(BlockType::Empty));
    let mut locals = vec![PAYLOAD];
    locals.extend(super::logger::reset_registered(linker, code)?);
    code.push(W::End);
    if let Some(monitor) = monitor {
        unlock(class, monitor, 1, code);
    }
    Ok(locals)
}

fn lock<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> u32 {
    field(class, CONFIGURATION_LOCK, 0, code);
    code.push(W::Call(linker.monitor(monitor::Operation::Enter)));
    exceptions::open_catch(code);
    linker.monitor(monitor::Operation::Exit)
}

fn unlock(class: u32, monitor_exit: u32, exception: u32, code: &mut Vec<W<'static>>) {
    field(class, CONFIGURATION_LOCK, 0, code);
    code.extend([W::Call(monitor_exit), W::Return]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(exception));
    field(class, CONFIGURATION_LOCK, 0, code);
    code.extend([
        W::Call(monitor_exit),
        W::LocalGet(exception),
        W::Throw(exceptions::TAG),
    ]);
}

fn allocate_properties<R: Read + Seek>(
    caller: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(PROPERTIES);
    let target = MethodRef {
        class: PROPERTIES.name().into(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let init = linker
        .construct(caller, &target, class, class)?
        .expect("Properties constructor");
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(scratch),
        W::Call(init),
    ]);
    Ok(())
}

fn permission<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    let basic = Builtin::SecurityDomain(Security::BasicPermission);
    let base = l.classes.load_builtin(basic);
    let init = l
        .construct(
            class,
            &MethodRef {
                class: basic.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/String;)V".into(),
            },
            base,
            class,
        )?
        .expect("BasicPermission constructor");
    c.extend([
        Get(0),
        Get(1),
        Call(init),
        Get(1),
        Call(word("control", l)),
        Call(l.string_equals()),
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.extend([
        W::End,
        Get(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        Get(2),
        Call(virtual_call(Builtin::String, "length", "()I", l)?),
        W::If(EMPTY),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.extend([W::End, W::End]);
    Ok(vec![])
}
fn allocate<R: Read + Seek>(
    class: u32,
    kind: Collection,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, Builtin::Collections(kind), "()V", l)?;
    c.extend([W::StructNewDefault(ty), Tee(slot), Call(init)]);
    Ok(())
}
fn listen<R: Read + Seek>(
    class: u32,
    add: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    field(class, LISTENERS, 0, c);
    c.extend([Tee(2), W::RefIsNull, W::If(EMPTY)]);
    allocate(class, Collection::IdentityHashMap, 2, l, c)?;
    put(class, 0, LISTENERS, [Get(2)], c);
    c.extend([W::End, Get(2), Get(1)]);
    if add {
        c.extend([
            Get(1),
            Call(virtual_call(MAP, "put", PUT, l)?),
            W::Drop,
            Get(0),
        ]);
    } else {
        c.extend([Call(virtual_call(MAP, "remove", GET, l)?), W::Drop]);
    }
    Ok(vec![PAYLOAD])
}

fn each<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let array = l.classes.load("[Ljava/lang/Object;")?;
    c.extend([
        Call(virtual_call(COLL, "toArray", "()[Ljava/lang/Object;", l)?),
        Set(6),
        W::I32Const(0),
        Set(7),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        Get(7),
        Get(6),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        Get(6),
        cast(array),
        Get(7),
        W::ArrayGet(array),
        Set(8),
        Get(7),
        W::I32Const(1),
        W::I32Add,
        Set(7),
    ]);
    Ok(())
}
fn end(c: &mut Code) {
    c.extend([W::Br(0), W::End, W::End]);
}

fn configure<R: Read + Seek>(
    class: u32,
    method: Method,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let stream = matches!(method, Method::ReadProperties | Method::Update(true));
    let update = matches!(method, Method::Update(_));
    let argc = 1 + u32::from(stream) + u32::from(update);
    let get = virtual_call(PROPERTIES, "getProperty", STRING_PROPERTY, l)?;
    let set = virtual_call(
        PROPERTIES,
        "setProperty",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;",
        l,
    )?;
    allocate_properties(class, 3, l, c)?;
    if stream {
        c.extend([
            Get(3),
            Get(1),
            Call(virtual_call(PROPERTIES, "load", STREAM_CONFIG, l)?),
        ]);
    } else {
        load_configuration(class, 3, 4, 5, l, c)?;
    }
    let guard = (l.classes.target_release() >= 11).then(|| {
        c.push(W::Block(EMPTY));
        lock(class, l, c)
    });
    field(class, CONFIG, 0, c);
    c.push(Set(4));
    if update {
        let mapper = argc - 1;
        c.extend([Get(mapper), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
        allocate(class, Collection::HashSet, 5, l, c)?;
        for slot in [3, 4] {
            c.extend([
                Get(5),
                Get(slot),
                Call(virtual_call(
                    PROPERTIES,
                    "stringPropertyNames",
                    "()Ljava/util/Set;",
                    l,
                )?),
                Call(virtual_call(SET, "addAll", "(Ljava/util/Collection;)Z", l)?),
                W::Drop,
            ]);
        }
        c.push(Get(5));
        each(l, c)?;
        let function = Builtin::by_name("java/util/function/Function").unwrap();
        let binary = Builtin::by_name("java/util/function/BiFunction").unwrap();
        c.extend([
            Get(mapper),
            Get(8),
            Call(virtual_call(function, "apply", GET, l)?),
            Set(9),
        ]);
        nonnull(9, l, c);
        c.extend([
            Get(9),
            Get(4),
            Get(8),
            Call(get),
            Get(3),
            Get(8),
            Call(get),
            Call(virtual_call(binary, "apply", PUT, l)?),
            Tee(9),
            W::RefIsNull,
            W::If(EMPTY),
            Get(3),
            Get(8),
            Call(virtual_call(MAP, "remove", GET, l)?),
            W::Drop,
            W::Else,
            Get(3),
            Get(8),
            Get(9),
            Call(set),
            W::Drop,
            W::End,
        ]);
        end(c);
        c.push(W::End);
    } else {
        c.extend([Get(0), Call(virtual_call(OWNER, "reset", "()V", l)?)]);
    }
    put(class, 0, CONFIG, [Get(3)], c);
    c.extend([
        Get(0),
        Call(virtual_call(
            OWNER,
            "getLoggerNames",
            "()Ljava/util/Enumeration;",
            l,
        )?),
        Set(5),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        Get(5),
        Call(virtual_call(
            Builtin::Collections(Collection::Enumeration),
            "hasMoreElements",
            "()Z",
            l,
        )?),
        W::I32Eqz,
        W::BrIf(1),
        Get(5),
        Call(virtual_call(
            Builtin::Collections(Collection::Enumeration),
            "nextElement",
            "()Ljava/lang/Object;",
            l,
        )?),
        Tee(8),
        Call(word(".level", l)),
        Call(l.concatenate_strings(2)),
        Set(9),
        Get(3),
        Get(9),
        Call(get),
        Tee(10),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    exceptions::open_catch(c);
    c.extend([
        Get(0),
        Get(8),
        Call(virtual_call(
            OWNER,
            "getLogger",
            "(Ljava/lang/String;)Ljava/util/logging/Logger;",
            l,
        )?),
        Get(10),
        Call(virtual_call(
            Builtin::String,
            "trim",
            "()Ljava/lang/String;",
            l,
        )?),
        Call(static_call(
            class,
            Builtin::LoggingLevel,
            "parse",
            "(Ljava/lang/String;)Ljava/util/logging/Level;",
            l,
        )?),
        Call(virtual_call(
            logger::LOGGER,
            "setLevel",
            "(Ljava/util/logging/Level;)V",
            l,
        )?),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::Drop);
    end(c);
    if let Some(exit) = guard {
        field(class, CONFIGURATION_LOCK, 0, c);
        c.extend([Call(exit), W::Br(2)]);
        exceptions::close_catch(c);
        c.push(Set(9));
        field(class, CONFIGURATION_LOCK, 0, c);
        c.extend([Call(exit), Get(9), W::Throw(exceptions::TAG), W::End]);
    }
    field(class, LISTENERS, 0, c);
    c.extend([
        Tee(5),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        Get(5),
        Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
    ]);
    each(l, c)?;
    c.extend([
        Get(8),
        Call(virtual_call(
            Builtin::by_name("java/lang/Runnable").unwrap(),
            "run",
            "()V",
            l,
        )?),
    ]);
    end(c);
    c.push(W::End);
    let mut locals = vec![PAYLOAD; (11 - argc) as usize];
    locals[(7 - argc) as usize] = ValType::I32;
    Ok(locals)
}
