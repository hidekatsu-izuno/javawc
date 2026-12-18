//! Open MBean types. Simple types keep the Java binary name rather
//! than a Class mirror so unused value classes need not be linked.
mod array;
mod composite;
mod data;
mod info;
pub(in crate::wasm::bytecode) mod handler;
mod table;
mod tabular;
pub(in crate::wasm::bytecode) mod wire;
use crate::{
    java::classfile::{ABSTRACT, FINAL, MethodRef, PROTECTED, PUBLIC},
    wasm::bytecode::{
        concat::word,
        documents::{cast, field, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
};
use anyhow::{Context, Result};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    OpenType,
    SimpleType,
    CompositeData,
    CompositeDataSupport,
    CompositeDataView,
    CompositeHandler,
    CompositeType,
    TabularData,
    TabularDataSupport,
    TabularType,
    ArrayType,
    OpenMBeanInfo,
    OpenMBeanInfoSupport,
    OpenMBeanAttributeInfo,
    OpenMBeanAttributeInfoSupport,
    OpenMBeanParameterInfo,
    OpenMBeanParameterInfoSupport,
    OpenMBeanConstructorInfo,
    OpenMBeanOperationInfo,
    OpenMBeanConstructorInfoSupport,
    OpenMBeanOperationInfoSupport,
    OpenDataException,
    InvalidKeyException,
    InvalidOpenTypeException,
    KeyAlreadyExistsException,
}
use Class::*;
const fn builtin(k: Class) -> Builtin {
    super::builtin(super::Class::Open(k))
}
const TEXT: &str = "()Ljava/lang/String;";
const TEST: &str = "(Ljava/lang/Object;)Z";
const INIT: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
const CLASS: u32 = 0;
const NAME: u32 = 1;
const DESCRIPTION: u32 = 2;
const ARRAY: u32 = 3;
const DISPLAY: u32 = 4;

impl Class {
    pub(in crate::wasm::bytecode) const ALL: &'static [Self] = &[
        OpenType,
        SimpleType,
        CompositeData,
        CompositeDataSupport,
        CompositeDataView,
        CompositeHandler,
        CompositeType,
        TabularData,
        TabularDataSupport,
        TabularType,
        ArrayType,
        OpenMBeanInfo,
        OpenMBeanInfoSupport,
        OpenMBeanAttributeInfo,
        OpenMBeanAttributeInfoSupport,
        OpenMBeanParameterInfo,
        OpenMBeanParameterInfoSupport,
        OpenMBeanConstructorInfo,
        OpenMBeanOperationInfo,
        OpenMBeanConstructorInfoSupport,
        OpenMBeanOperationInfoSupport,
        OpenDataException,
        InvalidKeyException,
        InvalidOpenTypeException,
        KeyAlreadyExistsException,
    ];
    pub(in crate::wasm::bytecode) fn name(self) -> &'static str {
        match self {
            OpenType => "javax/management/openmbean/OpenType",
            CompositeDataSupport => "javax/management/openmbean/CompositeDataSupport",
            CompositeData => "javax/management/openmbean/CompositeData",
            CompositeHandler => "javax/management/openmbean/CompositeDataInvocationHandler",
            CompositeDataView => "javax/management/openmbean/CompositeDataView",
            OpenMBeanInfoSupport => "javax/management/openmbean/OpenMBeanInfoSupport",
            OpenMBeanInfo => "javax/management/openmbean/OpenMBeanInfo",
            OpenMBeanAttributeInfoSupport => {
                "javax/management/openmbean/OpenMBeanAttributeInfoSupport"
            }
            OpenMBeanAttributeInfo => "javax/management/openmbean/OpenMBeanAttributeInfo",
            OpenMBeanParameterInfoSupport => {
                "javax/management/openmbean/OpenMBeanParameterInfoSupport"
            }
            OpenMBeanParameterInfo => "javax/management/openmbean/OpenMBeanParameterInfo",
            OpenMBeanConstructorInfo => "javax/management/openmbean/OpenMBeanConstructorInfo",
            OpenMBeanOperationInfo => "javax/management/openmbean/OpenMBeanOperationInfo",
            OpenMBeanConstructorInfoSupport => {
                "javax/management/openmbean/OpenMBeanConstructorInfoSupport"
            }
            OpenMBeanOperationInfoSupport => {
                "javax/management/openmbean/OpenMBeanOperationInfoSupport"
            }
            ArrayType => "javax/management/openmbean/ArrayType",
            TabularType => "javax/management/openmbean/TabularType",
            TabularData => "javax/management/openmbean/TabularData",
            TabularDataSupport => "javax/management/openmbean/TabularDataSupport",
            CompositeType => "javax/management/openmbean/CompositeType",
            SimpleType => "javax/management/openmbean/SimpleType",
            OpenDataException => "javax/management/openmbean/OpenDataException",
            InvalidKeyException => "javax/management/openmbean/InvalidKeyException",
            InvalidOpenTypeException => "javax/management/openmbean/InvalidOpenTypeException",
            KeyAlreadyExistsException => "javax/management/openmbean/KeyAlreadyExistsException",
        }
    }
    pub(in crate::wasm::bytecode) fn parent(self) -> Builtin {
        match self {
            OpenMBeanAttributeInfoSupport => super::builtin(super::Class::AttributeInfo),
            OpenMBeanParameterInfoSupport => super::builtin(super::Class::ParameterInfo),
            OpenMBeanInfoSupport => super::builtin(super::Class::Info),
            OpenMBeanConstructorInfoSupport => super::builtin(super::Class::ConstructorInfo),
            OpenMBeanOperationInfoSupport => super::builtin(super::Class::OperationInfo),
            OpenMBeanInfo
            | OpenMBeanAttributeInfo
            | OpenMBeanParameterInfo
            | OpenMBeanConstructorInfo
            | OpenMBeanOperationInfo
            | OpenType
            | TabularData
            | TabularDataSupport
            | CompositeData
            | CompositeDataView
            | CompositeHandler | CompositeDataSupport => Builtin::Object,
            SimpleType | CompositeType | TabularType | ArrayType => builtin(OpenType),
            OpenDataException => super::builtin(super::Class::Exception),
            _ => Builtin::IllegalArgumentException,
        }
    }
    pub(in crate::wasm::bytecode) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                OpenType => ABSTRACT,
                OpenMBeanInfo
                | OpenMBeanAttributeInfo
                | OpenMBeanParameterInfo
                | OpenMBeanConstructorInfo
                | OpenMBeanOperationInfo
                | CompositeData
                | CompositeDataView
                | TabularData => ABSTRACT | crate::java::classfile::INTERFACE,
                SimpleType => FINAL,
                _ => 0,
            }
    }
    pub(in crate::wasm::bytecode) fn interfaces(self) -> &'static [Builtin] {
        if self == OpenMBeanAttributeInfoSupport {
            const { &[builtin(OpenMBeanAttributeInfo)] }
        } else if self == OpenMBeanParameterInfoSupport {
            const { &[builtin(OpenMBeanParameterInfo)] }
        } else if self == OpenMBeanInfoSupport {
            const { &[builtin(OpenMBeanInfo)] }
        } else if self == OpenMBeanAttributeInfo {
            const { &[builtin(OpenMBeanParameterInfo)] }
        } else if self == OpenMBeanConstructorInfoSupport {
            const { &[builtin(OpenMBeanConstructorInfo)] }
        } else if self == OpenMBeanOperationInfoSupport {
            const { &[builtin(OpenMBeanOperationInfo)] }
        } else if self == TabularDataSupport {
            const {
                &[
                    builtin(TabularData),
                    Builtin::Collections(crate::wasm::bytecode::collections::Class::Map),
                    Builtin::Cloneable,
                    Builtin::Serializable,
                ]
            }
        } else if self == CompositeHandler {
            &[Builtin::Sam(crate::wasm::bytecode::sam::INVOCATION_HANDLER)]
        } else if self == CompositeDataSupport {
            const { &[builtin(CompositeData), Builtin::Serializable] }
        } else if self == OpenType {
            &[Builtin::Serializable]
        } else {
            &[]
        }
    }
    pub(in crate::wasm::bytecode) fn fields(self) -> &'static [ValType] {
        match self {
            OpenType => &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
            OpenMBeanAttributeInfoSupport | OpenMBeanParameterInfoSupport => &[PAYLOAD; 5],
            CompositeHandler | SimpleType | OpenMBeanOperationInfoSupport => &[PAYLOAD],
            ArrayType => &[ValType::I32, PAYLOAD, ValType::I32],
            CompositeType | TabularDataSupport => &[PAYLOAD; 3],
            CompositeDataSupport | TabularType => &[PAYLOAD; 2],
            _ => &[],
        }
    }
}

macro_rules! simple_types {
 ($($field:literal => $name:literal),+ $(,)?) => {
 pub(in crate::wasm::bytecode) fn constants()->&'static [&'static str]{&[$($field),+]}
 const TYPES:&[&str]=&[$($name),+];
 };
}
simple_types! {
 "VOID"=>"java.lang.Void","BOOLEAN"=>"java.lang.Boolean","CHARACTER"=>"java.lang.Character",
 "BYTE"=>"java.lang.Byte","SHORT"=>"java.lang.Short","INTEGER"=>"java.lang.Integer",
 "LONG"=>"java.lang.Long","FLOAT"=>"java.lang.Float","DOUBLE"=>"java.lang.Double",
 "STRING"=>"java.lang.String","BIGDECIMAL"=>"java.math.BigDecimal","BIGINTEGER"=>"java.math.BigInteger",
 "DATE"=>"java.util.Date","OBJECTNAME"=>"javax.management.ObjectName",
}
fn allowed_names() -> impl Iterator<Item = &'static str> {
    TYPES.iter().copied().chain([
        "javax.management.openmbean.CompositeData",
        "javax.management.openmbean.TabularData",
    ])
}

// The legacy array is mutable and cannot back the unmodifiable list.
pub(in crate::wasm::bytecode) fn allowed_constant<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for ty in allowed_names() {
        c.push(W::Call(word(ty, l)));
    }
    c.push(W::ArrayNewFixed {
        array_type_index: l.classes.load("[Ljava/lang/String;")?,
        array_size: allowed_names().count() as u32,
    });
    if name == "ALLOWED_CLASSNAMES_LIST" {
        for (owner, method, descriptor) in [
            (
                "java/util/Arrays",
                "asList",
                "([Ljava/lang/Object;)Ljava/util/List;",
            ),
            (
                "java/util/Collections",
                "unmodifiableList",
                "(Ljava/util/List;)Ljava/util/List;",
            ),
        ] {
            c.push(W::Call(l.call(
                class,
                &MethodRef {
                    class: owner.into(),
                    name: method.into(),
                    descriptor: descriptor.into(),
                },
                false,
            )?));
        }
    }
    Ok(())
}

pub(in crate::wasm::bytecode) fn constant<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let ty = TYPES[constants()
        .iter()
        .position(|&key| key == name)
        .context("unknown JMX simple type")?];
    let literal = word(ty, l);
    let text = format!("javax.management.openmbean.SimpleType(name={ty})");
    c.extend([
        W::Call(literal),
        W::Call(literal),
        W::Call(literal),
        W::I32Const(0),
        W::Call(word(&text, l)),
        W::StructNew(l.builtin_instance(builtin(SimpleType))),
    ]);
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Handler(bool),
    Exception(bool),
    Get(u32),
    Abstract,
    Value,
    Equal,
    Hash,
    Resolve,
    ArrayWire(bool),
    Composite(composite::Op),
    Array(array::Op),
    Info(info::Op),
    Data(data::Op),
    Tabular(tabular::Op),
    Table(table::Op),
    Assign(bool),
}
impl Method {
    runtime_methods! {
    class,name,descriptor=>Self;
    (ArrayType,"<init>","(ILjavax/management/openmbean/OpenType;)V")=>Self::Array(array::Op::Init(false)),
    (ArrayType,"<init>","(Ljavax/management/openmbean/SimpleType;Z)V")=>Self::Array(array::Op::Init(true)),
    (ArrayType,"getArrayType","(Ljavax/management/openmbean/OpenType;)Ljavax/management/openmbean/ArrayType;")=>Self::Array(array::Op::Factory(false)),
    (ArrayType,"getPrimitiveArrayType","(Ljava/lang/Class;)Ljavax/management/openmbean/ArrayType;")=>Self::Array(array::Op::Factory(true)),
    (ArrayType,"getDimension","()I")=>Self::Get(4),
    (ArrayType,"getElementOpenType","()Ljavax/management/openmbean/OpenType;")=>Self::Get(5),
    (ArrayType,"isPrimitiveArray","()Z")=>Self::Get(6),
    (ArrayType,"isValue",TEST)=>Self::Array(array::Op::Value),
    (ArrayType,"isAssignableFrom","(Ljavax/management/openmbean/OpenType;)Z")=>Self::Array(array::Op::Assign),
    (ArrayType,"equals",TEST)=>Self::Array(array::Op::Equal),
    (ArrayType,"hashCode","()I")=>Self::Array(array::Op::Hash),
    (ArrayType,"toString",TEXT)=>Self::Array(array::Op::Text),
    (TabularType,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/CompositeType;[Ljava/lang/String;)V")=>Self::Tabular(tabular::Op::Init),
    (TabularType,"getRowType","()Ljavax/management/openmbean/CompositeType;")=>Self::Get(4),
    (TabularType,"getIndexNames","()Ljava/util/List;")=>Self::Get(5),
    (TabularType,"isAssignableFrom","(Ljavax/management/openmbean/OpenType;)Z")=>Self::Tabular(tabular::Op::Assign),
    (TabularType,"isValue",TEST)=>Self::Tabular(tabular::Op::Value),
    (TabularType,"equals",TEST)=>Self::Tabular(tabular::Op::Equal),
    (TabularType,"hashCode","()I")=>Self::Tabular(tabular::Op::Hash),
    (TabularType,"toString",TEXT)=>Self::Tabular(tabular::Op::Text),
    (CompositeDataSupport,"<init>","(Ljavax/management/openmbean/CompositeType;[Ljava/lang/String;[Ljava/lang/Object;)V")=>Self::Data(data::Op::Init(false)),
    (CompositeDataSupport,"<init>","(Ljavax/management/openmbean/CompositeType;Ljava/util/Map;)V")=>Self::Data(data::Op::Init(true)),
    (CompositeDataSupport,"getCompositeType","()Ljavax/management/openmbean/CompositeType;")=>Self::Get(0),
    (CompositeDataSupport,"get","(Ljava/lang/String;)Ljava/lang/Object;")=>Self::Data(data::Op::Get),
    (CompositeDataSupport,"getAll","([Ljava/lang/String;)[Ljava/lang/Object;")=>Self::Data(data::Op::All),
    (CompositeDataSupport,"containsKey","(Ljava/lang/String;)Z")=>Self::Data(data::Op::Contains),
    (CompositeDataSupport,"containsValue",TEST)=>Self::Data(data::Op::Value),
    (CompositeDataSupport,"values","()Ljava/util/Collection;")=>Self::Data(data::Op::Values),
    (CompositeDataSupport,"equals",TEST)=>Self::Data(data::Op::Equal),
    (CompositeDataSupport,"hashCode","()I")=>Self::Data(data::Op::Hash),
    (CompositeDataSupport,"toString",TEXT)=>Self::Data(data::Op::Text),
    (CompositeHandler,"<init>","(Ljavax/management/openmbean/CompositeData;)V")=>Self::Handler(false),
    (CompositeHandler,"getCompositeData","()Ljavax/management/openmbean/CompositeData;")=>Self::Get(0),
    (CompositeHandler,"invoke","(Ljava/lang/Object;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;")=>Self::Handler(true),
    (CompositeDataView,"toCompositeData","(Ljavax/management/openmbean/CompositeType;)Ljavax/management/openmbean/CompositeData;")=>Self::Abstract,
    (CompositeData,"getCompositeType","()Ljavax/management/openmbean/CompositeType;")=>Self::Abstract,
    (CompositeData,"get","(Ljava/lang/String;)Ljava/lang/Object;")=>Self::Abstract,
    (CompositeData,"getAll","([Ljava/lang/String;)[Ljava/lang/Object;")=>Self::Abstract,
    (CompositeData,"containsKey","(Ljava/lang/String;)Z")=>Self::Abstract,
    (CompositeData,"containsValue"|"equals",TEST)=>Self::Abstract,
    (CompositeData,"values","()Ljava/util/Collection;")=>Self::Abstract,
    (CompositeData,"hashCode","()I")=>Self::Abstract,
    (CompositeData,"toString",TEXT)=>Self::Abstract,
    (CompositeType,"<init>","(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;[Ljava/lang/String;[Ljavax/management/openmbean/OpenType;)V")=>Self::Composite(composite::Op::Init),
    (CompositeType,"containsKey","(Ljava/lang/String;)Z")=>Self::Composite(composite::Op::Contains),
    (CompositeType,"getType","(Ljava/lang/String;)Ljavax/management/openmbean/OpenType;")=>Self::Composite(composite::Op::Type),
    (CompositeType,"getDescription","(Ljava/lang/String;)Ljava/lang/String;")=>Self::Composite(composite::Op::Description),
    (CompositeType,"keySet","()Ljava/util/Set;")=>Self::Get(6),
    (CompositeType,"isValue",TEST)=>Self::Composite(composite::Op::Value),
    (CompositeType,"equals",TEST)=>Self::Composite(composite::Op::Equal),
    (CompositeType,"hashCode","()I")=>Self::Composite(composite::Op::Hash),
    (CompositeType,"toString",TEXT)=>Self::Composite(composite::Op::Text),
    (OpenType|CompositeType,"isAssignableFrom","(Ljavax/management/openmbean/OpenType;)Z")=>Self::Assign(class==CompositeType),
    (OpenType,"<init>",INIT)=>Self::Init,
    (OpenType,"getClassName",TEXT)=>Self::Get(CLASS),
    (OpenType,"getTypeName",TEXT)=>Self::Get(NAME),
    (OpenType,"getDescription",TEXT)=>Self::Get(DESCRIPTION),
    (OpenType,"isArray","()Z")=>Self::Get(ARRAY),
    (OpenType,"isValue"|"equals",TEST)=>Self::Abstract,
    (OpenType,"hashCode","()I")=>Self::Abstract,
    (OpenType,"toString",TEXT)=>Self::Abstract,
    (SimpleType,"isValue",TEST)=>Self::Value,
    (SimpleType,"equals",TEST)=>Self::Equal,
    (SimpleType,"hashCode","()I")=>Self::Hash,
    (SimpleType,"toString",TEXT)=>Self::Get(DISPLAY),
    (ArrayType,"writeReplace"|"readResolve","()Ljava/lang/Object;")=>Self::ArrayWire(name=="writeReplace"),
    (SimpleType,"readResolve","()Ljava/lang/Object;")=>Self::Resolve,
    (OpenDataException|InvalidKeyException|InvalidOpenTypeException|KeyAlreadyExistsException,"<init>","()V"|"(Ljava/lang/String;)V")=>Self::Exception(descriptor!="()V"),
    }
    pub(in crate::wasm::bytecode) fn find(
        class: Class,
        name: &str,
        descriptor: &str,
    ) -> Option<Self> {
        if matches!(class, TabularData | TabularDataSupport) {
            return table::Op::operation(class, name, descriptor).map(|op| {
                if class == TabularData {
                    Self::Abstract
                } else {
                    Self::Table(op)
                }
            });
        }
        Self::operation(class, name, descriptor).or_else(|| {
            info::Op::operation(class, name, descriptor).map(|op| {
                if matches!(op, info::Op::Abstract) {
                    Self::Abstract
                } else {
                    Self::Info(op)
                }
            })
        })
    }
    pub(in crate::wasm::bytecode) fn signatures(
        class: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(table::Op::operation_signatures(class))
            .chain(info::Op::operation_signatures(class))
    }
    pub(in crate::wasm::bytecode) fn flags(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::ArrayWire(_) | Self::Info(info::Op::Resolve(_)) => {
                crate::java::classfile::PRIVATE
            }
            Self::Info(info::Op::Convert) => {
                crate::java::classfile::PRIVATE | crate::java::classfile::STATIC
            }
            Self::Assign(_)
            | Self::Tabular(tabular::Op::Assign)
            | Self::Array(array::Op::Assign) => 0,
            Self::Array(array::Op::Factory(_)) => PUBLIC | crate::java::classfile::STATIC,
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Handler(false) => handler::init(class, l, c),
            Self::Handler(true) => return handler::invoke(class, l, c),
            Self::Abstract => c.push(W::Unreachable),
            Self::Init => return initialize(class, l, c),
            Self::ArrayWire(write) => return array::wire(write, class, l, c),
            Self::Tabular(op) => return tabular::emit(op, class, l, c),
            Self::Table(op) => return table::emit(op, class, l, c),
            Self::Array(op) => return array::emit(op, class, l, c),
            Self::Info(op) => return info::emit(op, class, l, c),
            Self::Data(op) => return data::emit(op, class, l, c),
            Self::Composite(op) => return composite::emit(op, class, l, c),
            Self::Assign(true) => return composite::emit(composite::Op::Assign, class, l, c),
            Self::Assign(false) => c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(builtin(OpenType), "equals", TEST, l)?),
            ]),
            Self::Exception(message) => {
                let parent = l
                    .classes
                    .parent(class)
                    .context("open data exception parent")?;
                let reference = MethodRef {
                    class: l.classes.name(parent).into(),
                    name: "<init>".into(),
                    descriptor: if message {
                        "(Ljava/lang/String;)V"
                    } else {
                        "()V"
                    }
                    .into(),
                };
                let init = l
                    .construct(class, &reference, parent, class)?
                    .context("open data exception constructor")?;
                c.push(W::LocalGet(0));
                if message {
                    c.push(W::LocalGet(1));
                }
                c.push(W::Call(init));
            }
            Self::Get(index) => field(class, index, 0, c),
            Self::Resolve => {
                // readResolve must return the canonical object even when the
                // stream has allocated a distinct receiver.
                for (&name, &ty) in constants().iter().zip(TYPES) {
                    let slot = l.object_constant(builtin(SimpleType), name);
                    c.push(W::Call(word(ty, l)));
                    field(class, CLASS, 0, c);
                    c.extend([
                        W::Call(l.string_equals()),
                        W::If(BlockType::Empty),
                        W::Call(l.initialize(slot.owner)),
                        W::GlobalGet(slot.index),
                        W::Return,
                        W::End,
                    ]);
                }
                c.push(W::Call(word(
                    "Invalid SimpleType: javax.management.openmbean.SimpleType(name=",
                    l,
                )));
                field(class, NAME, 0, c);
                c.extend([
                    W::Call(word(")", l)),
                    W::Call(l.concatenate_strings(3)),
                    W::LocalSet(1),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::IoException(exceptions::io::Class::InvalidObject)),
                    W::LocalGet(1),
                    c,
                );
                return Ok(vec![PAYLOAD]);
            }
            Self::Hash => {
                field(class, CLASS, 0, c);
                c.push(W::Call(virtual_call(
                    Builtin::String,
                    "hashCode",
                    "()I",
                    l,
                )?));
            }
            Self::Equal | Self::Value => {
                let equal = matches!(self, Self::Equal);
                c.push(W::LocalGet(1));
                if equal {
                    l.type_test(class, c);
                } else {
                    c.extend([W::RefIsNull, W::I32Eqz]);
                }
                c.push(W::If(BlockType::Result(ValType::I32)));
                field(class, CLASS, 0, c);
                if equal {
                    field(class, CLASS, 1, c);
                } else {
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Object,
                            "getClass",
                            "()Ljava/lang/Class;",
                            l,
                        )?),
                        W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
                    ]);
                }
                c.extend([W::Call(l.string_equals()), W::Else, W::I32Const(0), W::End]);
            }
        }
        Ok(vec![])
    }
}

fn invalid<R: Read + Seek>(suffix: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::Call(word("Argument className=\"", l)),
        W::LocalGet(1),
        W::Call(word(suffix, l)),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(1),
    ]);
    exceptions::throw_new_with_message(l.exception(builtin(OpenDataException)), W::LocalGet(1), c);
}

fn initialize<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const DIM: u32 = 4;
    const COMPONENT: u32 = 5;
    // getClassName is not final, but OpenType rejects an application
    // override during construction. Include inherited overrides as well.
    for owner in 0..l.classes.count() {
        if owner != class
            && l.classes.is_subclass(owner, class)
            && l.classes.file(owner).is_some_and(|file| {
                file.methods.iter().any(|m| {
                    m.name == "getClassName" && m.descriptor == TEXT && m.access & PUBLIC != 0
                })
            })
        {
            c.push(W::LocalGet(0));
            l.type_test(owner, c);
            c.push(W::If(BlockType::Empty));
            exceptions::throw_new_with_message(
                l.exception(Builtin::SecurityException),
                W::Call(word("Cannot override getClassName()", l)),
                c,
            );
            c.push(W::End);
        }
    }
    let trim = virtual_call(Builtin::String, "trim", TEXT, l)?;
    let length = virtual_call(Builtin::String, "length", "()I", l)?;
    for (index, local, label) in [
        (NAME, 2, "typeName"),
        (DESCRIPTION, 3, "description"),
        (CLASS, 1, "className"),
    ] {
        c.extend([
            W::LocalGet(local),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(local),
            W::Call(trim),
            W::LocalTee(local),
            W::Call(length),
            W::I32Eqz,
            W::End,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalArgumentException),
            W::Call(word(
                &format!("Argument {label} cannot be null or empty"),
                l,
            )),
            c,
        );
        c.extend([
            W::End,
            W::LocalGet(0),
            cast(class),
            W::LocalGet(local),
            W::StructSet {
                struct_type_index: class,
                field_index: index,
            },
        ]);
    }
    let prefix = virtual_call(Builtin::String, "startsWith", "(Ljava/lang/String;I)Z", l)?;
    let substring = virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?;
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::Call(word("[", l)),
        W::LocalGet(DIM),
        W::Call(prefix),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(DIM),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(DIM),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
        W::LocalSet(COMPONENT),
        W::LocalGet(DIM),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: class,
            field_index: ARRAY,
        },
        W::LocalGet(1),
        W::Call(word("L", l)),
        W::LocalGet(DIM),
        W::Call(prefix),
        W::LocalGet(1),
        W::Call(word(";", l)),
        W::Call(virtual_call(
            Builtin::String,
            "endsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(DIM),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(1),
        W::Call(length),
        W::I32Const(1),
        W::I32Sub,
        W::Call(substring),
        W::LocalSet(COMPONENT),
        W::Else,
        W::LocalGet(1),
        W::Call(length),
        W::I32Const(1),
        W::I32Sub,
        W::LocalGet(DIM),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    invalid("\" is not a valid class name", l, c);
    c.extend([
        W::End,
        W::Call(word("ZCBSIJFD", l)),
        W::LocalGet(1),
        W::LocalGet(DIM),
        W::Call(virtual_call(Builtin::String, "charAt", "(I)C", l)?),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::End,
        W::End,
    ]);
    for name in allowed_names() {
        c.extend([
            W::LocalGet(COMPONENT),
            W::Call(word(name, l)),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    invalid(
        "\" is not one of the allowed Java class names for open data.",
        l,
        c,
    );
    Ok(vec![ValType::I32, PAYLOAD])
}
