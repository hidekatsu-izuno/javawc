//! Resolve the literal attribute first, then traverse JMX complex values.
use super::super::super::{builtin as jmx, openmbean};
use super::*;
use crate::wasm::bytecode::{beans::Class as Bean, documents::nonnull, instant::static_call};
const CURSOR: u32 = 21;
const SERVER_API: Builtin = jmx(Jmx::ServerConnection);

pub(super) fn read<R: Read + Seek>(
    task: u32,
    base: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let dot = virtual_call(Builtin::String, "indexOf", "(II)I", l)?;
    let slice = virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?;
    field(base, SERVER, OWNER, c);
    c.push(W::LocalSet(OLD));
    nonnull(OLD, l, c);
    field(base, ROOT, OWNER, c);
    c.extend([W::LocalTee(PART), W::RefIsNull, W::If(BlockType::Empty)]);
    c.extend([
        W::LocalGet(ATTR),
        W::LocalTee(PART),
        W::I32Const(46),
        W::I32Const(0),
        W::Call(dot),
        W::LocalTee(END),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
    ]);
    let attributes = l.classes.load("[Ljavax/management/MBeanAttributeInfo;")?;
    c.extend([
        W::LocalGet(OLD),
        W::LocalGet(NAME),
        W::Call(virtual_call(
            SERVER_API,
            "getMBeanInfo",
            "(Ljavax/management/ObjectName;)Ljavax/management/MBeanInfo;",
            l,
        )?),
        W::Call(virtual_call(
            jmx(Jmx::Info),
            "getAttributes",
            "()[Ljavax/management/MBeanAttributeInfo;",
            l,
        )?),
        W::LocalSet(AUX),
        W::I32Const(0),
        W::LocalSet(CURSOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::LocalGet(AUX),
        cast(attributes),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(AUX),
        cast(attributes),
        W::LocalGet(CURSOR),
        W::ArrayGet(attributes),
        W::Call(virtual_call(jmx(Jmx::Feature), "getName", STR, l)?),
        W::LocalGet(ATTR),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::LocalSet(END),
        W::Br(2),
        W::End,
        W::LocalGet(CURSOR),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(CURSOR),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(END),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(ATTR),
        W::I32Const(0),
        W::LocalGet(END),
        W::Call(slice),
        W::LocalSet(PART),
        W::End,
        W::End,
    ]);
    // A dynamic MBean may have reconfigured the monitor in getMBeanInfo.
    active(task, base, c);
    field(base, ATTRIBUTE, OWNER, c);
    c.extend([
        W::LocalGet(ATTR),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(OWNER),
        cast(base),
        W::LocalGet(PART),
        store(base, ROOT),
        W::Else,
        W::LocalGet(PART),
        W::LocalGet(ATTR),
        W::RefEq,
        W::If(BlockType::Result(INT)),
        W::I32Const(-1),
        W::Else,
        W::LocalGet(PART),
        W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
        W::End,
        W::LocalSet(END),
        W::End,
        W::LocalGet(OLD),
        W::LocalGet(NAME),
        W::LocalGet(PART),
        W::Call(virtual_call(
            SERVER_API,
            "getAttribute",
            "(Ljavax/management/ObjectName;Ljava/lang/String;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(VALUE),
        W::Block(BlockType::Empty),
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::BrIf(0),
        W::Loop(BlockType::Empty),
        W::LocalGet(END),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(END),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POS),
        W::LocalGet(ATTR),
        W::LocalGet(POS),
        W::LocalGet(ATTR),
        W::I32Const(46),
        W::LocalGet(POS),
        W::Call(dot),
        W::LocalTee(END),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(INT)),
        W::LocalGet(ATTR),
        W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
        W::Else,
        W::LocalGet(END),
        W::End,
        W::Call(slice),
        W::LocalSet(PART),
    ]);
    // Introspector.elementFromComplex translates a failing getter separately
    // from lookup failures. Keep Errors outside the monitor error protocol.
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    element(base, l, c)?;
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.push(W::LocalTee(TEMP));
    let invocation = l.classes.load_builtin(Builtin::InvocationTargetException);
    l.type_test(invocation, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::Call(virtual_call(Builtin::Throwable, "toString", STR, l)?),
        W::LocalSet(AUX),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::IllegalArgumentException),
        W::LocalGet(TEMP),
        W::LocalGet(AUX),
        true,
    ));
    c.extend([W::Throw(exceptions::TAG), W::End, W::LocalGet(TEMP)]);
    let exception = l.classes.load_builtin(Builtin::Exception);
    l.type_test(exception, c);
    c.push(W::If(BlockType::Empty));
    c.extend(exceptions::throw_new(
        l.exception(jmx(Jmx::AttributeNotFound)),
    ));
    c.extend([W::End, W::LocalGet(TEMP), W::Throw(exceptions::TAG), W::End]);
    // Null at the leaf fails the monitor's type test. A null root instead
    // receives Monitor's distinct "attribute value is null" diagnostic.
    c.extend([
        W::LocalGet(END),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    alarm::error(
        alarm::TYPE_ERROR,
        "The observed attribute type is not valid.",
        l,
        c,
    );
    c.extend([W::End, W::Br(0), W::End, W::End]);
    Ok(())
}

fn element<R: Read + Seek>(base: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let missing = jmx(Jmx::AttributeNotFound);
    let data = jmx(Jmx::Open(openmbean::Class::CompositeData));
    let props = l.classes.load("[Ljava/beans/PropertyDescriptor;")?;
    // A missing key or unreadable intermediate property is an attribute error.
    c.extend([
        W::Block(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(VALUE),
    ]);
    let ty = l.classes.load_builtin(data);
    l.type_test(ty, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::LocalGet(PART),
        W::Call(virtual_call(
            data,
            "get",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(VALUE),
        W::Br(2),
        W::End,
        W::LocalGet(VALUE),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalTee(TEMP),
        W::Call(virtual_call(Builtin::Class, "isArray", "()Z", l)?),
        W::If(BlockType::Empty),
        W::LocalGet(PART),
        W::Call(word("length", l)),
        W::Call(l.string_equals()),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(VALUE),
        W::Call(static_call(
            base,
            Builtin::ReflectArray,
            "getLength",
            "(Ljava/lang/Object;)I",
            l,
        )?),
        W::Call(l.wrapper_factory(Primitive::Int)),
        W::LocalSet(VALUE),
        W::Br(2),
        W::End,
        W::LocalGet(TEMP),
        W::Call(static_call(
            base,
            Builtin::Beans(Bean::Introspector),
            "getBeanInfo",
            "(Ljava/lang/Class;)Ljava/beans/BeanInfo;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Beans(Bean::BeanInfo),
            "getPropertyDescriptors",
            "()[Ljava/beans/PropertyDescriptor;",
            l,
        )?),
        W::LocalTee(AUX),
        W::RefIsNull,
        W::BrIf(0),
        W::I32Const(0),
        W::LocalSet(CURSOR),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::LocalGet(AUX),
        cast(props),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(AUX),
        cast(props),
        W::LocalGet(CURSOR),
        W::ArrayGet(props),
        W::LocalTee(TEMP),
        W::Call(virtual_call(
            Builtin::Beans(Bean::FeatureDescriptor),
            "getName",
            STR,
            l,
        )?),
        W::LocalGet(PART),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::Call(virtual_call(
            Builtin::Beans(Bean::PropertyDescriptor),
            "getReadMethod",
            "()Ljava/lang/reflect/Method;",
            l,
        )?),
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::BrIf(2),
        W::LocalGet(TEMP),
        W::LocalGet(VALUE),
        NULL,
        W::Call(virtual_call(
            Builtin::Method,
            "invoke",
            "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(VALUE),
        W::Br(3),
        W::End,
        W::LocalGet(CURSOR),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(CURSOR),
        W::Br(0),
        W::End,
        W::End,
    ]);
    c.extend(exceptions::throw_new(l.exception(missing)));
    c.push(W::End);
    Ok(())
}
