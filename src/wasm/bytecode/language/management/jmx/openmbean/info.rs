//! Open MBean feature metadata shares the standard MBeanFeatureInfo layout.
use super::super::{Class as Jmx, IMMUTABLE_DESCRIPTOR, builtin as jmx};
use super::*;
use crate::wasm::bytecode::{collections, instant::static_call, link::NULL_REF, streams};
mod bean;
mod constraints;
mod init;
const OPEN: &str = "()Ljavax/management/openmbean/OpenType;";
const SIG: &str = "()[Ljavax/management/MBeanParameterInfo;";
const DESCRIPTOR: &str = "()Ljavax/management/Descriptor;";
const RETURN: u32 = 6;
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);
const NULL: W<'static> = W::RefNull(NULL_REF);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract,
    Convert,
    Resolve(Class),
    Bean(bean::Op),
    Constraints(bool, constraints::Action),
    Init(bool, bool),
    Return,
    Equal(bool),
    Hash(bool),
    Text(bool),
}
impl Op {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport|OpenMBeanOperationInfoSupport,"readResolve","()Ljava/lang/Object;")=>Self::Resolve(class),
    (OpenMBeanAttributeInfoSupport,"convertFromStrings","(Ljava/lang/Object;Ljavax/management/openmbean/OpenType;)Ljava/lang/Object;")=>Self::Convert,
    (OpenMBeanParameterInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/OpenType;)V")=>Self::Constraints(false,constraints::Action::Init(constraints::Form::Plain)),
    (OpenMBeanParameterInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/OpenType;Ljavax/management/Descriptor;)V")=>Self::Constraints(false,constraints::Action::Init(constraints::Form::Descriptor)),
    (OpenMBeanParameterInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/OpenType;Ljava/lang/Object;)V")=>Self::Constraints(false,constraints::Action::Init(constraints::Form::Default)),
    (OpenMBeanParameterInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/OpenType;Ljava/lang/Object;[Ljava/lang/Object;)V")=>Self::Constraints(false,constraints::Action::Init(constraints::Form::Legal)),
    (OpenMBeanParameterInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/OpenType;Ljava/lang/Object;Ljava/lang/Comparable;Ljava/lang/Comparable;)V")=>Self::Constraints(false,constraints::Action::Init(constraints::Form::Range)),
    (OpenMBeanAttributeInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/OpenType;ZZZ)V")=>Self::Constraints(true,constraints::Action::Init(constraints::Form::Plain)),
    (OpenMBeanAttributeInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/OpenType;ZZZLjavax/management/Descriptor;)V")=>Self::Constraints(true,constraints::Action::Init(constraints::Form::Descriptor)),
    (OpenMBeanAttributeInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/OpenType;ZZZLjava/lang/Object;)V")=>Self::Constraints(true,constraints::Action::Init(constraints::Form::Default)),
    (OpenMBeanAttributeInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/OpenType;ZZZLjava/lang/Object;[Ljava/lang/Object;)V")=>Self::Constraints(true,constraints::Action::Init(constraints::Form::Legal)),
    (OpenMBeanAttributeInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/OpenType;ZZZLjava/lang/Object;Ljava/lang/Comparable;Ljava/lang/Comparable;)V")=>Self::Constraints(true,constraints::Action::Init(constraints::Form::Range)),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"getOpenType","()Ljavax/management/openmbean/OpenType;")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Get(0,false)),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"getDefaultValue","()Ljava/lang/Object;")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Get(1,false)),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"hasDefaultValue","()Z")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Get(1,true)),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"getLegalValues","()Ljava/util/Set;")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Get(2,false)),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"hasLegalValues","()Z")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Get(2,true)),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"getMinValue","()Ljava/lang/Comparable;")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Get(3,false)),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"hasMinValue","()Z")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Get(3,true)),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"getMaxValue","()Ljava/lang/Comparable;")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Get(4,false)),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"hasMaxValue","()Z")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Get(4,true)),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"isValue","(Ljava/lang/Object;)Z")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Value),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"equals","(Ljava/lang/Object;)Z")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Equal),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"hashCode","()I")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Hash),
    (OpenMBeanAttributeInfoSupport|OpenMBeanParameterInfoSupport,"toString","()Ljava/lang/String;")=>Self::Constraints(class==OpenMBeanAttributeInfoSupport,constraints::Action::Text),
    (OpenMBeanInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/openmbean/OpenMBeanAttributeInfo;[Ljavax/management/openmbean/OpenMBeanConstructorInfo;[Ljavax/management/openmbean/OpenMBeanOperationInfo;[Ljavax/management/MBeanNotificationInfo;)V"|"(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/openmbean/OpenMBeanAttributeInfo;[Ljavax/management/openmbean/OpenMBeanConstructorInfo;[Ljavax/management/openmbean/OpenMBeanOperationInfo;[Ljavax/management/MBeanNotificationInfo;Ljavax/management/Descriptor;)V")=>Self::Bean(bean::Op::Init(descriptor.ends_with("Descriptor;)V"))),
    (OpenMBeanInfoSupport,"equals",TEST)=>Self::Bean(bean::Op::Equal),
    (OpenMBeanInfoSupport,"hashCode","()I")=>Self::Bean(bean::Op::Hash),
    (OpenMBeanInfoSupport,"toString",TEXT)=>Self::Bean(bean::Op::Text),
    (OpenMBeanInfo,"getClassName"|"getDescription",TEXT)=>Self::Abstract,
    (OpenMBeanInfo,"getAttributes","()[Ljavax/management/MBeanAttributeInfo;")=>Self::Abstract,
    (OpenMBeanInfo,"getOperations","()[Ljavax/management/MBeanOperationInfo;")=>Self::Abstract,
    (OpenMBeanInfo,"getConstructors","()[Ljavax/management/MBeanConstructorInfo;")=>Self::Abstract,
    (OpenMBeanInfo,"getNotifications","()[Ljavax/management/MBeanNotificationInfo;")=>Self::Abstract,
    (OpenMBeanConstructorInfo|OpenMBeanOperationInfo|OpenMBeanParameterInfo,"getName"|"getDescription",TEXT)=>Self::Abstract,
    (OpenMBeanConstructorInfo|OpenMBeanOperationInfo,"getSignature",SIG)=>Self::Abstract,
    (OpenMBeanOperationInfo,"getReturnType",TEXT)=>Self::Abstract,
    (OpenMBeanOperationInfo,"getReturnOpenType",OPEN)=>Self::Abstract,
    (OpenMBeanOperationInfo,"getImpact","()I")=>Self::Abstract,
    (OpenMBeanAttributeInfo,"isReadable"|"isWritable"|"isIs","()Z")=>Self::Abstract,
    (OpenMBeanParameterInfo,"getOpenType",OPEN)=>Self::Abstract,
    (OpenMBeanParameterInfo,"getDefaultValue","()Ljava/lang/Object;")=>Self::Abstract,
    (OpenMBeanParameterInfo,"getMinValue"|"getMaxValue","()Ljava/lang/Comparable;")=>Self::Abstract,
    (OpenMBeanParameterInfo,"getLegalValues","()Ljava/util/Set;")=>Self::Abstract,
    (OpenMBeanParameterInfo,"hasDefaultValue"|"hasLegalValues"|"hasMinValue"|"hasMaxValue","()Z")=>Self::Abstract,
    (OpenMBeanParameterInfo,"isValue",TEST)=>Self::Abstract,
    (OpenMBeanInfo|OpenMBeanAttributeInfo|OpenMBeanParameterInfo|OpenMBeanConstructorInfo|OpenMBeanOperationInfo,"equals",TEST)=>Self::Abstract,
    (OpenMBeanInfo|OpenMBeanAttributeInfo|OpenMBeanParameterInfo|OpenMBeanConstructorInfo|OpenMBeanOperationInfo,"hashCode","()I")=>Self::Abstract,
    (OpenMBeanInfo|OpenMBeanAttributeInfo|OpenMBeanParameterInfo|OpenMBeanConstructorInfo|OpenMBeanOperationInfo,"toString",TEXT)=>Self::Abstract,
    (OpenMBeanConstructorInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/openmbean/OpenMBeanParameterInfo;)V")=>Self::Init(false,false),
    (OpenMBeanConstructorInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/openmbean/OpenMBeanParameterInfo;Ljavax/management/Descriptor;)V")=>Self::Init(false,true),
    (OpenMBeanOperationInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/openmbean/OpenMBeanParameterInfo;Ljavax/management/openmbean/OpenType;I)V")=>Self::Init(true,false),
    (OpenMBeanOperationInfoSupport,"<init>","(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/openmbean/OpenMBeanParameterInfo;Ljavax/management/openmbean/OpenType;ILjavax/management/Descriptor;)V")=>Self::Init(true,true),
    (OpenMBeanOperationInfoSupport,"getReturnOpenType",OPEN)=>Self::Return,
    (OpenMBeanConstructorInfoSupport|OpenMBeanOperationInfoSupport,"equals",TEST)=>Self::Equal(class==OpenMBeanOperationInfoSupport),
    (OpenMBeanConstructorInfoSupport|OpenMBeanOperationInfoSupport,"hashCode","()I")=>Self::Hash(class==OpenMBeanOperationInfoSupport),
    (OpenMBeanConstructorInfoSupport|OpenMBeanOperationInfoSupport,"toString",TEXT)=>Self::Text(class==OpenMBeanOperationInfoSupport),
    }
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let operation = match op {
        Op::Resolve(kind) => {
            // Before JMX 1.3, MBeanFeatureInfo had no serialized descriptor.
            // A populated descriptor may carry application fields. Keep it intact.
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    jmx(Jmx::Feature),
                    "getDescriptor",
                    DESCRIPTOR,
                    l,
                )?),
                W::Call(virtual_call(
                    jmx(Jmx::Descriptor),
                    "getFieldNames",
                    "()[Ljava/lang/String;",
                    l,
                )?),
                cast(l.classes.load("[Ljava/lang/String;")?),
                W::ArrayLen,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Return,
                W::End,
            ]);
            if kind == OpenMBeanOperationInfoSupport {
                return init::resolve_operation(class, l, c);
            }
            return constraints::resolve(kind, class, l, c);
        }
        Op::Convert => return constraints::convert::strings(class, l, c),
        Op::Constraints(attr, op) => return constraints::emit(attr, op, class, l, c),
        Op::Bean(op) => return bean::emit(op, class, l, c),
        Op::Init(operation, desc) => return init::emit(operation, desc, class, l, c),
        Op::Return => {
            field(class, RETURN, 0, c);
            return Ok(vec![]);
        }
        Op::Equal(operation) | Op::Text(operation) | Op::Hash(operation) => operation,
        Op::Abstract => unreachable!(),
    };
    let api = builtin(if operation {
        OpenMBeanOperationInfo
    } else {
        OpenMBeanConstructorInfo
    });
    let name = virtual_call(api, "getName", TEXT, l)?;
    let sig = virtual_call(api, "getSignature", SIG, l)?;
    match op {
        Op::Equal(_) => {
            let id = l.classes.load_builtin(api);
            c.push(W::LocalGet(1));
            l.type_test(id, c);
            composite::reject(c);
            c.extend([
                W::LocalGet(0),
                W::Call(name),
                W::LocalGet(1),
                W::Call(name),
                W::Call(l.string_equals()),
            ]);
            composite::reject(c);
            c.extend([
                W::LocalGet(0),
                W::Call(sig),
                W::LocalGet(1),
                W::Call(sig),
                W::Call(static_call(
                    class,
                    ARRAYS,
                    "equals",
                    "([Ljava/lang/Object;[Ljava/lang/Object;)Z",
                    l,
                )?),
            ]);
            if operation {
                composite::reject(c);
                let ret = virtual_call(api, "getReturnOpenType", OPEN, l)?;
                let impact = virtual_call(api, "getImpact", "()I", l)?;
                c.extend([
                    W::LocalGet(0),
                    W::Call(ret),
                    W::LocalGet(1),
                    W::Call(ret),
                    W::Call(virtual_call(builtin(OpenType), "equals", TEST, l)?),
                ]);
                composite::reject(c);
                c.extend([
                    W::LocalGet(0),
                    W::Call(impact),
                    W::LocalGet(1),
                    W::Call(impact),
                    W::I32Eq,
                ]);
            }
        }
        Op::Hash(_) => {
            c.extend([
                W::LocalGet(0),
                W::Call(name),
                W::Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
                W::LocalGet(0),
                W::Call(sig),
                W::Call(static_call(
                    class,
                    ARRAYS,
                    "hashCode",
                    "([Ljava/lang/Object;)I",
                    l,
                )?),
                W::I32Add,
            ]);
            if operation {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(api, "getReturnOpenType", OPEN, l)?),
                    W::Call(virtual_call(builtin(OpenType), "hashCode", "()I", l)?),
                    W::I32Add,
                    W::LocalGet(0),
                    W::Call(virtual_call(api, "getImpact", "()I", l)?),
                    W::I32Add,
                ]);
            }
        }
        Op::Text(_) => {
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Object,
                    "getClass",
                    "()Ljava/lang/Class;",
                    l,
                )?),
                W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
                W::Call(word("(name=", l)),
                W::LocalGet(0),
                W::Call(name),
                W::Call(word(",signature=", l)),
                W::LocalGet(0),
                W::Call(sig),
                W::Call(static_call(
                    class,
                    ARRAYS,
                    "toString",
                    "([Ljava/lang/Object;)Ljava/lang/String;",
                    l,
                )?),
                W::Call(l.concatenate_strings(5)),
            ]);
            if operation {
                c.extend([
                    W::Call(word(",return=", l)),
                    W::LocalGet(0),
                    W::Call(virtual_call(api, "getReturnOpenType", OPEN, l)?),
                    W::Call(virtual_call(builtin(OpenType), "toString", TEXT, l)?),
                    W::Call(word(",impact=", l)),
                    W::LocalGet(0),
                    W::Call(virtual_call(api, "getImpact", "()I", l)?),
                    W::Call(static_call(
                        class,
                        Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int),
                        "toString",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(l.concatenate_strings(5)),
                ]);
            }
            c.extend([
                W::Call(word(",descriptor=", l)),
                W::LocalGet(0),
                W::Call(virtual_call(
                    jmx(Jmx::Feature),
                    "getDescriptor",
                    DESCRIPTOR,
                    l,
                )?),
                W::Call(l.object_to_string()?),
                W::Call(word(")", l)),
                W::Call(l.concatenate_strings(4)),
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
