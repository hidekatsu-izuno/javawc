//! Local server lifecycle and the always-present server delegate.
use super::*;
pub(super) mod descriptor;
mod platform;
mod properties;
mod usage;
use crate::java::classfile::STATIC;
use crate::wasm::bytecode::{
    Value,
    documents::cast,
    language::{Class as Language, management::Class as Management},
};

const MEMORY: Builtin = Builtin::Language(Language::Management(Management::MemoryContract));
const SERVER: Builtin = builtin(ServerImpl);
const ID: u32 = 2;
pub(in crate::wasm::bytecode::language::management::jmx) const DELEGATE: &str =
    "JMImplementation:type=MBeanServerDelegate";
const DELEGATE_CLASS: &str = "javax.management.MBeanServerDelegate";
const MEMORY_CLASS: &str = "sun.management.MemoryImpl";
const GET: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
const SET_ONE: &str = "(Ljavax/management/Attribute;)V";
const WITH_DOMAIN: &str = "(Ljava/lang/String;)Ljavax/management/MBeanServer;";
const EMPTY: &str = "()Ljavax/management/MBeanServer;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create(bool, bool),
    Release,
    Find,
    Get,
    Set,
    Info,
    Invoke,
    List(bool),
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::language::management::jmx) fn] class, name, descriptor => Self;
        (ServerFactory, "newMBeanServer" | "createMBeanServer", EMPTY | WITH_DOMAIN) => Self::Create(name == "createMBeanServer", descriptor == WITH_DOMAIN),
        (ServerFactory, "releaseMBeanServer", "(Ljavax/management/MBeanServer;)V") => Self::Release,
        (ServerFactory, "findMBeanServer", "(Ljava/lang/String;)Ljava/util/ArrayList;") => Self::Find,
        (PlatformAdapter | StandardAdapter | StandardBean, "getAttribute", GET) => Self::Get,
        (PlatformAdapter | StandardAdapter | StandardBean, "setAttribute", SET_ONE) => Self::Set,
        (PlatformAdapter | StandardAdapter | StandardBean, "getMBeanInfo", GET_INFO) => Self::Info,
        (PlatformAdapter | StandardAdapter | StandardBean, "getAttributes", "([Ljava/lang/String;)Ljavax/management/AttributeList;") => Self::List(false),
        (PlatformAdapter | StandardAdapter | StandardBean, "setAttributes", "(Ljavax/management/AttributeList;)Ljavax/management/AttributeList;") => Self::List(true),
        (PlatformAdapter | StandardAdapter | StandardBean, "invoke", "(Ljava/lang/String;[Ljava/lang/Object;[Ljava/lang/String;)Ljava/lang/Object;") => Self::Invoke,
    }
    pub(in crate::wasm::bytecode::language::management::jmx) fn access(self) -> u16 {
        if matches!(self, Self::Find | Self::Release | Self::Create(..)) {
            STATIC
        } else {
            0
        }
    }
    pub(in crate::wasm::bytecode::language::management::jmx) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(l.classes.builtin(class), Some(b) if b == builtin(StandardAdapter) || b == builtin(StandardBean))
            && !matches!(self, Self::List(_))
        {
            return standard::emit(self, class, l, c);
        }
        platform::emit(self, class, l, c)?;
        match self {
            Self::Create(keep, domain) => {
                create(class, domain.then_some(0), keep, false, None, l, c)?;
                return Ok(vec![PAYLOAD; 5]);
            }
            Self::Find => {
                let registry = servers(class, 1, l, c)?;
                c.extend([
                    W::LocalGet(0),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::GlobalGet(registry),
                    W::Call(virtual_call(MAP, "values", "()Ljava/util/Collection;", l)?),
                    W::LocalSet(1),
                ]);
                allocate(
                    class,
                    ARRAY_LIST,
                    "(Ljava/util/Collection;)V",
                    &[1],
                    2,
                    l,
                    c,
                )?;
                c.extend([W::Return, W::End]);
                allocate(class, ARRAY_LIST, "()V", &[], 1, l, c)?;
                c.extend([
                    W::LocalSet(1),
                    W::GlobalGet(registry),
                    W::LocalGet(0),
                    W::Call(virtual_call(MAP, "get", LOOKUP, l)?),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(ARRAY_LIST, "add", "(Ljava/lang/Object;)Z", l)?),
                    W::Drop,
                    W::End,
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Release => {
                let registry = servers(class, 1, l, c)?;
                let server = l.classes.load_builtin(SERVER);
                c.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(server)),
                    W::If(BlockType::Empty),
                    W::GlobalGet(registry),
                ]);
                field(server, ID, 0, c);
                c.extend([
                    W::Call(virtual_call(MAP, "remove", LOOKUP, l)?),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::End,
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::IllegalArgumentException),
                    W::Call(word("MBeanServer was not in list!", l)),
                    c,
                );
                return Ok(vec![PAYLOAD]);
            }
            Self::Get => {
                field(class, 0, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                for (name, method, desc, ty) in [
                    ("Verbose", "isVerbose", "()Z", Primitive::Boolean),
                    (
                        "ObjectPendingFinalizationCount",
                        "getObjectPendingFinalizationCount",
                        "()I",
                        Primitive::Int,
                    ),
                ] {
                    equals(1, name, l, c)?;
                    memory(class, l, c)?;
                    c.extend([
                        W::Call(virtual_call(MEMORY, method, desc, l)?),
                        W::Call(static_method(
                            class,
                            Builtin::Wrapper(ty),
                            "valueOf",
                            if name == "Verbose" {
                                "(Z)Ljava/lang/Boolean;"
                            } else {
                                "(I)Ljava/lang/Integer;"
                            },
                            l,
                        )?),
                        W::Return,
                        W::End,
                    ]);
                }
                usage::get(class, l, c)?;
                equals(1, "ObjectName", l, c)?;
                name_value(class, "java.lang:type=Memory", l, c)?;
                c.extend([W::Return, W::End, W::Else]);
                // Builder-created servers expose the supplied delegate, including overrides.
                field(class, 0, 0, c);
                let delegate = l.classes.load_builtin(builtin(ServerDelegate));
                l.type_test(delegate, c);
                c.push(W::If(BlockType::Empty));
                for name in std::iter::once("MBeanServerId").chain(DELEGATE_TEXT.map(|x| x.0)) {
                    equals(1, name, l, c)?;
                    field(class, 0, 0, c);
                    c.extend([
                        W::Call(virtual_call(
                            builtin(ServerDelegate),
                            &format!("get{name}"),
                            STR,
                            l,
                        )?),
                        W::Return,
                        W::End,
                    ]);
                }
                c.push(W::End);
                equals(1, "MBeanServerId", l, c)?;
                field(class, 0, 0, c);
                c.extend([W::Return, W::End]);
                for (name, value) in DELEGATE_TEXT {
                    equals(1, name, l, c)?;
                    c.extend([W::Call(word(value, l)), W::Return, W::End]);
                }
                c.push(W::End);
                c.extend(exceptions::throw_new(
                    l.exception(builtin(AttributeNotFound)),
                ));
                return Ok(vec![PAYLOAD; properties::LOCALS]);
            }
            Self::Set => {
                field(class, 0, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                let attr = l.classes.load_builtin(builtin(Attribute));
                field(attr, 0, 1, c);
                c.push(W::LocalSet(2));
                equals(2, "Verbose", l, c)?;
                field(attr, 1, 1, c);
                c.push(W::LocalTee(2));
                let boolean = Builtin::Wrapper(Primitive::Boolean);
                let ty = l.classes.load_builtin(boolean);
                l.type_test(ty, c);
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                c.extend(exceptions::throw_new(
                    l.exception(builtin(InvalidAttribute)),
                ));
                c.push(W::End);
                memory(class, l, c)?;
                c.extend([
                    W::LocalGet(2),
                    W::Call(virtual_call(boolean, "booleanValue", "()Z", l)?),
                    W::Call(virtual_call(MEMORY, "setVerbose", "(Z)V", l)?),
                    W::Return,
                    W::End,
                    W::End,
                ]);
                c.extend(exceptions::throw_new(
                    l.exception(builtin(AttributeNotFound)),
                ));
                return Ok(vec![PAYLOAD; standard::SET_LOCALS]);
            }
            Self::Invoke => return standard::platform_invoke(class, l, c),
            Self::Info => {
                field(class, 0, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
                info(
                    MEMORY_CLASS,
                    &[
                        "Verbose",
                        "ObjectPendingFinalizationCount",
                        "HeapMemoryUsage",
                        "NonHeapMemoryUsage",
                        "ObjectName",
                    ],
                    l,
                    c,
                )?;
                c.push(W::Else);
                let mut names = vec!["MBeanServerId"];
                names.extend(DELEGATE_TEXT.map(|entry| entry.0));
                info(DELEGATE_CLASS, &names, l, c)?;
                c.push(W::End);
                return Ok(vec![PAYLOAD; properties::LOCALS + 1]);
            }
            Self::List(set) => return attributes(class, set, l, c),
        }
    }
}
pub(in crate::wasm::bytecode::language::management::jmx) const DELEGATE_TEXT: [(&str, &str); 6] = [
    ("SpecificationName", "Java Management Extensions"),
    ("SpecificationVersion", "1.4"),
    ("SpecificationVendor", "Oracle Corporation"),
    ("ImplementationName", "JavaWC JMX"),
    ("ImplementationVendor", "JavaWC"),
    ("ImplementationVersion", env!("CARGO_PKG_VERSION")),
];
fn info<R: Read + Seek>(
    name: &str,
    attrs: &[&str],
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let attributes: Vec<_> = attrs
        .iter()
        .map(|&attr| {
            let ty = match attr {
                "Verbose" => "boolean",
                "ObjectPendingFinalizationCount" => "int",
                "HeapMemoryUsage" | "NonHeapMemoryUsage" => {
                    "javax.management.openmbean.CompositeData"
                }
                "ObjectName" => "javax.management.ObjectName",
                _ => "java.lang.String",
            };
            (attr, ty, attr == "Verbose", attr == "Verbose")
        })
        .collect();
    metadata(
        name,
        &attributes,
        (name == MEMORY_CLASS).then_some(Management::MemoryBean),
        l,
        c,
    )
}

fn metadata<R: Read + Seek>(
    name: &str,
    attrs: &[(&str, &str, bool, bool)],
    bean: Option<Management>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([W::Call(word(name, l)), W::Call(word(name, l))]);
    for &attr in attrs {
        descriptor::attribute(bean, attr, l, c)?;
    }
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljavax/management/MBeanAttributeInfo;")?,
            array_size: attrs.len() as u32,
        },
        W::RefNull(NULL_REF),
    ]);
    standard::platform_info(bean, l, c)?;
    if matches!(
        bean,
        Some(Management::MemoryBean | Management::CollectorBean)
    ) {
        crate::wasm::bytecode::language::management::memory::notifications(
            bean == Some(Management::CollectorBean),
            l,
            c,
        )?;
    } else {
        c.push(W::RefNull(NULL_REF));
    }
    descriptor::bean(bean, l, c)?;
    c.push(W::StructNew(l.builtin_instance(builtin(Info))));
    Ok(())
}

fn equals<R: Read + Seek>(
    local: u32,
    text: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Call(word(text, l)),
        W::LocalGet(local),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
    ]);
    Ok(())
}

pub(super) fn memory<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::Call(static_method(
        class,
        FACTORY,
        "getMemoryMXBean",
        "()Ljava/lang/management/MemoryMXBean;",
        l,
    )?));
    Ok(())
}

fn servers<R: Read + Seek>(
    class: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<u32> {
    let slot = l.object_constant(builtin(ServerFactory), "servers").index;
    c.extend([W::GlobalGet(slot), W::RefIsNull, W::If(BlockType::Empty)]);
    allocate(class, MAP, "()V", &[], tmp, l, c)?;
    c.extend([W::GlobalSet(slot), W::End]);
    Ok(slot)
}

pub(in crate::wasm::bytecode::language::management::jmx) fn name_value<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Call(word(name, l)),
        W::Call(static_method(
            class,
            NAME,
            "getInstance",
            "(Ljava/lang/String;)Ljavax/management/ObjectName;",
            l,
        )?),
    ]);
    Ok(())
}
pub(in crate::wasm::bytecode::language::management::jmx) fn new_id<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let counter = l.builtin_global("javax/management/MBeanServerFactory/nextId", Value::Int);
    c.extend([
        W::GlobalGet(counter),
        W::I32Const(1),
        W::I32Add,
        W::GlobalSet(counter),
        W::Call(word("javawc_", l)),
        W::GlobalGet(counter),
        W::Call(static_method(
            class,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(l.concatenate_strings(2)),
    ]);
    Ok(())
}
pub(in crate::wasm::bytecode::language::management::jmx) fn create<R: Read + Seek>(
    class: u32,
    domain: Option<u32>,
    keep: bool,
    platform: bool,
    supplied: Option<(u32, u32)>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if let Some((delegate, _)) = supplied {
        c.extend([
            W::LocalGet(delegate),
            W::Call(virtual_call(
                builtin(ServerDelegate),
                "getMBeanServerId",
                STR,
                l,
            )?),
        ]);
    } else {
        new_id(class, l, c)?;
    }
    c.push(W::LocalSet(2));
    allocate(class, MAP, "()V", &[], 1, l, c)?;
    if let Some(local) = domain {
        c.extend([
            W::LocalGet(local),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word("DefaultDomain", l)),
            W::Else,
            W::LocalGet(local),
            W::End,
        ]);
    } else {
        c.push(W::Call(word("DefaultDomain", l)));
    }
    c.extend([
        W::LocalGet(2),
        // The repository sees future registrations via the same map.
        W::LocalGet(1),
        W::StructNew(l.builtin_instance(builtin(RepoImpl))),
        supplied.map_or(W::RefNull(NULL_REF), |(delegate, _)| W::LocalGet(delegate)),
        W::I64Const(1),
        supplied.map_or(W::RefNull(NULL_REF), |(_, outer)| W::LocalGet(outer)),
        W::StructNew(l.builtin_instance(SERVER)),
        W::LocalSet(3),
    ]);
    let server = l.classes.load_builtin(SERVER);
    field(server, OUTER, 3, c);
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        cast(server),
        W::LocalGet(3),
        W::StructSet {
            struct_type_index: server,
            field_index: OUTER,
        },
        W::End,
    ]);
    for (name, ty) in [
        (DELEGATE, DELEGATE_CLASS),
        ("java.lang:type=Memory", MEMORY_CLASS),
    ] {
        if !platform && name != DELEGATE {
            continue;
        }
        name_value(class, name, l, c)?;
        c.extend([
            W::LocalSet(4),
            W::LocalGet(1),
            W::LocalGet(4),
            if name == DELEGATE {
                W::LocalGet(supplied.map_or(2, |(delegate, _)| delegate))
            } else {
                W::RefNull(NULL_REF)
            },
            W::StructNew(l.builtin_instance(builtin(PlatformAdapter))),
            W::LocalSet(0),
        ]);
        if name == DELEGATE {
            c.push(W::LocalGet(supplied.map_or(0, |(delegate, _)| delegate)));
        } else {
            memory(class, l, c)?;
        }
        c.extend([
            W::LocalGet(4),
            W::Call(word(ty, l)),
            W::StructNew(l.builtin_instance(builtin(Instance))),
            W::RefNull(NULL_REF),
            W::LocalGet(0),
            W::StructNew(l.builtin_instance(builtin(Record))),
            W::Call(virtual_call(MAP, "put", PUT, l)?),
            W::Drop,
        ]);
    }
    if platform {
        platform::register(class, l, c)?;
    }
    if let Some((delegate, _)) = supplied {
        listeners::delegate_event(class, delegate, true, 4, 0, l, c)?;
    }
    if keep {
        let slot = servers(class, 1, l, c)?;
        c.extend([
            W::GlobalGet(slot),
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(virtual_call(MAP, "put", PUT, l)?),
            W::Drop,
        ]);
    }
    c.push(W::LocalGet(3));
    Ok(())
}

// Bulk operations omit inaccessible attributes and preserve request order.
pub(in crate::wasm::bytecode::language::management::jmx) fn attributes<R: Read + Seek>(
    class: u32,
    set: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let strings = l.classes.load("[Ljava/lang/String;")?;
    allocate(class, builtin(AttributeList), "()V", &[], 2, l, c)?;
    c.extend([
        W::Drop,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(1),
    ]);
    if set {
        c.push(W::Call(virtual_call(ARRAY_LIST, "size", "()I", l)?));
    } else {
        c.extend([cast(strings), W::ArrayLen]);
    }
    c.extend([W::I32GeU, W::BrIf(1), W::Block(BlockType::Empty)]);
    exceptions::open_catch(c);
    if set {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(3),
            W::Call(virtual_call(ARRAY_LIST, "get", "(I)Ljava/lang/Object;", l)?),
            W::LocalTee(4),
            W::Call(virtual_call(builtin(Dynamic), "setAttribute", SET_ONE, l)?),
        ]);
    } else {
        c.extend([
            W::LocalGet(1),
            cast(strings),
            W::LocalGet(3),
            W::ArrayGet(strings),
            W::LocalTee(4),
            W::LocalGet(0),
            W::LocalGet(4),
            W::Call(virtual_call(builtin(Dynamic), "getAttribute", GET, l)?),
            W::StructNew(l.builtin_instance(builtin(Attribute))),
            W::LocalSet(4),
        ]);
    }
    c.extend([
        W::LocalGet(2),
        W::LocalGet(4),
        W::Call(virtual_call(ARRAY_LIST, "add", "(Ljava/lang/Object;)Z", l)?),
        W::Drop,
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(4),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
            l.classes.load_builtin(Builtin::Exception),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Throw(TAG),
        W::End,
        W::End,
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}
