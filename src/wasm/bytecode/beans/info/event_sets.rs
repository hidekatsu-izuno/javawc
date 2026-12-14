//! Lazy event discovery. The property path stores just the stop class and cache slot.
use super::*;

pub(super) const LISTENER: u32 = feature::FIELDS.len() as u32;
pub(super) const ADD: u32 = LISTENER + 1;
pub(super) const REMOVE: u32 = ADD + 1;
pub(super) const GET: u32 = REMOVE + 1;
pub(super) const UNICAST: u32 = GET + 1;
pub(super) const DEFAULT: u32 = UNICAST + 1;

fn finish<R: Read + Seek>(
    array: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let ty = linker.classes.load(array)?;
    code.extend([
        W::LocalGet(RESULT),
        W::I32Const(0),
        W::ArrayNewDefault(ty),
        W::Call(virtual_call(
            LIST,
            "toArray",
            "([Ljava/lang/Object;)[Ljava/lang/Object;",
            linker,
        )?),
    ]);
    Ok(())
}

// Iterate public instance methods with one parameter assignable to the required base.
fn candidates<R: Read + Seek>(
    base: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/reflect/Method;")?;
    let types = linker.classes.load("[Ljava/lang/Class;")?;
    let base = linker.classes.load_builtin(Builtin::Beans(base));
    construct(LIST, RESULT, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Class, "getMethods", METHODS, linker)?),
        W::LocalTee(CANDIDATES),
        cast(array),
        W::ArrayLen,
        W::LocalSet(POSITION),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ARITY),
        W::LocalGet(POSITION),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(CANDIDATES),
        cast(array),
        W::LocalGet(ARITY),
        W::ArrayGet(array),
        W::LocalSet(METHOD),
        W::LocalGet(ARITY),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(ARITY),
        W::LocalGet(METHOD),
        W::Call(virtual_call(
            Builtin::Method,
            "getModifiers",
            "()I",
            linker,
        )?),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::BrIf(0),
        W::LocalGet(METHOD),
        W::Call(virtual_call(
            Builtin::Method,
            "getParameterCount",
            "()I",
            linker,
        )?),
        W::I32Const(1),
        W::I32Ne,
        W::BrIf(0),
        W::Call(linker.class_mirror(base).1),
        W::LocalGet(METHOD),
        W::Call(virtual_call(
            Builtin::Method,
            "getParameterTypes",
            PARAMETERS,
            linker,
        )?),
        cast(types),
        W::I32Const(0),
        W::ArrayGet(types),
        W::LocalTee(TYPE),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            ASSIGNABLE,
            linker,
        )?),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    Ok(())
}

fn append<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(RESULT),
        W::LocalGet(local),
        W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(super) fn listeners<R: Read + Seek>(
    class: u32,
    descriptors: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend(get(class, LISTENER, 0));
    code.push(W::LocalSet(0));
    candidates(EventObject, linker, code)?;
    if descriptors {
        let owner = Builtin::Beans(MethodDescriptor);
        let ty = linker.builtin_instance(owner);
        let init = linker
            .construct(
                class,
                &reference(owner, "<init>", "(Ljava/lang/reflect/Method;)V"),
                ty,
                ty,
            )?
            .expect("MethodDescriptor constructor");
        code.extend([
            W::StructNewDefault(ty),
            W::LocalTee(DESCRIPTOR),
            W::LocalGet(METHOD),
            W::Call(init),
        ]);
        append(DESCRIPTOR, linker, code)?;
        finish("[Ljava/beans/MethodDescriptor;", linker, code)?;
    } else {
        append(METHOD, linker, code)?;
        finish("[Ljava/lang/reflect/Method;", linker, code)?;
    }
    Ok(discovery_locals(1))
}

pub(super) fn discover_events<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let event = linker.builtin_instance(Builtin::Beans(EventSetDescriptor));
    let concat = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let ends = virtual_call(Builtin::String, "endsWith", STARTS, linker)?;
    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
    let find = call(class, INTROSPECTOR, "findMethod", lookup::FIND, linker)?;
    let array = linker.classes.load("[Ljava/lang/Class;")?;
    let owner = virtual_call(Builtin::Method, "getDeclaringClass", GET_CLASS, linker)?;
    let returns = virtual_call(Builtin::Method, "getReturnType", GET_CLASS, linker)?;
    let flags = virtual_call(Builtin::Method, "getModifiers", "()I", linker)?;
    let void = linker.primitive_mirror(Primitive::Void).1;
    code.extend(get(class, 3, 0));
    code.extend([
        W::LocalTee(RESULT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::LocalSet(INFO),
    ]);
    code.extend(get(class, 2, 0));
    code.push(W::LocalSet(STOP));
    code.extend(get(class, 1, 0));
    code.extend([
        W::Call(virtual_call(
            Builtin::Beans(BeanDescriptor),
            "getBeanClass",
            GET_CLASS,
            linker,
        )?),
        W::LocalSet(0),
    ]);
    candidates(EventListener, linker, code)?;
    code.extend([
        W::LocalGet(METHOD),
        W::Call(returns),
        W::Call(void),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(METHOD),
        W::Call(virtual_call(
            Builtin::Method,
            "getName",
            GET_STRING,
            linker,
        )?),
        W::LocalTee(NAME),
        W::Call(word("add", linker)),
        W::Call(virtual_call(Builtin::String, "startsWith", STARTS, linker)?),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(NAME),
        W::Call(word("Listener", linker)),
        W::Call(ends),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(TYPE),
        W::Call(virtual_call(Builtin::Class, "getName", GET_STRING, linker)?),
        W::LocalGet(NAME),
        W::I32Const(3),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            linker,
        )?),
        W::LocalTee(KEY),
        W::Call(ends),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(METHOD),
        W::Call(owner),
        W::LocalSet(SCRATCH),
    ]);
    included(linker, code)?;
    code.extend([
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(0),
        W::Call(word("remove", linker)),
        W::LocalGet(KEY),
        W::Call(concat),
        W::I32Const(1),
        W::LocalGet(TYPE),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 1,
        },
        W::Call(find),
        W::LocalTee(READER),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(READER),
        W::Call(flags),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::BrIf(0),
        W::LocalGet(READER),
        W::Call(returns),
        W::Call(void),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(READER),
        W::Call(owner),
        W::LocalSet(SCRATCH),
    ]);
    included(linker, code)?;
    code.extend([
        W::I32Eqz,
        W::BrIf(0),
        W::StructNewDefault(event),
        W::LocalTee(DESCRIPTOR),
        W::LocalGet(KEY),
        W::I32Const(0),
        W::LocalGet(KEY),
        W::Call(length),
        W::I32Const(8),
        W::I32Sub,
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            linker,
        )?),
        W::Call(call(
            class,
            INTROSPECTOR,
            "decapitalize",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Beans(FeatureDescriptor),
            "setName",
            SET_STRING,
            linker,
        )?),
        W::LocalGet(DESCRIPTOR),
        cast(event),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: event,
            field_index: DEFAULT,
        },
        W::LocalGet(METHOD),
        W::LocalSet(WRITER),
        W::LocalGet(DESCRIPTOR),
        cast(event),
    ]);
    declares(
        Builtin::BeanContext(crate::wasm::bytecode::beancontext::Class::TooManyListenersException),
        linker,
        code,
    )?;
    code.push(W::StructSet {
        struct_type_index: event,
        field_index: UNICAST,
    });
    for (field, local) in [(LISTENER, TYPE), (ADD, METHOD), (REMOVE, READER)] {
        code.extend([
            W::LocalGet(DESCRIPTOR),
            cast(event),
            W::LocalGet(local),
            W::StructSet {
                struct_type_index: event,
                field_index: field,
            },
        ]);
    }
    // The optional getter must return an array of this exact listener type.
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(0),
        W::Call(word("get", linker)),
        W::LocalGet(KEY),
        W::Call(concat),
        W::Call(word("s", linker)),
        W::Call(concat),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::Call(find),
        W::LocalTee(READ_TYPE),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(READ_TYPE),
        W::Call(flags),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::BrIf(0),
        W::LocalGet(READ_TYPE),
        W::Call(returns),
        W::Call(virtual_call(
            Builtin::Class,
            "getComponentType",
            GET_CLASS,
            linker,
        )?),
        W::LocalGet(TYPE),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(READ_TYPE),
        W::Call(owner),
        W::LocalSet(SCRATCH),
    ]);
    included(linker, code)?;
    code.extend([
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(DESCRIPTOR),
        cast(event),
        W::LocalGet(READ_TYPE),
        W::StructSet {
            struct_type_index: event,
            field_index: GET,
        },
        W::End,
    ]);
    append(DESCRIPTOR, linker, code)?;
    code.extend([W::LocalGet(INFO), cast(class)]);
    finish("[Ljava/beans/EventSetDescriptor;", linker, code)?;
    code.extend([
        W::LocalTee(RESULT),
        W::StructSet {
            struct_type_index: class,
            field_index: 3,
        },
        W::LocalGet(RESULT),
    ]);
    Ok(discovery_locals(1))
}
