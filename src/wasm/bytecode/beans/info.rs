//! Discovery of ordinary bean properties from the guest class's public methods.

mod annotations;
mod event_sets;
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive, collections, concat::word, documents::nonnull, link::NULL_REF,
    threads::group::BEAN_INFO_CACHE,
};
use wasm_encoder::BlockType;

pub(super) const BEAN_INIT: &str = "(Ljava/lang/Class;)V";
pub(super) const CUSTOM_INIT: &str = "(Ljava/lang/Class;Ljava/lang/Class;)V";
pub(super) const BEAN_CLASS: u32 = feature::FIELDS.len() as u32;
pub(super) const CUSTOMIZER: u32 = BEAN_CLASS + 1;
const METHOD_REF: u32 = feature::FIELDS.len() as u32;
const PARAMETER_DESCRIPTORS: u32 = METHOD_REF + 1;
const INTROSPECTOR: Builtin = Builtin::Beans(Introspector);
const PROPERTY: Builtin = Builtin::Beans(PropertyDescriptor);
const TREE_MAP: Builtin = Builtin::Collections(collections::Class::TreeMap);
const WEAK_MAP: Builtin = Builtin::Collections(collections::Class::WeakHashMap);
const ENTRY: Builtin = Builtin::Collections(collections::Class::MapEntry);
const SET: Builtin = Builtin::Collections(collections::Class::Set);
const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
const MAP_GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const MAP_PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const PARAMETERS: &str = "()[Ljava/lang/Class;";
const ASSIGNABLE: &str = "(Ljava/lang/Class;)Z";
const METHODS: &str = "()[Ljava/lang/reflect/Method;";
const STARTS: &str = "(Ljava/lang/String;)Z";
const DESCRIPTORS: &str = "()[Ljava/beans/PropertyDescriptor;";
pub(super) const DISCOVER: &str = "(Ljava/lang/Class;)Ljava/beans/BeanInfo;";
pub(super) const DISCOVER_STOP: &str = "(Ljava/lang/Class;Ljava/lang/Class;)Ljava/beans/BeanInfo;";
pub(super) const DISCOVER_FLAGS: &str = "(Ljava/lang/Class;I)Ljava/beans/BeanInfo;";
pub(super) const DISCOVER_STOP_FLAGS: &str =
    "(Ljava/lang/Class;Ljava/lang/Class;I)Ljava/beans/BeanInfo;";

const STOP: u32 = 1;
const FLAGS: u32 = 2;
const GROUPS: u32 = 3;
const ENTRIES: u32 = 4;
const RESULT: u32 = 5;
const POSITION: u32 = 6;
const KEY: u32 = 7;
const CANDIDATES: u32 = 8;
const COUNT: u32 = 9;
const INDEX: u32 = 10;
const METHOD: u32 = 11;
const NAME: u32 = 12;
const ARITY: u32 = 13;
const READER: u32 = 14;
const READ_TYPE: u32 = 15;
const BOOLEAN_READER: u32 = 16;
const WRITER: u32 = 17;
const WRITE_TYPE: u32 = 18;
const TYPE: u32 = 19;
const DESCRIPTOR: u32 = 20;
const BOUND: u32 = 21;
const PREFIX: u32 = 22;
const SCRATCH: u32 = 23;
const THREAD_GROUP: u32 = 24;
const CACHE: u32 = 25;
const INFO: u32 = 26;
const CLASS_CURSOR: u32 = 27;
const INTERFACES: u32 = 28;
const INTERFACE_INDEX: u32 = 29;
const USE_ALL_BEANINFO: i32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Discover { stop: bool, flags: bool },
    Flush(bool),
    BeanInit(bool),
    BeanField(u32),
    Descriptor,
    Properties,
    Abstract,
    Empty,
    DefaultIndex,
    AnnotatedIndex(bool),
    LoadImage,
    Events,
    Listeners(bool),
    SetFlag(u32),
    NoDescriptor,
    MethodInit(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Introspector, "getBeanInfo", DISCOVER | DISCOVER_STOP | DISCOVER_FLAGS | DISCOVER_STOP_FLAGS) => {
            Self::Discover {
                stop: matches!(descriptor, DISCOVER_STOP | DISCOVER_STOP_FLAGS),
                flags: matches!(descriptor, DISCOVER_FLAGS | DISCOVER_STOP_FLAGS),
            }
        },
        (Introspector, "flushCaches", "()V") => Self::Flush(false),
        (Introspector, "flushFromCaches", "(Ljava/lang/Class;)V") => Self::Flush(true),
        (BeanDescriptor,"<init>",BEAN_INIT | CUSTOM_INIT)=> Self::BeanInit(descriptor==CUSTOM_INIT),
        (BeanDescriptor,"getBeanClass",GET_CLASS)=>Self::BeanField(BEAN_CLASS),
        (BeanDescriptor,"getCustomizerClass",GET_CLASS)=>Self::BeanField(CUSTOMIZER),
        (SimpleBeanInfo | ParameterDescriptor,"<init>","()V")=>Self::Empty,
        (MethodDescriptor,"<init>","(Ljava/lang/reflect/Method;)V")=>Self::MethodInit(false),
        (MethodDescriptor,"<init>","(Ljava/lang/reflect/Method;[Ljava/beans/ParameterDescriptor;)V")=>Self::MethodInit(true),
        (MethodDescriptor,"getMethod",GET_METHOD)=>Self::BeanField(METHOD_REF),
        (MethodDescriptor,"getParameterDescriptors","()[Ljava/beans/ParameterDescriptor;")=>Self::BeanField(PARAMETER_DESCRIPTORS),
        (SimpleBeanInfo,"getBeanDescriptor","()Ljava/beans/BeanDescriptor;")=>Self::NoDescriptor,
        (SimpleBeanInfo,"getPropertyDescriptors","()[Ljava/beans/PropertyDescriptor;")=>Self::NoDescriptor,
        (BeanInfo,"getMethodDescriptors","()[Ljava/beans/MethodDescriptor;")=>Self::Abstract,
        (SimpleBeanInfo,"getMethodDescriptors","()[Ljava/beans/MethodDescriptor;")=>Self::NoDescriptor,
        (GenericBeanInfo,"getEventSetDescriptors","()[Ljava/beans/EventSetDescriptor;")=>Self::Events,
        (EventSetDescriptor,"getListenerType",GET_CLASS)=>Self::BeanField(event_sets::LISTENER),
        (EventSetDescriptor,"getAddListenerMethod",GET_METHOD)=>Self::BeanField(event_sets::ADD),
        (EventSetDescriptor,"getRemoveListenerMethod",GET_METHOD)=>Self::BeanField(event_sets::REMOVE),
        (EventSetDescriptor,"getGetListenerMethod",GET_METHOD)=>Self::BeanField(event_sets::GET),
        (EventSetDescriptor,"getListenerMethods",METHODS)=>Self::Listeners(false),
        (EventSetDescriptor,"getListenerMethodDescriptors","()[Ljava/beans/MethodDescriptor;")=>Self::Listeners(true),
        (EventSetDescriptor,"isUnicast","()Z")=>Self::BeanField(event_sets::UNICAST),
        (EventSetDescriptor,"setUnicast","(Z)V")=>Self::SetFlag(event_sets::UNICAST),
        (EventSetDescriptor,"isInDefaultEventSet","()Z")=>Self::BeanField(event_sets::DEFAULT),
        (EventSetDescriptor,"setInDefaultEventSet","(Z)V")=>Self::SetFlag(event_sets::DEFAULT),
        (BeanInfo,"getEventSetDescriptors","()[Ljava/beans/EventSetDescriptor;")=>Self::Abstract,
        (SimpleBeanInfo,"getEventSetDescriptors","()[Ljava/beans/EventSetDescriptor;")=>Self::NoDescriptor,
        (BeanInfo,"getAdditionalBeanInfo","()[Ljava/beans/BeanInfo;")=>Self::Abstract,
        (SimpleBeanInfo,"getAdditionalBeanInfo","()[Ljava/beans/BeanInfo;")=>Self::NoDescriptor,
        (BeanInfo,"getIcon","(I)Ljava/awt/Image;")=>Self::Abstract,
        (SimpleBeanInfo,"loadImage","(Ljava/lang/String;)Ljava/awt/Image;")=>Self::LoadImage,
        (SimpleBeanInfo,"getIcon","(I)Ljava/awt/Image;")=>Self::NoDescriptor,
        (BeanInfo,"getDefaultPropertyIndex","()I")=>Self::Abstract,
        (SimpleBeanInfo,"getDefaultPropertyIndex","()I")=>Self::DefaultIndex,
        (GenericBeanInfo,"getDefaultPropertyIndex","()I")=>Self::AnnotatedIndex(false),
        (GenericBeanInfo,"getDefaultEventIndex","()I")=>Self::AnnotatedIndex(true),
        (BeanInfo,"getDefaultEventIndex","()I")=>Self::Abstract,
        (SimpleBeanInfo,"getDefaultEventIndex","()I")=>Self::DefaultIndex,
        (BeanInfo,"getBeanDescriptor","()Ljava/beans/BeanDescriptor;")=>Self::Abstract,
        (GenericBeanInfo,"getBeanDescriptor","()Ljava/beans/BeanDescriptor;")=>Self::Descriptor,
        (BeanInfo, "getPropertyDescriptors", DESCRIPTORS) => Self::Abstract,
        (GenericBeanInfo, "getPropertyDescriptors", DESCRIPTORS) => Self::Properties,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Discover {
                stop: true,
                flags: true,
            } => discover(class, linker, code),
            Self::Discover { stop, flags } => {
                let full = call(
                    class,
                    INTROSPECTOR,
                    "getBeanInfo",
                    DISCOVER_STOP_FLAGS,
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    if stop {
                        W::LocalGet(1)
                    } else {
                        W::RefNull(NULL_REF)
                    },
                    if flags {
                        W::LocalGet(1)
                    } else {
                        W::I32Const(USE_ALL_BEANINFO)
                    },
                    W::Call(full),
                ]);
                Ok(Vec::new())
            }
            Self::Events => event_sets::discover_events(class, linker, code),
            Self::Listeners(descriptors) => event_sets::listeners(class, descriptors, linker, code),
            Self::SetFlag(field) => {
                code.extend(set(class, field, W::LocalGet(1)));
                Ok(Vec::new())
            }
            Self::LoadImage => {
                use crate::wasm::bytecode::{desktop, exceptions};
                // Resolve relative paths against the concrete BeanInfo subclass.
                exceptions::open_catch(code);
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::Object,
                        "getClass",
                        GET_CLASS,
                        linker,
                    )?),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Class,
                        "getResource",
                        "(Ljava/lang/String;)Ljava/net/URL;",
                        linker,
                    )?),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    W::Call(call(
                        class,
                        Builtin::Desktop(desktop::Class::ImageIo),
                        "read",
                        "(Ljava/net/URL;)Ljava/awt/image/BufferedImage;",
                        linker,
                    )?),
                    W::Return,
                ]);
                exceptions::close_catch(code);
                code.extend([
                    W::LocalTee(2),
                    W::RefTestNonNull(HeapType::Concrete(
                        linker.classes.load_builtin(Builtin::Exception),
                    )),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::Throw(exceptions::TAG),
                    W::End,
                    W::RefNull(NULL_REF),
                ]);
                Ok(vec![PAYLOAD])
            }
            Self::Flush(one) => flush(one, linker, code),
            Self::BeanInit(custom) => {
                nonnull(1, linker, code);
                code.extend(set(class, BEAN_CLASS, W::LocalGet(1)));
                code.extend(set(
                    class,
                    CUSTOMIZER,
                    if custom {
                        W::LocalGet(2)
                    } else {
                        W::RefNull(NULL_REF)
                    },
                ));
                let annotation_local = if custom { 3 } else { 2 };
                let locals = annotations::bean(annotation_local, linker, code)?;
                // Strip the package from the binary name, preserving nested class names.
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::Class, "getName", GET_STRING, linker)?),
                    W::LocalSet(1),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(1),
                    W::I32Const(46),
                    W::Call(virtual_call(
                        Builtin::String,
                        "lastIndexOf",
                        "(I)I",
                        linker,
                    )?),
                    W::I32Const(1),
                    W::I32Add,
                    W::Call(virtual_call(
                        Builtin::String,
                        "substring",
                        "(I)Ljava/lang/String;",
                        linker,
                    )?),
                    W::Call(virtual_call(
                        Builtin::Beans(FeatureDescriptor),
                        "setName",
                        SET_STRING,
                        linker,
                    )?),
                ]);
                Ok(locals)
            }
            Self::BeanField(slot) => {
                code.extend(get(class, slot, 0));
                Ok(Vec::new())
            }
            Self::Descriptor => {
                code.extend(get(class, 1, 0));
                Ok(Vec::new())
            }
            Self::Properties => {
                code.extend(get(class, 0, 0));
                Ok(Vec::new())
            }
            Self::Empty => Ok(Vec::new()),
            Self::NoDescriptor => {
                code.push(W::RefNull(NULL_REF));
                Ok(Vec::new())
            }
            Self::AnnotatedIndex(event) => annotations::default_index(class, event, linker, code),
            Self::DefaultIndex => {
                code.push(W::I32Const(-1));
                Ok(Vec::new())
            }
            Self::MethodInit(parameters) => {
                nonnull(1, linker, code);
                code.extend(set(class, METHOD_REF, W::LocalGet(1)));
                code.extend(set(
                    class,
                    PARAMETER_DESCRIPTORS,
                    if parameters {
                        W::LocalGet(2)
                    } else {
                        W::RefNull(NULL_REF)
                    },
                ));
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Method,
                        "getName",
                        GET_STRING,
                        linker,
                    )?),
                    W::Call(virtual_call(
                        Builtin::Beans(FeatureDescriptor),
                        "setName",
                        SET_STRING,
                        linker,
                    )?),
                ]);
                Ok(Vec::new())
            }
            Self::Abstract => {
                code.push(W::Unreachable);
                Ok(Vec::new())
            }
        }
    }
}

fn discover<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, linker, code);
    validate_stop(linker, code)?;
    code.extend([
        W::LocalGet(STOP),
        W::RefIsNull,
        W::LocalGet(FLAGS),
        W::I32Const(USE_ALL_BEANINFO),
        W::I32Eq,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    let group = current_group(linker, code)?;
    code.push(W::LocalSet(THREAD_GROUP));
    code.extend(get(group, BEAN_INFO_CACHE, THREAD_GROUP));
    code.extend([
        W::LocalTee(CACHE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CACHE),
        W::LocalGet(0),
        W::Call(virtual_call(WEAK_MAP, "get", MAP_GET, linker)?),
        W::LocalTee(INFO),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(INFO),
        W::Return,
        W::End,
        W::End,
        W::End,
    ]);
    bound(class, linker, code)?;
    collect(class, linker, code)?;

    let array = linker.classes.load("[Ljava/beans/PropertyDescriptor;")?;
    let size = virtual_call(TREE_MAP, "size", "()I", linker)?;
    let entry_set = virtual_call(TREE_MAP, "entrySet", "()Ljava/util/Set;", linker)?;
    let iterator = virtual_call(SET, "iterator", "()Ljava/util/Iterator;", linker)?;
    let more = virtual_call(ITERATOR, "hasNext", "()Z", linker)?;
    let next = virtual_call(ITERATOR, "next", GET_OBJECT, linker)?;
    let get_key = virtual_call(ENTRY, "getKey", GET_OBJECT, linker)?;
    let get_value = virtual_call(ENTRY, "getValue", GET_OBJECT, linker)?;
    let size_of_group = virtual_call(LIST, "size", "()I", linker)?;
    code.extend([
        W::LocalGet(GROUPS),
        W::Call(size),
        W::ArrayNewDefault(array),
        W::LocalSet(RESULT),
        W::LocalGet(GROUPS),
        W::Call(entry_set),
        W::Call(iterator),
        W::LocalSet(ENTRIES),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ENTRIES),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ENTRIES),
        W::Call(next),
        W::LocalTee(SCRATCH),
        W::Call(get_key),
        W::LocalSet(KEY),
        W::LocalGet(SCRATCH),
        W::Call(get_value),
        W::LocalTee(CANDIDATES),
        W::Call(size_of_group),
        W::LocalSet(COUNT),
    ]);
    reader(linker, code)?;
    writer(linker, code)?;
    publish(linker, code)?;
    code.extend([
        W::LocalGet(RESULT),
        cast(array),
        W::LocalGet(POSITION),
        W::LocalGet(DESCRIPTOR),
        W::ArraySet(array),
        W::LocalGet(POSITION),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POSITION),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let bean = Builtin::Beans(BeanDescriptor);
    let ty = linker.builtin_instance(bean);
    let init = linker
        .construct(class, &reference(bean, "<init>", BEAN_INIT), ty, ty)?
        .expect("BeanDescriptor constructor");
    code.extend([
        W::StructNewDefault(ty),
        W::LocalTee(DESCRIPTOR),
        W::LocalGet(0),
        W::Call(init),
        W::LocalGet(RESULT),
        W::LocalGet(DESCRIPTOR),
        W::LocalGet(STOP),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(Builtin::Beans(GenericBeanInfo))),
        W::LocalSet(INFO),
        W::LocalGet(THREAD_GROUP),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([W::LocalGet(CACHE), W::RefIsNull, W::If(BlockType::Empty)]);
    construct(WEAK_MAP, CACHE, linker, code)?;
    code.extend([
        W::LocalGet(THREAD_GROUP),
        cast(group),
        W::LocalGet(CACHE),
        cache_field(group),
        W::End,
        W::LocalGet(CACHE),
        W::LocalGet(0),
        W::LocalGet(INFO),
        W::Call(virtual_call(WEAK_MAP, "put", MAP_PUT, linker)?),
        W::Drop,
        W::End,
        W::LocalGet(INFO),
    ]);
    Ok(discovery_locals(GROUPS))
}

fn discovery_locals(first: u32) -> Vec<ValType> {
    (first..=INTERFACE_INDEX)
        .map(|local| match local {
            POSITION | COUNT | INDEX | ARITY | BOOLEAN_READER | BOUND | PREFIX
            | INTERFACE_INDEX => ValType::I32,
            _ => PAYLOAD,
        })
        .collect()
}

fn flush<R: Read + Seek>(
    one: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if one {
        nonnull(0, linker, code);
        let group = current_group(linker, code)?;
        code.extend([
            cast(group),
            W::StructGet {
                struct_type_index: group,
                field_index: BEAN_INFO_CACHE,
            },
            W::LocalTee(1),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::LocalGet(0),
            W::Call(virtual_call(WEAK_MAP, "remove", MAP_GET, linker)?),
            W::Drop,
            W::End,
        ]);
        Ok(vec![PAYLOAD])
    } else {
        let group = current_group(linker, code)?;
        code.extend([cast(group), W::RefNull(NULL_REF), cache_field(group)]);
        Ok(Vec::new())
    }
}

fn current_group<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<u32> {
    code.extend([
        W::Call(linker.current_thread()),
        W::Call(virtual_call(
            Builtin::Thread,
            "getThreadGroup",
            "()Ljava/lang/ThreadGroup;",
            linker,
        )?),
    ]);
    Ok(linker.classes.load_builtin(Builtin::ThreadGroup))
}

fn cache_field(group: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: group,
        field_index: BEAN_INFO_CACHE,
    }
}

fn validate_stop<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let parent = virtual_call(Builtin::Class, "getSuperclass", GET_CLASS, linker)?;
    let name = virtual_call(Builtin::Class, "getName", GET_STRING, linker)?;
    let concat = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(STOP),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(0),
        W::LocalSet(CLASS_CURSOR),
        W::Loop(BlockType::Empty),
        W::LocalGet(CLASS_CURSOR),
        W::Call(parent),
        W::LocalTee(CLASS_CURSOR),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(STOP),
        W::Call(name),
        W::Call(word(" not superclass of ", linker)),
        W::Call(concat),
        W::LocalGet(0),
        W::Call(name),
        W::Call(concat),
        W::LocalSet(SCRATCH),
    ]);
    throw(W::LocalGet(SCRATCH), linker, code);
    code.extend([
        W::End,
        W::LocalGet(CLASS_CURSOR),
        W::LocalGet(STOP),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn included<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let interface = virtual_call(Builtin::Class, "isInterface", "()Z", linker)?;
    let assignable = virtual_call(Builtin::Class, "isAssignableFrom", ASSIGNABLE, linker)?;
    let parent = virtual_call(Builtin::Class, "getSuperclass", GET_CLASS, linker)?;
    let interfaces = virtual_call(Builtin::Class, "getInterfaces", PARAMETERS, linker)?;
    let array = linker.classes.load("[Ljava/lang/Class;")?;
    code.extend([
        W::Block(BlockType::Result(ValType::I32)),
        W::LocalGet(STOP),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Br(1),
        W::End,
        W::LocalGet(SCRATCH),
        W::LocalGet(STOP),
        W::Call(assignable),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Br(1),
        W::End,
        W::LocalGet(SCRATCH),
        W::Call(interface),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalSet(CLASS_CURSOR),
        W::Loop(BlockType::Empty),
        W::LocalGet(CLASS_CURSOR),
        W::Call(interfaces),
        W::LocalSet(INTERFACES),
        W::I32Const(0),
        W::LocalSet(INTERFACE_INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INTERFACE_INDEX),
        W::LocalGet(INTERFACES),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(SCRATCH),
        W::LocalGet(INTERFACES),
        cast(array),
        W::LocalGet(INTERFACE_INDEX),
        W::ArrayGet(array),
        W::Call(assignable),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Br(5),
        W::End,
        W::LocalGet(INTERFACE_INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INTERFACE_INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(CLASS_CURSOR),
        W::Call(parent),
        W::LocalTee(CLASS_CURSOR),
        W::LocalGet(STOP),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::End,
        W::I32Const(0),
        W::End,
    ]);
    Ok(())
}

fn construct<R: Read + Seek>(
    owner: Builtin,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(owner);
    let constructor = linker
        .construct(OBJECT, &reference(owner, "<init>", "()V"), class, class)?
        .expect("bean introspection collection constructor");
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(local),
        W::Call(constructor),
    ]);
    Ok(())
}

fn collect<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let methods = linker.classes.load("[Ljava/lang/reflect/Method;")?;
    let get_methods = virtual_call(Builtin::Class, "getMethods", METHODS, linker)?;
    let modifier = virtual_call(Builtin::Method, "getModifiers", "()I", linker)?;
    let bridge = virtual_call(Builtin::Method, "isBridge", "()Z", linker)?;
    let owner = virtual_call(Builtin::Method, "getDeclaringClass", GET_CLASS, linker)?;
    let is_interface = virtual_call(Builtin::Class, "isInterface", "()Z", linker)?;
    let get_name = virtual_call(Builtin::Method, "getName", GET_STRING, linker)?;
    let get_arity = virtual_call(Builtin::Method, "getParameterCount", "()I", linker)?;
    let returns = virtual_call(Builtin::Method, "getReturnType", GET_CLASS, linker)?;
    let starts = virtual_call(Builtin::String, "startsWith", STARTS, linker)?;
    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
    let substring = virtual_call(
        Builtin::String,
        "substring",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let decapitalize = call(
        class,
        INTROSPECTOR,
        "decapitalize",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let void = linker.primitive_mirror(Primitive::Void).1;
    let boolean = linker.primitive_mirror(Primitive::Boolean).1;
    let get_group = virtual_call(TREE_MAP, "get", MAP_GET, linker)?;
    let put = virtual_call(TREE_MAP, "put", MAP_PUT, linker)?;
    let append = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
    construct(TREE_MAP, GROUPS, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(get_methods),
        W::LocalTee(CANDIDATES),
        cast(methods),
        W::ArrayLen,
        W::LocalSet(COUNT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(CANDIDATES),
        cast(methods),
        W::LocalGet(INDEX),
        W::ArrayGet(methods),
        W::LocalSet(METHOD),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(METHOD),
        W::Call(modifier),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::BrIf(0),
        W::LocalGet(METHOD),
        W::Call(bridge),
        W::BrIf(0),
        W::LocalGet(METHOD),
        W::Call(owner),
        W::LocalTee(SCRATCH),
        W::LocalGet(0),
        W::RefEq,
        W::I32Eqz,
        W::LocalGet(SCRATCH),
        W::Call(is_interface),
        W::I32And,
    ]);
    if linker.classes.target_release() >= 17 {
        // Inherited interface property methods are discovered through default implementations.
        code.extend([
            W::LocalGet(METHOD),
            W::Call(modifier),
            W::I32Const(i32::from(ABSTRACT)),
            W::I32And,
            W::I32Eqz,
            W::I32Eqz,
            W::I32And,
        ]);
    }
    code.push(W::BrIf(0));
    included(linker, code)?;
    code.extend([
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(METHOD),
        W::Call(get_name),
        W::LocalSet(NAME),
        W::LocalGet(METHOD),
        W::Call(get_arity),
        W::LocalSet(ARITY),
        W::LocalGet(METHOD),
        W::Call(returns),
        W::LocalSet(TYPE),
        W::Block(BlockType::Result(ValType::I32)),
    ]);
    for (prefix, arity, return_type, equal) in [
        ("is", 0, boolean, true),
        ("get", 0, void, false),
        ("set", 1, void, true),
    ] {
        code.extend([
            W::LocalGet(ARITY),
            W::I32Const(arity),
            W::I32Eq,
            W::LocalGet(NAME),
            W::Call(word(prefix, linker)),
            W::Call(starts),
            W::I32And,
            W::LocalGet(TYPE),
            W::Call(return_type),
            W::RefEq,
        ]);
        if !equal {
            code.push(W::I32Eqz);
        }
        code.extend([
            W::I32And,
            W::If(BlockType::Empty),
            W::I32Const(prefix.len() as i32),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([
        W::I32Const(0),
        W::End,
        W::LocalSet(PREFIX),
        W::LocalGet(PREFIX),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(NAME),
        W::Call(length),
        W::LocalGet(PREFIX),
        W::I32LeU,
        W::BrIf(0),
        W::LocalGet(NAME),
        W::LocalGet(PREFIX),
        W::Call(substring),
        W::Call(decapitalize),
        W::LocalSet(KEY),
        W::LocalGet(GROUPS),
        W::LocalGet(KEY),
        W::Call(get_group),
        W::LocalTee(SCRATCH),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    construct(LIST, SCRATCH, linker, code)?;
    code.extend([
        W::LocalGet(GROUPS),
        W::LocalGet(KEY),
        W::LocalGet(SCRATCH),
        W::Call(put),
        W::Drop,
        W::End,
        W::LocalGet(SCRATCH),
        W::LocalGet(METHOD),
        W::Call(append),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn group_loop<R: Read + Seek>(
    arity: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let at = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", linker)?;
    let count = virtual_call(Builtin::Method, "getParameterCount", "()I", linker)?;
    code.extend([
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(CANDIDATES),
        W::LocalGet(INDEX),
        W::Call(at),
        W::LocalSet(METHOD),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(METHOD),
        W::Call(count),
        W::I32Const(arity),
        W::I32Ne,
        W::BrIf(0),
    ]);
    Ok(())
}

fn reader<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let name = virtual_call(Builtin::Method, "getName", GET_STRING, linker)?;
    let returns = virtual_call(Builtin::Method, "getReturnType", GET_CLASS, linker)?;
    let starts = virtual_call(Builtin::String, "startsWith", STARTS, linker)?;
    let assignable = virtual_call(Builtin::Class, "isAssignableFrom", ASSIGNABLE, linker)?;
    let owner = virtual_call(Builtin::Method, "getDeclaringClass", GET_CLASS, linker)?;
    code.extend([
        W::RefNull(NULL_REF),
        W::LocalSet(READER),
        W::RefNull(NULL_REF),
        W::LocalSet(READ_TYPE),
        W::I32Const(0),
        W::LocalSet(BOOLEAN_READER),
    ]);
    group_loop(0, linker, code)?;
    code.extend([
        W::LocalGet(METHOD),
        W::Call(name),
        W::Call(word("is", linker)),
        W::Call(starts),
        W::LocalSet(PREFIX),
        W::LocalGet(METHOD),
        W::Call(returns),
        W::LocalSet(TYPE),
        W::LocalGet(BOOLEAN_READER),
        W::LocalGet(PREFIX),
        W::I32GtU,
        W::BrIf(0),
        W::LocalGet(READER),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(BOOLEAN_READER),
        W::LocalGet(PREFIX),
        W::I32Eq,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(READ_TYPE),
        W::LocalGet(TYPE),
        W::Call(assignable),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(READ_TYPE),
        W::LocalGet(TYPE),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(READER),
        W::Call(owner),
        W::LocalGet(METHOD),
        W::Call(owner),
        W::Call(assignable),
        W::I32Eqz,
        W::BrIf(2),
        W::End,
        W::End,
        W::LocalGet(METHOD),
        W::LocalSet(READER),
        W::LocalGet(TYPE),
        W::LocalSet(READ_TYPE),
        W::LocalGet(PREFIX),
        W::LocalSet(BOOLEAN_READER),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn writer<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/Class;")?;
    let parameters = virtual_call(Builtin::Method, "getParameterTypes", PARAMETERS, linker)?;
    let assignable = virtual_call(Builtin::Class, "isAssignableFrom", ASSIGNABLE, linker)?;
    let class_name = virtual_call(Builtin::Class, "getName", GET_STRING, linker)?;
    let compare = virtual_call(
        Builtin::String,
        "compareTo",
        "(Ljava/lang/String;)I",
        linker,
    )?;
    let owner = virtual_call(Builtin::Method, "getDeclaringClass", GET_CLASS, linker)?;
    code.extend([
        W::RefNull(NULL_REF),
        W::LocalSet(WRITER),
        W::RefNull(NULL_REF),
        W::LocalSet(WRITE_TYPE),
    ]);
    group_loop(1, linker, code)?;
    code.extend([
        W::LocalGet(METHOD),
        W::Call(parameters),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalSet(TYPE),
        W::LocalGet(READ_TYPE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(READ_TYPE),
        W::LocalGet(TYPE),
        W::Call(assignable),
        W::I32Eqz,
        W::BrIf(1),
        W::End,
        W::LocalGet(WRITER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(WRITE_TYPE),
        W::LocalGet(TYPE),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(WRITER),
        W::Call(owner),
        W::LocalGet(METHOD),
        W::Call(owner),
        W::Call(assignable),
        W::I32Eqz,
        W::BrIf(2),
        W::Else,
        W::LocalGet(WRITE_TYPE),
        W::LocalGet(TYPE),
        W::Call(assignable),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TYPE),
        W::LocalGet(WRITE_TYPE),
        W::Call(assignable),
        W::BrIf(3),
        W::LocalGet(TYPE),
        W::Call(class_name),
        W::LocalGet(WRITE_TYPE),
        W::Call(class_name),
        W::Call(compare),
        W::I32Const(0),
        W::I32GtS,
        W::BrIf(3),
        W::End,
        W::End,
        W::End,
        W::LocalGet(METHOD),
        W::LocalSet(WRITER),
        W::LocalGet(TYPE),
        W::LocalSet(WRITE_TYPE),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn bound<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/Class;")?;
    let listener = linker
        .classes
        .load_builtin(Builtin::Beans(PropertyChangeListener));
    let listener = linker.class_mirror(listener).1;
    let find = call(class, INTROSPECTOR, "findMethod", lookup::FIND, linker)?;
    let flags = virtual_call(Builtin::Method, "getModifiers", "()I", linker)?;
    let result = virtual_call(Builtin::Method, "getReturnType", GET_CLASS, linker)?;
    let owner = virtual_call(Builtin::Method, "getDeclaringClass", GET_CLASS, linker)?;
    let void = linker.primitive_mirror(Primitive::Void).1;
    for name in ["addPropertyChangeListener", "removePropertyChangeListener"] {
        code.extend([
            W::LocalGet(0),
            W::Call(word(name, linker)),
            W::I32Const(1),
            W::Call(listener),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 1,
            },
            W::Call(find),
            W::LocalTee(METHOD),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
            W::LocalGet(METHOD),
            W::Call(flags),
            W::I32Const(i32::from(STATIC)),
            W::I32And,
            W::I32Eqz,
            W::LocalGet(METHOD),
            W::Call(result),
            W::Call(void),
            W::RefEq,
            W::I32And,
            W::LocalGet(METHOD),
            W::Call(owner),
            W::LocalSet(SCRATCH),
        ]);
        included(linker, code)?;
        code.extend([W::I32And, W::End]);
    }
    code.extend([W::I32And, W::LocalSet(BOUND)]);
    Ok(())
}

fn publish<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let class = linker.builtin_instance(PROPERTY);
    let ctor = linker
        .construct(
            OBJECT,
            &reference(PROPERTY, "<init>", property::METHOD_CTOR),
            class,
            class,
        )?
        .expect("PropertyDescriptor constructor");
    let owner = virtual_call(Builtin::Method, "getDeclaringClass", GET_CLASS, linker)?;
    let object = linker.class_mirror(OBJECT).1;
    let mut bound = vec![
        W::LocalGet(BOUND),
        W::LocalGet(READER),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ];
    bound.extend([
        W::I32Const(1),
        W::Else,
        W::LocalGet(READER),
        W::Call(owner),
        W::Call(object),
        W::RefEq,
        W::I32Eqz,
        W::End,
        W::I32And,
    ]);
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(DESCRIPTOR),
        W::LocalGet(KEY),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::Call(ctor),
    ]);
    for (field, value) in [
        (property::READ, vec![W::LocalGet(READER)]),
        (property::WRITE, vec![W::LocalGet(WRITER)]),
        (
            property::TYPE,
            vec![
                W::LocalGet(READ_TYPE),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(WRITE_TYPE),
                W::Else,
                W::LocalGet(READ_TYPE),
                W::End,
            ],
        ),
        (property::BOUND, bound),
    ] {
        code.extend([W::LocalGet(DESCRIPTOR), cast(class)]);
        code.extend(value);
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: field,
        });
    }
    code.extend([W::LocalGet(DESCRIPTOR), cast(class)]);
    declares(Builtin::Beans(PropertyVetoException), linker, code)?;
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: property::CONSTRAINED,
    });
    for accessor in [READER, WRITER] {
        property::set_transient(DESCRIPTOR, accessor, SCRATCH, linker, code)?;
    }
    annotations::property(linker, code)
}

fn declares<R: Read + Seek>(
    exception: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/Class;")?;
    let exception_types = virtual_call(Builtin::Method, "getExceptionTypes", PARAMETERS, linker)?;
    let exception = linker.classes.load_builtin(exception);
    let mirror = linker.class_mirror(exception).1;
    code.extend([
        W::LocalGet(WRITER),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(WRITER),
        W::Call(exception_types),
        W::LocalTee(SCRATCH),
        cast(array),
        W::ArrayLen,
        W::LocalSet(COUNT),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Result(ValType::I32)),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(SCRATCH),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::Call(mirror),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Br(3),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
