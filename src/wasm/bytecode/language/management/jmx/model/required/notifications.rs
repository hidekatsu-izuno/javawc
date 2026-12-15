//! Prepend only missing standard notifications to the user metadata.
use super::*;
const DEFAULTS: [(&str, &str, &str); 2] = [
    (
        "GENERIC",
        "jmx.modelmbean.generic",
        "A text notification has been issued by the managed resource",
    ),
    (
        "ATTRIBUTE_CHANGE",
        "jmx.attribute.change",
        "Signifies that an observed MBean attribute value has changed",
    ),
];
const CURRENT: u32 = 1;
const OUTPUT: u32 = 2;
const DESCRIPTOR: u32 = 3;
const ENTRY: u32 = 4;
const MISSING: u32 = 5;
const POSITION: u32 = 7;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = l
        .classes
        .load("[Ljavax/management/modelmbean/ModelMBeanNotificationInfo;")?;
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let (desc, desc_init) = collections::constructor(
        class,
        builtin(DescriptorSupport),
        "([Ljava/lang/String;)V",
        l,
    )?;
    let (info, info_init) = collections::constructor(
        class,
        builtin(ModelMBeanNotificationInfo),
        "([Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljavax/management/Descriptor;)V",
        l,
    )?;
    let lookup = virtual_call(
        API,
        "getNotification",
        "(Ljava/lang/String;)Ljavax/management/modelmbean/ModelMBeanNotificationInfo;",
        l,
    )?;
    for (i, (name, _, _)) in DEFAULTS.into_iter().enumerate() {
        let slot = MISSING + i as u32;
        c.push(W::Block(BlockType::Empty));
        exceptions::open_catch(c);
        field(class, INFO, 0, c);
        c.extend([
            W::Call(word(name, l)),
            W::Call(lookup),
            W::RefIsNull,
            W::LocalSet(slot),
            W::Br(2),
        ]);
        exceptions::close_catch(c);
        c.push(W::LocalTee(ENTRY));
        let ex = l.classes.load_builtin(jmx(Jmx::MBeanException));
        l.type_test(ex, c);
        c.push(W::LocalGet(ENTRY));
        let ex = l.classes.load_builtin(jmx(Jmx::RuntimeOperationsException));
        l.type_test(ex, c);
        c.extend([
            W::I32Or,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(ENTRY),
            W::Throw(exceptions::TAG),
            W::End,
            W::I32Const(1),
            W::LocalSet(slot),
            W::End,
        ]);
    }
    field(class, INFO, 0, c);
    c.extend([
        W::Call(virtual_call(
            API,
            "getNotifications",
            "()[Ljavax/management/MBeanNotificationInfo;",
            l,
        )?),
        W::LocalTee(CURRENT),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::LocalSet(CURRENT),
        W::End,
        W::LocalGet(CURRENT),
        cast(array),
        W::ArrayLen,
        W::LocalGet(MISSING),
        W::I32Add,
        W::LocalGet(MISSING + 1),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalSet(OUTPUT),
    ]);
    for (i, (name, kind, description)) in DEFAULTS.into_iter().enumerate() {
        c.extend([
            W::LocalGet(MISSING + i as u32),
            W::If(BlockType::Empty),
            W::StructNewDefault(desc),
            W::LocalTee(DESCRIPTOR),
            W::Call(word(&format!("name={name}"), l)),
            W::Call(word("descriptorType=notification", l)),
            W::Call(word("log=T", l)),
            W::Call(word("severity=6", l)),
            W::Call(word(&format!("displayName={kind}"), l)),
            W::ArrayNewFixed {
                array_type_index: strings,
                array_size: 5,
            },
            W::Call(desc_init),
            W::StructNewDefault(info),
            W::LocalTee(ENTRY),
            W::Call(word(kind, l)),
            W::ArrayNewFixed {
                array_type_index: strings,
                array_size: 1,
            },
            W::Call(word(name, l)),
            W::Call(word(description, l)),
            W::LocalGet(DESCRIPTOR),
            W::Call(info_init),
            W::LocalGet(OUTPUT),
            cast(array),
            W::LocalGet(POSITION),
            W::LocalGet(ENTRY),
            W::ArraySet(array),
            W::LocalGet(POSITION),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(POSITION),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(OUTPUT),
        cast(array),
        W::LocalGet(POSITION),
        W::LocalGet(CURRENT),
        cast(array),
        W::I32Const(0),
        W::LocalGet(CURRENT),
        cast(array),
        W::ArrayLen,
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(OUTPUT),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}
