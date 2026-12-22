//! Lazy event discovery. The property path stores just the stop class and cache slot.
use super::*;

pub(super) const LISTENER: u32 = feature::FIELDS.len() as u32;
pub(super) const ADD: u32 = LISTENER + 1;
pub(super) const REMOVE: u32 = ADD + 1;
pub(super) const GET: u32 = REMOVE + 1;
pub(super) const UNICAST: u32 = GET + 1;
pub(super) const DEFAULT: u32 = UNICAST + 1;

// Iterate public instance methods with one parameter assignable to the required base.
fn candidates<R: Read + Seek>(
    base: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/reflect/Method;")?;
    let types = linker.classes.load("[Ljava/lang/Class;")?;
    use crate::wasm::bytecode::reflection::BeanMethods;
    let methods = linker.bean_methods(match base {
        EventListener => BeanMethods::EventSets,
        EventObject => BeanMethods::Callbacks,
        _ => unreachable!(),
    })?;
    let base = linker.classes.load_builtin(Builtin::Beans(base));
    construct(LIST, RESULT, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(methods),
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

pub(super) fn listeners<R: Read + Seek>(
    class: u32,
    descriptors: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend(get(class, CONSTRUCTED, 0));
    code.push(W::If(BlockType::Empty));
    code.extend(get(
        class,
        if descriptors {
            EXPLICIT_DESCS
        } else {
            EXPLICIT_METHODS
        },
        0,
    ));
    if descriptors {
        code.extend([
            W::LocalTee(METHOD),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            W::LocalGet(METHOD),
            W::Call(linker.object_clone()),
            W::End,
        ]);
    }
    code.extend([W::Return, W::End]);
    code.extend(get(class, LISTENER, 0));
    code.push(W::LocalSet(0));
    candidates(EventObject, linker, code)?;
    if descriptors {
        method_descriptor(class, linker, code)?;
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
    let find = linker.find_bean_method();
    let array = linker.classes.load("[Ljava/lang/Class;")?;
    let owner = virtual_call(Builtin::Method, "getDeclaringClass", GET_CLASS, linker)?;
    let returns = virtual_call(Builtin::Method, "getReturnType", GET_CLASS, linker)?;
    let flags = virtual_call(Builtin::Method, "getModifiers", "()I", linker)?;
    let void = linker.primitive_mirror(Primitive::Void).1;
    begin_descriptors(class, 3, linker, code)?;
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
        W::LocalGet(CANDIDATES),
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
        W::LocalGet(CANDIDATES),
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
    end_descriptors(class, 3, "[Ljava/beans/EventSetDescriptor;", linker, code)
}

pub(super) const EXPLICIT_METHODS: u32 = DEFAULT + 1;
pub(super) const EXPLICIT_DESCS: u32 = DEFAULT + 2;
pub(super) const CONSTRUCTED: u32 = DEFAULT + 3;

pub(super) const SHORT: &str =
    "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/Class;Ljava/lang/String;)V";
pub(super) const NAMED: &str = "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/Class;[Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
pub(super) const NAMED_GET: &str = "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/Class;[Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
pub(super) const EXPLICIT: &str = "(Ljava/lang/String;Ljava/lang/Class;[Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;)V";
pub(super) const EXPLICIT_GET: &str = "(Ljava/lang/String;Ljava/lang/Class;[Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;)V";
pub(super) const WITH_DESCRIPTORS: &str = "(Ljava/lang/String;Ljava/lang/Class;[Ljava/beans/MethodDescriptor;Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;)V";

fn delegate<R: Read + Seek>(class: u32, desc: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    let target = reference(Builtin::Beans(EventSetDescriptor), "<init>", desc);
    Ok(W::Call(
        l.construct(class, &target, class, class)?
            .expect("EventSetDescriptor overload"),
    ))
}

pub(super) fn init<R: Read + Seek>(
    class: u32,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match desc {
        NAMED | EXPLICIT => {
            let n = if desc == NAMED { 7 } else { 6 };
            c.extend((0..n).map(W::LocalGet));
            c.extend([
                W::RefNull(NULL_REF),
                delegate(
                    class,
                    if desc == NAMED {
                        NAMED_GET
                    } else {
                        EXPLICIT_GET
                    },
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        SHORT => short(class, l, c),
        NAMED_GET => named(class, l, c),
        _ => explicit(class, desc == WITH_DESCRIPTORS, l, c),
    }
}

fn short<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(3, l, c);
    let get_name = virtual_call(Builtin::Class, "getName", GET_STRING, l)?;
    c.extend([
        W::LocalGet(3),
        W::Call(get_name),
        W::LocalTee(5),
        W::LocalGet(5),
        W::I32Const(46),
        W::Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(5),
    ]);
    c.extend((0..5).map(W::LocalGet));
    c.push(W::ArrayNewFixed {
        array_type_index: l.classes.load("[Ljava/lang/String;")?,
        array_size: 1,
    });
    for prefix in ["add", "remove", "get"] {
        c.extend([
            W::Call(word(prefix, l)),
            W::LocalGet(5),
            W::Call(l.concatenate_strings(2)),
        ]);
    }
    c.extend([
        W::Call(word("s", l)),
        W::Call(l.concatenate_strings(2)),
        delegate(class, NAMED_GET, l)?,
        W::LocalGet(2),
        W::Call(word("vetoableChange", l)),
        W::Call(virtual_call(Builtin::String, "equals", EQUALS, l)?),
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(2),
        W::Else,
    ]);
    lookup::prefixed_name("", 2, l, c)?;
    c.extend([
        W::End,
        W::Call(word("Event", l)),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(5),
    ]);
    c.extend(get(class, EXPLICIT_METHODS, 0));
    let methods = l.classes.load("[Ljava/lang/reflect/Method;")?;
    let types = l.classes.load("[Ljava/lang/Class;")?;
    c.extend([
        cast(methods),
        W::I32Const(0),
        W::ArrayGet(methods),
        W::Call(virtual_call(
            Builtin::Method,
            "getParameterTypes",
            PARAMETERS,
            l,
        )?),
        cast(types),
        W::I32Const(0),
        W::ArrayGet(types),
        W::Call(get_name),
        W::LocalGet(5),
        W::Call(virtual_call(Builtin::String, "endsWith", STARTS, l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("Method \"", l)),
        W::LocalGet(4),
        W::Call(word("\" should have argument \"", l)),
        W::LocalGet(5),
        W::Call(word("\"", l)),
        W::Call(l.concatenate_strings(5)),
        W::LocalSet(5),
    ]);
    crate::wasm::bytecode::exceptions::throw_new_with_message(
        l.exception(Builtin::Beans(IntrospectionException)),
        W::LocalGet(5),
        c,
    );
    c.push(W::End);
    Ok(vec![PAYLOAD])
}

fn named<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for i in 1..=4 {
        nonnull(i, l, c);
    }
    let methods = l.classes.load("[Ljava/lang/reflect/Method;")?;
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let find = call(class, INTROSPECTOR, "findMethod", lookup::FIND, l)?;
    c.extend([
        W::LocalGet(4),
        cast(strings),
        W::ArrayLen,
        W::ArrayNewDefault(methods),
        W::LocalSet(8),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(9),
        W::LocalGet(4),
        cast(strings),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(4),
        cast(strings),
        W::LocalGet(9),
        W::ArrayGet(strings),
        W::LocalSet(10),
    ]);
    nonnull(10, l, c);
    c.extend([W::LocalGet(8), cast(methods), W::LocalGet(9)]);
    required(find, 3, 10, l, c)?;
    c.extend([
        W::ArraySet(methods),
        W::LocalGet(9),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(9),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(8),
    ]);
    for local in [5, 6] {
        c.extend([
            W::LocalGet(local),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
        ]);
        required(find, 1, local, l, c)?;
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(7),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(1),
        W::LocalGet(7),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::Call(find),
        W::End,
        delegate(class, EXPLICIT_GET, l)?,
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}

fn required<R: Read + Seek>(
    find: u32,
    owner: u32,
    name: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(owner),
        W::LocalGet(name),
        W::I32Const(1),
        W::RefNull(NULL_REF),
        W::Call(find),
        W::LocalTee(11),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(11),
        W::Call(virtual_call(Builtin::Method, "getModifiers", "()I", l)?),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::End,
        W::If(BlockType::Empty),
        W::Call(word("Method not found: ", l)),
        W::LocalGet(name),
        W::Call(word(" on class ", l)),
        W::LocalGet(owner),
        W::Call(virtual_call(Builtin::Class, "getName", GET_STRING, l)?),
        W::Call(l.concatenate_strings(4)),
        W::LocalSet(11),
    ]);
    crate::wasm::bytecode::exceptions::throw_new_with_message(
        l.exception(Builtin::Beans(IntrospectionException)),
        W::LocalGet(11),
        c,
    );
    c.extend([W::End, W::LocalGet(11)]);
    Ok(())
}

// Method[] is retained by identity. MethodDescriptor[] is shallow-cloned
// on entry and on each read, preserving custom descriptor metadata.
fn explicit<R: Read + Seek>(
    class: u32,
    descriptors: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Beans(FeatureDescriptor),
            "setName",
            SET_STRING,
            l,
        )?),
    ]);
    for (field, local) in [(LISTENER, 2), (ADD, 4), (REMOVE, 5)] {
        c.extend(set(class, field, W::LocalGet(local)));
    }
    if !descriptors {
        c.extend(set(class, GET, W::LocalGet(6)));
    }
    for field in [DEFAULT, CONSTRUCTED] {
        c.extend(set(class, field, W::I32Const(1)));
    }
    c.extend([
        W::LocalGet(3),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    let methods = l.classes.load("[Ljava/lang/reflect/Method;")?;
    let descs = l.classes.load("[Ljava/beans/MethodDescriptor;")?;
    let (src, dst, source, target) = if descriptors {
        (descs, methods, EXPLICIT_DESCS, EXPLICIT_METHODS)
    } else {
        (methods, descs, EXPLICIT_METHODS, EXPLICIT_DESCS)
    };
    if descriptors {
        c.extend([W::LocalGet(3), W::Call(l.object_clone()), W::LocalSet(3)]);
    }
    c.extend(set(class, source, W::LocalGet(3)));
    c.extend([
        W::LocalGet(3),
        cast(src),
        W::ArrayLen,
        W::ArrayNewDefault(dst),
        W::LocalSet(7),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(8),
        W::LocalGet(3),
        cast(src),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(7),
        cast(dst),
        W::LocalGet(8),
    ]);
    let owner = Builtin::Beans(MethodDescriptor);
    if descriptors {
        c.extend([
            W::LocalGet(3),
            cast(src),
            W::LocalGet(8),
            W::ArrayGet(src),
            W::LocalSet(9),
        ]);
        nonnull(9, l, c);
        c.extend([
            W::LocalGet(9),
            W::Call(virtual_call(owner, "getMethod", GET_METHOD, l)?),
        ]);
    } else {
        let ty = l.builtin_instance(owner);
        let init = l
            .construct(
                class,
                &reference(owner, "<init>", "(Ljava/lang/reflect/Method;)V"),
                ty,
                ty,
            )?
            .expect("MethodDescriptor constructor");
        c.extend([
            W::StructNewDefault(ty),
            W::LocalTee(9),
            W::LocalGet(3),
            cast(src),
            W::LocalGet(8),
            W::ArrayGet(src),
            W::Call(init),
            W::LocalGet(9),
        ]);
    }
    c.extend([
        W::ArraySet(dst),
        W::LocalGet(8),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(8),
        W::Br(0),
        W::End,
        W::End,
    ]);
    c.extend(set(class, target, W::LocalGet(7)));
    let mut locals = vec![PAYLOAD; 1 + usize::from(descriptors)];
    locals.extend([ValType::I32, PAYLOAD]);
    Ok(locals)
}
