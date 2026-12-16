//! Java 9 JavaBeans metadata on the class and the selected accessor methods.
use super::*;
use crate::wasm::bytecode::annotation::Class as Annotation;

const BEAN: Builtin = Builtin::Annotation(Annotation::JavaBean);
const PROP: Builtin = Builtin::Annotation(Annotation::BeanProperty);
const FEATURE: Builtin = Builtin::Beans(FeatureDescriptor);
const LOOKUP: &str = "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;";
const SET_VALUE: &str = "(Ljava/lang/String;Ljava/lang/Object;)V";

fn lookup<R: Read + Seek>(
    owner: Builtin,
    ty: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(ty);
    code.extend([
        W::Call(linker.class_mirror(class).1),
        W::Call(virtual_call(owner, "getAnnotation", LOOKUP, linker)?),
    ]);
    Ok(())
}

fn description<R: Read + Seek>(
    owner: Builtin,
    descriptor: u32,
    annotation: u32,
    text: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(annotation),
        W::Call(virtual_call(owner, "description", GET_STRING, linker)?),
        W::LocalTee(text),
        W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(descriptor),
        W::LocalGet(text),
        W::Call(virtual_call(
            FEATURE,
            "setShortDescription",
            SET_STRING,
            linker,
        )?),
        W::End,
    ]);
    Ok(())
}

pub(super) fn bean<R: Read + Seek>(
    annotation: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if linker.classes.target_release() < 9 {
        return Ok(vec![]);
    }
    code.push(W::LocalGet(1));
    lookup(Builtin::Class, BEAN, linker, code)?;
    code.extend([
        W::LocalTee(annotation),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::I32Const(1),
        W::Call(virtual_call(FEATURE, "setPreferred", "(Z)V", linker)?),
    ]);
    description(BEAN, 0, annotation, annotation, linker, code)?;
    code.push(W::End);
    Ok(vec![PAYLOAD])
}

pub(super) fn default_index<R: Read + Seek>(
    class: u32,
    event: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if linker.classes.target_release() < 9 {
        code.push(W::I32Const(-1));
        return Ok(vec![]);
    }
    let (element, getter, descriptor) = if event {
        (
            "defaultEventSet",
            "getEventSetDescriptors",
            "()[Ljava/beans/EventSetDescriptor;",
        )
    } else {
        ("defaultProperty", "getPropertyDescriptors", DESCRIPTORS)
    };
    let array = linker.classes.load(&descriptor[2..])?;
    code.extend(get(class, 1, 0));
    code.push(W::Call(virtual_call(
        Builtin::Beans(BeanDescriptor),
        "getBeanClass",
        GET_CLASS,
        linker,
    )?));
    lookup(Builtin::Class, BEAN, linker, code)?;
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(BEAN, element, GET_STRING, linker)?),
        W::LocalTee(1),
        W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        // The synthetic caller cannot name package-private GenericBeanInfo.
        W::Call(virtual_call(
            Builtin::Beans(BeanInfo),
            getter,
            descriptor,
            linker,
        )?),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(2),
        cast(array),
        W::LocalGet(3),
        W::ArrayGet(array),
        W::Call(virtual_call(FEATURE, "getName", GET_STRING, linker)?),
        W::Call(virtual_call(Builtin::String, "equals", EQUALS, linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Return,
        W::End,
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::I32Const(-1),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

pub(super) fn property<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if linker.classes.target_release() < 9 {
        return Ok(());
    }
    // Reader metadata wins as a whole. Only try the writer when it is absent.
    code.extend([
        W::RefNull(NULL_REF),
        W::LocalSet(SCRATCH),
        W::Block(BlockType::Empty),
    ]);
    for accessor in [READER, WRITER] {
        code.extend([
            W::LocalGet(accessor),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(accessor),
            W::LocalTee(METHOD),
        ]);
        lookup(Builtin::Method, PROP, linker, code)?;
        code.extend([
            W::LocalTee(SCRATCH),
            W::RefIsNull,
            W::I32Eqz,
            W::BrIf(1),
            W::End,
        ]);
    }
    code.extend([
        W::End,
        W::LocalGet(SCRATCH),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    description(PROP, DESCRIPTOR, SCRATCH, NAME, linker, code)?;
    code.extend([
        W::LocalGet(SCRATCH),
        W::Call(virtual_call(PROP, "bound", "()Z", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(DESCRIPTOR),
        W::I32Const(0),
        W::Call(virtual_call(PROPERTY, "setBound", "(Z)V", linker)?),
        W::End,
    ]);
    for (element, setter) in [
        ("expert", "setExpert"),
        ("preferred", "setPreferred"),
        ("hidden", "setHidden"),
    ] {
        code.extend([
            W::LocalGet(DESCRIPTOR),
            W::LocalGet(SCRATCH),
            W::Call(virtual_call(PROP, element, "()Z", linker)?),
            W::Call(virtual_call(FEATURE, setter, "(Z)V", linker)?),
        ]);
    }
    code.push(W::End);
    let set_value = virtual_call(FEATURE, "setValue", SET_VALUE, linker)?;
    let boxed = linker.wrapper_factory(Primitive::Boolean);
    for key in ["expert", "hidden", "required", "visualUpdate"] {
        code.extend([
            W::LocalGet(DESCRIPTOR),
            W::Call(word(key, linker)),
            W::LocalGet(SCRATCH),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
            W::LocalGet(SCRATCH),
            W::Call(virtual_call(PROP, key, "()Z", linker)?),
            W::End,
            W::Call(boxed),
            W::Call(set_value),
        ]);
    }
    enumeration_values(set_value, linker, code)
}

// The descriptor API expects one triple (field name, boxed value, source
// expression) per constant. Resolve against the accessor's declaring class.
fn enumeration_values<R: Read + Seek>(
    set_value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::exceptions;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    // Discovery has already selected both methods, so these locals are free.
    const NAMES: u32 = INTERFACES;
    const OUTPUT: u32 = CLASS_CURSOR;
    const FIELD: u32 = TYPE;
    const EXPR: u32 = WRITE_TYPE;
    code.extend([
        W::RefNull(NULL_REF),
        W::LocalSet(OUTPUT),
        W::LocalGet(SCRATCH),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(SCRATCH),
        W::Call(virtual_call(
            PROP,
            "enumerationValues",
            "()[Ljava/lang/String;",
            linker,
        )?),
        W::LocalTee(NAMES),
        cast(strings),
        W::ArrayLen,
        W::LocalTee(COUNT),
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(COUNT),
        W::I32Const(3),
        W::I32Mul,
        W::ArrayNewDefault(array),
        W::LocalSet(OUTPUT),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Loop(BlockType::Empty),
        W::LocalGet(NAMES),
        cast(strings),
        W::LocalGet(INDEX),
        W::ArrayGet(strings),
        W::LocalTee(EXPR),
        W::LocalTee(NAME),
        W::I32Const(46),
        W::Call(virtual_call(
            Builtin::String,
            "lastIndexOf",
            "(I)I",
            linker,
        )?),
        W::LocalTee(PREFIX),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(EXPR),
        W::LocalGet(PREFIX),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(NAME),
        W::LocalGet(EXPR),
        W::I32Const(0),
        W::LocalGet(PREFIX),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            linker,
        )?),
        W::Call(call(
            OBJECT,
            Builtin::Class,
            "forName",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            linker,
        )?),
        W::Else,
        W::LocalGet(METHOD),
        W::Call(virtual_call(
            Builtin::Method,
            "getDeclaringClass",
            GET_CLASS,
            linker,
        )?),
        W::End,
        W::LocalGet(NAME),
        W::Call(virtual_call(
            Builtin::Class,
            "getField",
            "(Ljava/lang/String;)Ljava/lang/reflect/Field;",
            linker,
        )?),
        W::LocalTee(FIELD),
        W::Call(virtual_call(Builtin::Field, "getModifiers", "()I", linker)?),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::I32Eqz,
        W::LocalGet(DESCRIPTOR),
        W::Call(virtual_call(
            PROPERTY,
            "getPropertyType",
            GET_CLASS,
            linker,
        )?),
        W::LocalGet(FIELD),
        W::Call(virtual_call(Builtin::Field, "getType", GET_CLASS, linker)?),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            ASSIGNABLE,
            linker,
        )?),
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::LocalSet(OUTPUT),
        W::Br(4),
        W::End,
    ]);
    for (index, local) in [NAME, FIELD, EXPR].into_iter().enumerate() {
        code.extend([
            W::LocalGet(OUTPUT),
            cast(array),
            W::LocalGet(INDEX),
            W::I32Const(3),
            W::I32Mul,
            W::I32Const(index as i32),
            W::I32Add,
            W::LocalGet(local),
        ]);
        if local == FIELD {
            code.extend([
                W::RefNull(NULL_REF),
                W::Call(virtual_call(Builtin::Field, "get", MAP_GET, linker)?),
            ]);
        }
        code.push(W::ArraySet(array));
    }
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(INDEX),
        W::LocalGet(COUNT),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(SCRATCH),
        W::RefTestNonNull(HeapType::Concrete(
            linker.classes.load_builtin(Builtin::Exception),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(SCRATCH),
        W::Throw(exceptions::TAG),
        W::End,
        W::RefNull(NULL_REF),
        W::LocalSet(OUTPUT),
        W::End,
        W::End,
        W::End,
        W::LocalGet(DESCRIPTOR),
        W::Call(word("enumerationValues", linker)),
        W::LocalGet(OUTPUT),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::Else,
        W::LocalGet(OUTPUT),
        W::End,
        W::Call(set_value),
    ]);
    Ok(())
}
