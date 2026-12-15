use super::*;
const BAD: Builtin = Builtin::IllegalArgumentException;

// JMX requires arrays of standard MBean metadata here, including the array store
// check when a caller supplies a standalone implementation of the interface.
pub(super) fn copy_metadata<R: Read + Seek>(
    class: u32,
    local: u32,
    kind: &str,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let src = l.classes.load(&format!(
        "[Ljavax/management/openmbean/OpenMBean{kind}Info;"
    ))?;
    let dest = l
        .classes
        .load(&format!("[Ljavax/management/MBean{kind}Info;"))?;
    copy_array(class, local, temp, src, dest, l, c)
}

fn copy_array<R: Read + Seek>(
    class: u32,
    local: u32,
    temp: u32,
    src: u32,
    dest: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        cast(src),
        W::ArrayLen,
        W::ArrayNewDefault(dest),
        W::LocalSet(temp),
        W::LocalGet(local),
        W::I32Const(0),
        W::LocalGet(temp),
        W::I32Const(0),
        W::LocalGet(local),
        cast(src),
        W::ArrayLen,
        W::Call(static_call(
            class,
            Builtin::System,
            "arraycopy",
            "(Ljava/lang/Object;ILjava/lang/Object;II)V",
            l,
        )?),
        W::LocalGet(temp),
        W::LocalSet(local),
        W::End,
    ]);
    Ok(())
}

pub(super) fn descriptor<R: Read + Seek>(
    class: u32,
    ty: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (id, new) = collections::constructor(
        class,
        IMMUTABLE_DESCRIPTOR,
        "([Ljava/lang/String;[Ljava/lang/Object;)V",
        l,
    )?;
    c.extend([
        W::LocalGet(ty),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL,
        W::Else,
        W::StructNewDefault(id),
        W::LocalTee(temp),
        W::Call(word("openType", l)),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/String;")?,
            array_size: 1,
        },
        W::LocalGet(ty),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: 1,
        },
        W::Call(new),
        W::LocalGet(temp),
        W::End,
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljavax/management/Descriptor;")?,
            array_size: 2,
        },
        W::Call(static_call(
            class,
            IMMUTABLE_DESCRIPTOR,
            "union",
            "([Ljavax/management/Descriptor;)Ljavax/management/ImmutableDescriptor;",
            l,
        )?),
    ]);
    Ok(())
}
pub(super) fn emit<R: Read + Seek>(
    operation: bool,
    has_descriptor: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (parent, desc, last) = if operation {
        (
            Jmx::OperationInfo,
            "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanParameterInfo;Ljava/lang/String;ILjavax/management/Descriptor;)V",
            6,
        )
    } else {
        (
            Jmx::ConstructorInfo,
            "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/MBeanParameterInfo;Ljavax/management/Descriptor;)V",
            4,
        )
    };
    let temp = last + u32::from(has_descriptor);
    let (_, new) = collections::constructor(class, jmx(parent), desc, l)?;
    copy_metadata(class, 3, "Parameter", temp, l, c)?;
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
    ]);
    if operation {
        c.extend([
            W::LocalGet(4),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            NULL,
            W::Else,
            W::LocalGet(4),
            W::Call(virtual_call(builtin(OpenType), "getClassName", TEXT, l)?),
            W::End,
            W::LocalGet(5),
        ]);
    }
    c.push(if has_descriptor {
        W::LocalGet(last)
    } else {
        NULL
    });
    if operation {
        descriptor(class, 4, temp, l, c)?;
    }
    c.push(W::Call(new));
    for (local, label) in [(1, "name"), (2, "description")] {
        c.extend([
            W::LocalGet(local),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(local),
            W::Call(virtual_call(Builtin::String, "trim", TEXT, l)?),
            W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
            W::End,
        ]);
        data::fail(
            BAD,
            &format!("Argument {label} cannot be null or empty"),
            l,
            c,
        );
    }
    if operation {
        c.extend([W::LocalGet(4), W::RefIsNull]);
        data::fail(BAD, "Argument returnOpenType cannot be null", l, c);
        if l.classes.target_release() < 11 {
            c.extend([
                W::LocalGet(5),
                W::I32Const(3),
                W::I32GtU,
                W::If(BlockType::Empty),
                W::Call(word(
                    "Argument impact can only be one of ACTION, ACTION_INFO, INFO, or UNKNOWN: ",
                    l,
                )),
                W::LocalGet(5),
                W::Call(static_call(
                    class,
                    Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int),
                    "toString",
                    "(I)Ljava/lang/String;",
                    l,
                )?),
                W::Call(l.concatenate_strings(2)),
                W::LocalSet(temp),
            ]);
            exceptions::throw_new_with_message(l.exception(BAD), W::LocalGet(temp), c);
            c.push(W::End);
        }
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(4),
            W::StructSet {
                struct_type_index: class,
                field_index: RETURN,
            },
        ]);
    }
    Ok(vec![PAYLOAD])
}

pub(super) fn resolve_operation<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let kind = builtin(OpenMBeanOperationInfoSupport);
    let (_, init) = collections::constructor(
        class,
        kind,
        "(Ljava/lang/String;Ljava/lang/String;[Ljavax/management/openmbean/OpenMBeanParameterInfo;Ljavax/management/openmbean/OpenType;I)V",
        l,
    )?;
    let src = l.classes.load("[Ljavax/management/MBeanParameterInfo;")?;
    let dest = l
        .classes
        .load("[Ljavax/management/openmbean/OpenMBeanParameterInfo;")?;
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(kind, "getSignature", SIG, l)?),
        W::LocalSet(1),
    ]);
    copy_array(class, 1, 2, src, dest, l, c)?;
    c.extend([W::StructNewDefault(class), W::LocalTee(2)]);
    field(class, 0, 0, c);
    field(class, 1, 0, c);
    c.push(W::LocalGet(1));
    field(class, RETURN, 0, c);
    field(class, 5, 0, c);
    c.extend([W::Call(init), W::LocalGet(2)]);
    Ok(vec![PAYLOAD; 2])
}
