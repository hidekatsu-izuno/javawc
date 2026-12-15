//! The metadata arrays are ordered for display, but compared as sets.
use super::*;
const API: Builtin = builtin(OpenMBeanInfo);
const SET: Builtin = Builtin::Collections(collections::Class::HashSet);
const PARENT: &str = "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanAttributeInfo;[Ljavax/management/MBeanConstructorInfo;[Ljavax/management/MBeanOperationInfo;[Ljavax/management/MBeanNotificationInfo;Ljavax/management/Descriptor;)V";
const PARTS: [(&str, &str, &str); 4] = [
    (
        "getAttributes",
        "()[Ljavax/management/MBeanAttributeInfo;",
        ",attributes=",
    ),
    (
        "getConstructors",
        "()[Ljavax/management/MBeanConstructorInfo;",
        ",constructors=",
    ),
    (
        "getOperations",
        "()[Ljavax/management/MBeanOperationInfo;",
        ",operations=",
    ),
    (
        "getNotifications",
        "()[Ljavax/management/MBeanNotificationInfo;",
        ",notifications=",
    ),
];
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init(bool),
    Equal,
    Hash,
    Text,
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if let Op::Init(full) = op {
        for (slot, kind) in [(3, "Attribute"), (4, "Constructor"), (5, "Operation")] {
            init::copy_metadata(class, slot, kind, if full { 8 } else { 7 }, l, c)?;
        }
        let (_, new) = collections::constructor(class, jmx(Jmx::Info), PARENT, l)?;
        c.extend((0..6).map(W::LocalGet));
        c.extend([
            W::LocalGet(6),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            NULL,
            W::Else,
            W::LocalGet(6),
            W::Call(l.object_clone()),
            W::End,
            if full { W::LocalGet(7) } else { NULL },
            W::Call(new),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    let name = virtual_call(API, "getClassName", TEXT, l)?;
    if matches!(op, Op::Text) {
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
            W::Call(word("(mbean_class_name=", l)),
            W::LocalGet(0),
            W::Call(name),
            W::Call(static_call(
                class,
                Builtin::String,
                "valueOf",
                "(Ljava/lang/Object;)Ljava/lang/String;",
                l,
            )?),
            W::Call(l.concatenate_strings(3)),
        ]);
        let show = static_call(
            class,
            ARRAYS,
            "toString",
            "([Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?;
        for (get, desc, label) in PARTS {
            c.extend([
                W::Call(word(label, l)),
                W::LocalGet(0),
                W::Call(virtual_call(API, get, desc, l)?),
                W::Call(show),
                W::Call(l.concatenate_strings(3)),
            ]);
        }
        c.extend([
            W::Call(word(",descriptor=", l)),
            W::LocalGet(0),
            W::Call(virtual_call(
                jmx(Jmx::Info),
                "getDescriptor",
                DESCRIPTOR,
                l,
            )?),
            W::Call(l.object_to_string()?),
            W::Call(word(")", l)),
            W::Call(l.concatenate_strings(4)),
        ]);
        return Ok(vec![]);
    }
    let equal = matches!(op, Op::Equal);
    if equal {
        let id = l.classes.load_builtin(API);
        c.push(W::LocalGet(1));
        l.type_test(id, c);
        composite::reject(c);
        c.extend([
            W::LocalGet(0),
            W::Call(name),
            W::LocalTee(2),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(1),
            W::Call(name),
            W::RefIsNull,
            W::Else,
            W::LocalGet(2),
            W::LocalGet(1),
            W::Call(name),
            W::Call(l.string_equals()),
            W::End,
        ]);
        composite::reject(c);
    } else {
        c.extend([
            W::LocalGet(0),
            W::Call(name),
            W::LocalTee(2),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
            W::LocalGet(2),
            W::Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
            W::End,
        ]);
    }
    let (ty, new) = collections::constructor(class, SET, "(Ljava/util/Collection;)V", l)?;
    let list = static_call(
        class,
        ARRAYS,
        "asList",
        "([Ljava/lang/Object;)Ljava/util/List;",
        l,
    )?;
    for (get, desc, _) in PARTS {
        let getter = virtual_call(API, get, desc, l)?;
        for receiver in 0..=u32::from(equal) {
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(2),
                W::LocalGet(receiver),
                W::Call(getter),
                W::Call(list),
                W::Call(new),
                W::LocalGet(2),
            ]);
        }
        if equal {
            c.push(W::Call(virtual_call(Builtin::Object, "equals", TEST, l)?));
            composite::reject(c);
        } else {
            c.extend([
                W::Call(virtual_call(Builtin::Object, "hashCode", "()I", l)?),
                W::I32Add,
            ]);
        }
    }
    if equal {
        c.push(W::I32Const(1));
    }
    Ok(vec![PAYLOAD; if equal { 1 } else { 2 }])
}
