//! ModelMBeanInfoSupport keeps its feature objects in the inherited arrays.
//! Named lookups clone one feature. Bulk changes update every matching overload.
use super::*;
mod descriptors;
const THIS: Builtin = builtin(ModelMBeanInfoSupport);
const API: Builtin = builtin(ModelMBeanInfo);
const COPY: &str = "(Ljavax/management/modelmbean/ModelMBeanInfo;)V";
const READ: &str = "()Ljavax/management/Descriptor;";
const GET: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljavax/management/Descriptor;";
const WRITE: &str = "(Ljavax/management/Descriptor;Ljava/lang/String;)V";
const ARRAY: &str = "[Ljavax/management/Descriptor;";
const BEAN: u32 = 6;
const KIND: u32 = 2;
const LIST: u32 = 3;
const ITEM: u32 = 4;
const NAME: u32 = 5;
const INDEX: u32 = 6;
const FOUND: u32 = 7;
const INT: ValType = ValType::I32;
const INVALID: &str = "Exception occurred trying to set the descriptors of the MBeanInfo";
const FIND: &str = "Exception occurred trying to find the descriptors of the MBean";
const CHANGE: &str = "Exception occurred trying to set the descriptors of the MBean";
#[derive(Clone, Copy)]
struct Feature {
    slot: u32,
    kind: Class,
    tag: &'static str,
    method: &'static str,
    null_name: &'static str,
}
const FEATURES: [Feature; 4] = [
    Feature {
        slot: 2,
        kind: ModelMBeanAttributeInfo,
        tag: "attribute",
        method: "getAttribute",
        null_name: "Attribute Name is null",
    },
    Feature {
        slot: 3,
        kind: ModelMBeanConstructorInfo,
        tag: "constructor",
        method: "getConstructor",
        null_name: "Constructor name is null",
    },
    Feature {
        slot: 4,
        kind: ModelMBeanOperationInfo,
        tag: "operation",
        method: "getOperation",
        null_name: "inName is null",
    },
    Feature {
        slot: 5,
        kind: ModelMBeanNotificationInfo,
        tag: "notification",
        method: "getNotification",
        null_name: "Notification name is null",
    },
];

fn signature(k: Class, n: &str) -> &'static str {
    METHODS
        .iter()
        .find(|row| row.0 == k && row.1 == n)
        .expect("model metadata signature")
        .2
}
pub(super) fn emit<R: Read + Seek>(
    n: &str,
    d: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match n {
        "<init>" => return init(d, class, l, c),
        "clone" => {
            let (ty, init) = collections::constructor(class, THIS, COPY, l)?;
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(1),
                W::LocalGet(0),
                W::Call(init),
                W::LocalGet(1),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "getDescriptor" | "getMBeanDescriptor" if d == READ => {
            field(class, BEAN, 0, c);
            c.push(W::Call(virtual_call(DESC, "clone", CLONE, l)?));
        }
        "setMBeanDescriptor" => return validation::set(ModelMBeanInfoSupport, class, l, c),
        "getDescriptor" if d != GET => c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            NULL,
            W::Call(virtual_call(THIS, n, GET, l)?),
        ]),
        "getDescriptor" => return descriptors::get(l, c),
        "setDescriptor" => return descriptors::set(class, l, c),
        "getDescriptors" => return descriptors::all(class, l, c),
        "setDescriptors" => return descriptors::batch(l, c),
        _ => {
            let f = FEATURES.iter().find(|f| f.method == n).unwrap();
            c.extend([W::LocalGet(1), W::RefIsNull]);
            reject(
                &format!(
                    "Exception occurred trying to get the {} of the MBean",
                    f.kind.name().rsplit('/').next().unwrap()
                ),
                f.null_name,
                l,
                c,
            );
            c.extend([W::LocalGet(1), W::LocalSet(NAME)]);
            scan(*f, class, Action::Get, l, c)?;
            c.push(NULL);
            return Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT]);
        }
    }
    Ok(vec![])
}

fn init<R: Read + Seek>(
    d: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let setter = l
        .special_call(
            class,
            &MethodRef {
                class: THIS.name().into(),
                name: "setMBeanDescriptor".into(),
                descriptor: SET.into(),
            },
            false,
        )?
        .0;
    let copy = d == COPY;
    if copy {
        nonnull(1, l, c);
    }
    for (slot, method) in [
        "getClassName",
        "getDescription",
        "getAttributes",
        "getConstructors",
        "getOperations",
        "getNotifications",
    ]
    .into_iter()
    .enumerate()
    {
        c.extend([W::LocalGet(0), cast(class)]);
        if copy {
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    API,
                    method,
                    signature(ModelMBeanInfo, method),
                    l,
                )?),
            ]);
        } else if slot >= 2 {
            let a = l
                .classes
                .load(&format!("[L{};", FEATURES[slot - 2].kind.name()))?;
            let arg = slot as u32 + 1;
            c.extend([
                W::LocalGet(arg),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::ArrayNewFixed {
                    array_type_index: a,
                    array_size: 0,
                },
                W::Else,
                W::LocalGet(arg),
                W::End,
            ]);
        } else {
            c.push(W::LocalGet(slot as u32 + 1));
        }
        c.push(W::StructSet {
            struct_type_index: class,
            field_index: slot as u32,
        });
    }
    if copy {
        c.push(W::Block(BlockType::Empty));
        exceptions::open_catch(c);
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(API, "getMBeanDescriptor", READ, l)?),
            W::LocalSet(2),
            W::Br(2),
        ]);
        exceptions::close_catch(c);
        c.push(W::LocalTee(2));
        let ex = l.classes.load_builtin(jmx(Jmx::MBeanException));
        l.type_test(ex, c);
        c.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::Throw(exceptions::TAG),
            W::End,
            NULL,
            W::LocalSet(2),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(0),
        if copy {
            W::LocalGet(2)
        } else if d.ends_with("Ljavax/management/Descriptor;)V") {
            W::LocalGet(7)
        } else {
            NULL
        },
        W::Call(setter),
    ]);
    Ok(if copy { vec![PAYLOAD] } else { vec![] })
}

fn reject<R: Read + Seek>(msg: &str, cause: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    fail(msg, W::Call(word(cause, l)), l, c);
    c.push(W::End);
}
fn fail<R: Read + Seek>(msg: &str, cause: W<'static>, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([NULL, NULL, W::Call(word(msg, l)), W::I32Const(0), NULL]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::IllegalArgumentException),
        NULL,
        cause,
        false,
    ));
    c.extend([
        W::StructNew(l.exception(jmx(Jmx::RuntimeOperationsException))),
        W::Throw(exceptions::TAG),
    ]);
}
fn matches_kind<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Call(word(name, l)),
        W::LocalGet(KIND),
        W::Call(virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            l,
        )?),
    ]);
    Ok(())
}
#[derive(Clone, Copy)]
enum Action {
    Get,
    Set,
    Collect(u32),
}
fn scan<R: Read + Seek>(
    f: Feature,
    class: u32,
    action: Action,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let a = reference_array(l)?;
    field(class, f.slot, 0, c);
    c.extend([
        W::LocalSet(LIST),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::LocalGet(LIST),
        W::RefIsNull,
        W::BrIf(0),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LIST),
        cast(a),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(LIST),
        cast(a),
        W::LocalGet(INDEX),
        W::ArrayGet(a),
        W::LocalSet(ITEM),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
    ]);
    nonnull(ITEM, l, c);
    if !matches!(action, Action::Collect(_)) {
        c.extend([
            W::LocalGet(NAME),
            W::LocalGet(ITEM),
            W::Call(virtual_call(jmx(Jmx::Feature), "getName", TEXT, l)?),
            W::Call(l.string_equals()),
            W::I32Eqz,
            W::BrIf(0),
        ]);
    }
    let ty = l.classes.load_builtin(builtin(f.kind));
    c.push(W::LocalGet(ITEM));
    l.type_test(ty, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::ClassCastException),
    ));
    c.push(W::End);
    match action {
        Action::Get => c.extend([
            W::LocalGet(ITEM),
            W::Call(virtual_call(builtin(f.kind), "clone", CLONE, l)?),
            W::Return,
        ]),
        Action::Set => c.extend([
            W::LocalGet(ITEM),
            W::LocalGet(1),
            W::Call(virtual_call(builtin(f.kind), "setDescriptor", SET, l)?),
            W::I32Const(1),
            W::LocalSet(FOUND),
        ]),
        Action::Collect(out) => c.extend([
            W::LocalGet(5),
            cast(out),
            W::LocalGet(FOUND),
            W::LocalGet(ITEM),
            W::Call(virtual_call(builtin(f.kind), "getDescriptor", READ, l)?),
            W::ArraySet(out),
            W::LocalGet(FOUND),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(FOUND),
        ]),
    }
    c.extend([W::Br(0), W::End, W::End]);
    Ok(())
}
