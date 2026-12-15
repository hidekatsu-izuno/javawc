//! Model feature metadata shares MBeanFeatureInfo's descriptor slot. Update it
//! only after defaulting and validating a private copy of the new descriptor.
use super::*;
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        collections,
        documents::{cast, field, nonnull, virtual_call},
        exceptions::{self, PAYLOAD},
        instant::static_call,
        link::NULL_REF,
    },
};
mod aggregate;
mod validation;
const DESC: Builtin = jmx(Jmx::Descriptor);
const NULL: W<'static> = W::RefNull(NULL_REF);
const TEXT: &str = "()Ljava/lang/String;";
const CLONE: &str = "()Ljava/lang/Object;";
const SET: &str = "(Ljavax/management/Descriptor;)V";

pub(super) fn emit<R: Read + Seek>(
    k: Class,
    n: &str,
    d: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if k == ModelMBeanInfoSupport {
        return aggregate::emit(n, d, class, l, c);
    }
    match n {
        "getDescriptor" => {
            field(class, 2, 0, c);
            c.push(W::Call(virtual_call(DESC, "clone", CLONE, l)?));
            return Ok(vec![]);
        }
        "setDescriptor" => return validation::set(k, class, l, c),
        "toString" => return format_info(k, class, l, c),
        _ => {}
    }
    let setter = l
        .special_call(
            class,
            &MethodRef {
                class: k.name().into(),
                name: "setDescriptor".into(),
                descriptor: SET.into(),
            },
            false,
        )?
        .0;
    let clone = n == "clone";
    if clone || d.starts_with("(Ljavax/management/modelmbean/") {
        let src = if clone { 0 } else { 1 };
        let dst = 1 - src;
        if clone {
            c.extend([
                W::StructNewDefault(l.builtin_instance(builtin(k))),
                W::LocalSet(dst),
            ]);
        } else {
            nonnull(src, l, c);
        }
        // Parent signature arrays are immutable internally and copied by getters.
        let count = match k {
            ModelMBeanAttributeInfo => 7,
            ModelMBeanOperationInfo => 6,
            _ => 4,
        };
        for slot in 0..count {
            if slot != 2 {
                c.extend([W::LocalGet(dst), cast(class)]);
                field(class, slot, src, c);
                c.push(W::StructSet {
                    struct_type_index: class,
                    field_index: slot,
                });
            }
        }
        c.push(W::LocalGet(dst));
        // OpenJDK's package-private constructor copy rebuilds a default descriptor.
        if k == ModelMBeanConstructorInfo {
            c.push(NULL);
        } else {
            field(class, 2, src, c);
        }
        c.push(W::Call(setter));
        if clone {
            c.push(W::LocalGet(dst));
            return Ok(vec![PAYLOAD]);
        }
    } else {
        let has = d.ends_with("Ljavax/management/Descriptor;)V");
        let parent = d.replace("Ljavax/management/Descriptor;)V", ")V");
        let count = match k {
            ModelMBeanAttributeInfo if parent.contains("reflect") => 4,
            ModelMBeanAttributeInfo => 6,
            ModelMBeanOperationInfo | ModelMBeanConstructorInfo if parent.contains("reflect") => 2,
            ModelMBeanOperationInfo => 5,
            _ => 3,
        };
        let (_, init) = collections::constructor(class, k.parent(), &parent, l)?;
        c.extend((0..=count).map(W::LocalGet));
        c.extend([
            W::Call(init),
            W::LocalGet(0),
            if has { W::LocalGet(count + 1) } else { NULL },
            W::Call(setter),
        ]);
    }
    Ok(vec![])
}
fn format_info<R: Read + Seek>(
    k: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let text = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        l,
    )?;
    c.push(W::Call(word(
        &format!("{}: ", k.name().rsplit('/').next().unwrap()),
        l,
    )));
    let mut labels = vec![(0, ""), (1, " ; Description: ")];
    if k == ModelMBeanAttributeInfo {
        labels.extend([
            (3, " ; Types: "),
            (4, " ; isReadable: "),
            (5, " ; isWritable: "),
        ]);
    }
    labels.push((2, " ; Descriptor: "));
    if k == ModelMBeanOperationInfo {
        labels.push((4, " ; ReturnType: "));
    }
    for (slot, label) in labels {
        c.push(W::Call(word(label, l)));
        field(class, slot, 0, c);
        let convert = if k == ModelMBeanAttributeInfo && slot >= 4 {
            static_call(
                class,
                Builtin::String,
                "valueOf",
                "(Z)Ljava/lang/String;",
                l,
            )?
        } else {
            text
        };
        c.extend([W::Call(convert), W::Call(l.concatenate_strings(3))]);
    }
    if k == ModelMBeanAttributeInfo {
        return Ok(vec![]);
    }
    let types = k == ModelMBeanNotificationInfo;
    let arr = l.classes.load(if types {
        "[Ljava/lang/String;"
    } else {
        "[Ljavax/management/MBeanParameterInfo;"
    })?;
    c.extend([
        W::Call(word(
            if types {
                " ; Types: "
            } else {
                " ; Signature: "
            },
            l,
        )),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(1),
    ]);
    field(class, 3, 0, c);
    c.extend([
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        // The base class represents an empty signature with a null field.
        W::LocalGet(2),
        W::RefIsNull,
        W::BrIf(0),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(2),
        cast(arr),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
    ]);
    if types {
        c.extend([
            W::LocalGet(3),
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word(", ", l)),
            W::Else,
            W::Call(word("", l)),
            W::End,
        ]);
    }
    c.extend([W::LocalGet(2), cast(arr), W::LocalGet(3), W::ArrayGet(arr)]);
    if types {
        c.push(W::Call(text));
    } else {
        c.extend([
            W::Call(virtual_call(jmx(Jmx::ParameterInfo), "getType", TEXT, l)?),
            W::Call(word(", ", l)),
        ]);
    }
    c.extend([
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(1),
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}
