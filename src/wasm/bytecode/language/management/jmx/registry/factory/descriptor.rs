//! Platform MXBean metadata uses the same open types as attribute reads.
use super::*;
use crate::wasm::bytecode::language::management::{
    jmx::{
        SIMPLE_TYPE,
        openmbean::Class::{ArrayType, OpenMBeanAttributeInfoSupport},
    },
    open_data::{Mapping, Shape},
};

const OPEN_TYPE: u32 = 1;

fn fields<R: Read + Seek>(
    names: &[&str],
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for name in names {
        c.push(W::Call(word(name, l)));
    }
    c.push(W::ArrayNewFixed {
        array_type_index: l.classes.load("[Ljava/lang/String;")?,
        array_size: names.len() as u32,
    });
    Ok(())
}

fn finish<R: Read + Seek>(count: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: count,
        },
        W::I32Const(0),
        W::StructNew(l.builtin_instance(builtin(ImmutableDescriptor))),
    ]);
    Ok(())
}

pub(super) fn bean<R: Read + Seek>(
    bean: Option<Management>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let Some(bean) = bean else {
        c.push(W::RefNull(NULL_REF));
        return Ok(());
    };
    fields(&["immutableInfo", "interfaceClassName", "mxbean"], l, c)?;
    let api = l.classes.load_builtin(bean.interfaces()[0]);
    let name = l.classes.binary_name(api);
    c.extend([
        W::Call(word("true", l)),
        W::Call(word(&name, l)),
        W::Call(word("true", l)),
    ]);
    finish(3, l, c)
}

pub(super) fn attribute<R: Read + Seek>(
    bean: Option<Management>,
    (attr, ty, writable, is): (&str, &str, bool, bool),
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([W::Call(word(attr, l)), W::Call(word(attr, l))]);
    if bean.is_some() {
        mapping(attr, ty, l, c)?;
    } else {
        c.push(W::RefNull(NULL_REF));
    }
    c.extend([
        W::Call(word(ty, l)),
        W::I32Const(1),
        W::I32Const(i32::from(writable)),
        W::I32Const(i32::from(is)),
    ]);
    if bean.is_some() && !matches!(ty, "boolean" | "int" | "long" | "double" | "[J") {
        c.push(W::LocalGet(OPEN_TYPE));
        for _ in 0..4 {
            c.push(W::RefNull(NULL_REF));
        }
        c.push(W::StructNew(l.builtin_instance(builtin(Open(
            OpenMBeanAttributeInfoSupport,
        )))));
    } else {
        c.push(W::StructNew(l.builtin_instance(builtin(AttributeInfo))));
    }
    Ok(())
}

fn mapping<R: Read + Seek>(
    attr: &str,
    ty: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    fields(&["openType", "originalType"], l, c)?;
    let caller = l.classes.load_builtin(builtin(PlatformAdapter));
    let original = match ty {
        "java.lang.management.ThreadInfo" | "[Ljava.lang.management.ThreadInfo;" => {
            let schema = l.management_data(Mapping::Schema(Shape::Thread));
            if ty.starts_with('[') {
                let (array, init) = collections::constructor(
                    caller,
                    builtin(Open(ArrayType)),
                    "(ILjavax/management/openmbean/OpenType;)V",
                    l,
                )?;
                c.extend([
                    W::StructNewDefault(array),
                    W::LocalTee(OPEN_TYPE),
                    W::I32Const(1),
                    W::RefNull(NULL_REF),
                    W::Call(schema),
                    W::Call(init),
                    W::LocalGet(OPEN_TYPE),
                ]);
            } else {
                c.extend([W::RefNull(NULL_REF), W::Call(schema)]);
            }
            ty
        }
        "javax.management.openmbean.CompositeData" => {
            c.extend([
                W::RefNull(NULL_REF),
                W::Call(l.management_data(Mapping::Schema(Shape::Usage))),
            ]);
            "java.lang.management.MemoryUsage"
        }
        "javax.management.openmbean.TabularData" => {
            properties::schema(caller, l, c)?;
            properties::MAP_TYPE
        }
        _ => {
            let key = match ty {
                "void" => "VOID",
                "boolean" => "BOOLEAN",
                "int" => "INTEGER",
                "long" | "[J" => "LONG",
                "double" => "DOUBLE",
                "java.lang.String" | "[Ljava.lang.String;" => "STRING",
                "javax.management.ObjectName" => "OBJECTNAME",
                _ => unreachable!("platform attribute {ty}"),
            };
            let slot = l.object_constant(SIMPLE_TYPE, key);
            c.push(W::Call(l.initialize(slot.owner)));
            if ty.starts_with('[') {
                let (array, init) = collections::constructor(
                    caller,
                    builtin(Open(ArrayType)),
                    "(Ljavax/management/openmbean/SimpleType;Z)V",
                    l,
                )?;
                c.extend([
                    W::StructNewDefault(array),
                    W::LocalTee(OPEN_TYPE),
                    W::GlobalGet(slot.index),
                    W::I32Const(i32::from(ty == "[J")),
                    W::Call(init),
                    W::LocalGet(OPEN_TYPE),
                ]);
            } else {
                c.push(W::GlobalGet(slot.index));
            }
            match attr {
                "Type" => "java.lang.management.MemoryType",
                "LoggerNames" | "InputArguments" => "java.util.List<java.lang.String>",
                _ => ty,
            }
        }
    };
    c.extend([W::LocalTee(OPEN_TYPE), W::Call(word(original, l))]);
    finish(2, l, c)
}

// The platform operations with only reference types are the logging getters.
// Primitive parameters force the ordinary MBeanOperationInfo representation
// even when their result is a composite or an array of composites.
pub(in crate::wasm::bytecode::language::management::jmx::registry) fn operation<R: Read + Seek>(
    name: &str,
    result: &str,
    params: &[String],
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::language::management::jmx::openmbean::Class::{
        OpenMBeanOperationInfoSupport, OpenMBeanParameterInfoSupport,
    };
    const RETURN_TYPE: u32 = 3;
    c.extend([W::Call(word(name, l)), W::Call(word(name, l))]);
    mapping("", result, l, c)?;
    let open = result == "java.lang.String" && params.iter().all(|ty| ty == "java.lang.String");
    if open {
        c.extend([W::LocalGet(OPEN_TYPE), W::LocalSet(RETURN_TYPE)]);
    }
    for (i, ty) in params.iter().enumerate() {
        let label = word(&format!("p{i}"), l);
        c.extend([W::Call(label), W::Call(label)]);
        mapping("", ty, l, c)?;
        c.push(W::Call(word(ty, l)));
        if ty == "java.lang.String" {
            c.push(W::LocalGet(OPEN_TYPE));
            for _ in 0..4 {
                c.push(W::RefNull(NULL_REF));
            }
            c.push(W::StructNew(l.builtin_instance(builtin(Open(
                OpenMBeanParameterInfoSupport,
            )))));
        } else {
            c.push(W::StructNew(l.builtin_instance(builtin(ParameterInfo))));
        }
    }
    let mapped = match result {
        "java.lang.management.ThreadInfo" => "javax.management.openmbean.CompositeData",
        "[Ljava.lang.management.ThreadInfo;" => "[Ljavax.management.openmbean.CompositeData;",
        _ => result,
    };
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljavax/management/MBeanParameterInfo;")?,
            array_size: params.len() as u32,
        },
        W::Call(word(mapped, l)),
        W::I32Const(3),
    ]);
    if open {
        c.extend([
            W::LocalGet(RETURN_TYPE),
            W::StructNew(l.builtin_instance(builtin(Open(OpenMBeanOperationInfoSupport)))),
        ]);
    } else {
        c.push(W::StructNew(l.builtin_instance(builtin(OperationInfo))));
    }
    Ok(())
}
