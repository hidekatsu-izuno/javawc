//! Source-style text for erased and generic executable signatures.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::generic::types::Class as Generic;
use crate::java::classfile::{ABSTRACT, FINAL, MethodRef, PRIVATE, PROTECTED, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    Body, Signature, Value,
    builder::TextBuilder,
    classes::OBJECT,
    concat::word,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    language,
    link::{Linker, NULL_REF},
};

const FLAGS: u32 = 2;
const OWNER: u32 = 3;
const TYPES: u32 = 4;
const COUNT: u32 = 5;
const INDEX: u32 = 6;
const VARARGS: u32 = 7;
const NAME: u32 = 8;
const BOUNDS: u32 = 9;
const BOUND_COUNT: u32 = 10;
const BOUND_INDEX: u32 = 11;
const VISIBILITY: i32 = (PUBLIC | PRIVATE | PROTECTED) as i32;
const STRING: &str = "()Ljava/lang/String;";
const CLASS: &str = "()Ljava/lang/Class;";
const CLASSES: &str = "()[Ljava/lang/Class;";
const TYPE: &str = "()Ljava/lang/reflect/Type;";
const TYPE_ARRAY: &str = "()[Ljava/lang/reflect/Type;";
const TYPE_VARIABLES: &str = "()[Ljava/lang/reflect/TypeVariable;";
const MODIFIER: Builtin = Builtin::Language(language::Class::ReflectModifier);

pub(in crate::wasm::bytecode) fn emit_field<R: Read + Seek>(
    generic: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let flags = virtual_call(Builtin::Field, "getModifiers", "()I", linker)?;
    let format = modifier("toString", "(I)Ljava/lang/String;", linker)?;
    let type_name = virtual_call(
        Builtin::Generic(Generic::Type),
        "getTypeName",
        STRING,
        linker,
    )?;
    let field_type = if generic {
        virtual_call(Builtin::Field, "getGenericType", TYPE, linker)?
    } else {
        virtual_call(Builtin::Field, "getType", CLASS, linker)?
    };
    let owner = virtual_call(Builtin::Field, "getDeclaringClass", CLASS, linker)?;
    let class_name = virtual_call(Builtin::Class, "getName", STRING, linker)?;
    let field_name = virtual_call(Builtin::Field, "getName", STRING, linker)?;
    let builder = TextBuilder::start(1, linker, &mut code)?;
    code.extend([W::LocalGet(0), W::Call(flags), W::LocalSet(FLAGS)]);
    append_modifiers(&builder, -1, format, linker, &mut code);
    builder.append(
        [W::LocalGet(0), W::Call(field_type), W::Call(type_name)],
        &mut code,
    );
    builder.append([W::Call(word(" ", linker))], &mut code);
    builder.append(
        [W::LocalGet(0), W::Call(owner), W::Call(class_name)],
        &mut code,
    );
    builder.append([W::Call(word(".", linker))], &mut code);
    builder.append([W::LocalGet(0), W::Call(field_name)], &mut code);
    builder.finish(&mut code);
    code.push(W::End);
    Ok(Body::new([PAYLOAD, ValType::I32], code))
}

pub(in crate::wasm::bytecode) fn missing_executable<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const BUILDER: u32 = 3;
    const PARAMETER_INDEX: u32 = 4;
    const PARAMETER: u32 = 5;
    let class = linker.builtin_instance(Builtin::Class);
    let string = linker.runtime_string();
    let parameters = linker.classes.load("[Ljava/lang/Class;")?;
    let heap = HeapType::Concrete(parameters);
    let get_name = virtual_call(Builtin::Class, "getName", STRING, linker)?;
    let mut code = Vec::new();
    let builder = TextBuilder::start(BUILDER, linker, &mut code)?;
    builder.append([W::LocalGet(0), W::Call(get_name)], &mut code);
    builder.append([W::Call(word(".", linker))], &mut code);
    builder.append(
        [
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word("<init>", linker)),
            W::Else,
            W::LocalGet(1),
            W::End,
        ],
        &mut code,
    );
    builder.append([W::Call(word("(", linker))], &mut code);
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
        W::BrIf(0),
        W::Loop(BlockType::Empty),
        W::LocalGet(PARAMETER_INDEX),
        W::LocalGet(2),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(PARAMETER_INDEX),
        W::If(BlockType::Empty),
    ]);
    let separator = if linker.classes.target_release() <= 11 {
        ", "
    } else {
        ","
    };
    builder.append([W::Call(word(separator, linker))], &mut code);
    code.push(W::End);
    builder.append(
        [
            W::LocalGet(2),
            W::RefCastNonNull(heap),
            W::LocalGet(PARAMETER_INDEX),
            W::ArrayGet(parameters),
            W::LocalTee(PARAMETER),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word("null", linker)),
            W::Else,
            W::LocalGet(PARAMETER),
            W::Call(get_name),
            W::End,
        ],
        &mut code,
    );
    code.extend([
        W::LocalGet(PARAMETER_INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(PARAMETER_INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    builder.append([W::Call(word(")", linker))], &mut code);
    builder.finish(&mut code);
    code.push(W::LocalSet(PARAMETER));
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::NoSuchMethodException),
        W::RefNull(NULL_REF),
        W::LocalGet(PARAMETER),
        false,
    ));
    code.push(W::Throw(TAG));
    code.push(W::End);
    Ok((
        Signature {
            params: vec![
                Value::Ref(class),
                Value::Ref(string),
                Value::Ref(parameters),
            ],
            result: None,
        },
        Body::new([PAYLOAD, ValType::I32, PAYLOAD], code),
    ))
}

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    generic: bool,
    constructor: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let receiver = if constructor {
        Builtin::ReflectConstructor
    } else {
        Builtin::Method
    };
    let get =
        |name, descriptor, linker: &mut Linker<R>| virtual_call(receiver, name, descriptor, linker);
    let flags = get("getModifiers", "()I", linker)?;
    let owner = get("getDeclaringClass", CLASS, linker)?;
    let (parameters, exceptions, type_class) = if generic {
        (
            get("getGenericParameterTypes", TYPE_ARRAY, linker)?,
            get("getGenericExceptionTypes", TYPE_ARRAY, linker)?,
            Builtin::Generic(Generic::Type),
        )
    } else {
        (
            get("getParameterTypes", CLASSES, linker)?,
            get("getExceptionTypes", CLASSES, linker)?,
            Builtin::Class,
        )
    };
    // Generic queries can return a covariant Class[] for erased signatures.
    let array = linker
        .classes
        .reference_array()
        .expect("reflection type array storage");
    let type_name = virtual_call(type_class, "getTypeName", STRING, linker)?;
    let class_name = virtual_call(Builtin::Class, "getTypeName", STRING, linker)?;
    let method_modifiers = modifier(
        if constructor {
            "constructorModifiers"
        } else {
            "methodModifiers"
        },
        "()I",
        linker,
    )?;
    let modifier_text = modifier("toString", "(I)Ljava/lang/String;", linker)?;
    if generic {
        exceptions::open_catch(&mut code);
    }
    let builder = TextBuilder::start(1, linker, &mut code)?;

    code.extend([
        W::LocalGet(0),
        W::Call(owner),
        W::LocalSet(OWNER),
        W::LocalGet(0),
        W::Call(flags),
        W::Call(method_modifiers),
        W::I32And,
        W::LocalSet(FLAGS),
    ]);
    if !constructor {
        let is_interface = virtual_call(Builtin::Class, "isInterface", "()Z", linker)?;
        default_test(
            [W::LocalGet(FLAGS)],
            [W::LocalGet(OWNER), W::Call(is_interface)],
            &mut code,
        );
        code.push(W::If(BlockType::Empty));
        append_modifiers(&builder, VISIBILITY, modifier_text, linker, &mut code);
        builder.append([W::Call(word("default ", linker))], &mut code);
        append_modifiers(&builder, !VISIBILITY, modifier_text, linker, &mut code);
        code.push(W::Else);
    }
    append_modifiers(&builder, -1, modifier_text, linker, &mut code);
    if !constructor {
        code.push(W::End);
    }

    if generic {
        let variables = get("getTypeParameters", TYPE_VARIABLES, linker)?;
        append_variables(
            &builder,
            [W::LocalGet(0), W::Call(variables)],
            "> ",
            array,
            type_name,
            linker,
            &mut code,
        )?;
    }
    if !constructor {
        let return_type = if generic {
            get("getGenericReturnType", TYPE, linker)?
        } else {
            get("getReturnType", CLASS, linker)?
        };
        builder.append(
            [W::LocalGet(0), W::Call(return_type), W::Call(type_name)],
            &mut code,
        );
        builder.append([W::Call(word(" ", linker))], &mut code);
    }
    builder.append([W::LocalGet(OWNER), W::Call(class_name)], &mut code);
    if !constructor {
        let method_name = get("getName", STRING, linker)?;
        builder.append([W::Call(word(".", linker))], &mut code);
        builder.append([W::LocalGet(0), W::Call(method_name)], &mut code);
    }
    if generic {
        let is_varargs = get("isVarArgs", "()Z", linker)?;
        code.extend([W::LocalGet(0), W::Call(is_varargs), W::LocalSet(VARARGS)]);
    }
    builder.append([W::Call(word("(", linker))], &mut code);
    load_types(parameters, array, &mut code);
    append_types(&builder, array, type_name, generic, linker, &mut code)?;
    builder.append([W::Call(word(")", linker))], &mut code);
    load_types(exceptions, array, &mut code);
    code.extend([W::LocalGet(COUNT), W::If(BlockType::Empty)]);
    builder.append([W::Call(word(" throws ", linker))], &mut code);
    append_types(&builder, array, type_name, false, linker, &mut code)?;
    code.push(W::End);
    builder.finish(&mut code);
    let mut locals = vec![
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ];
    if generic {
        code.push(W::Return);
        exceptions::close_catch(&mut code);
        let throwable = linker.classes.load_builtin(Builtin::Exception);
        let text = virtual_call(Builtin::Exception, "toString", STRING, linker)?;
        code.extend([
            W::LocalTee(NAME),
            W::RefTestNonNull(HeapType::Concrete(throwable)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(NAME),
            W::Throw(TAG),
            W::End,
            W::Call(word("<", linker)),
            W::LocalGet(NAME),
            W::Call(text),
            W::Call(word(">", linker)),
            W::Call(linker.concatenate_strings(3)),
        ]);
        locals.extend([ValType::I32, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]);
    }
    code.push(W::End);
    Ok(Body::new(locals, code))
}

pub(in crate::wasm::bytecode) fn class_generic<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const DEPTH: u32 = VARARGS;
    let release = linker.classes.target_release();
    let query = |method, descriptor, linker: &mut Linker<R>| {
        virtual_call(Builtin::Class, method, descriptor, linker)
    };
    let name = query("getName", STRING, linker)?;
    let is_primitive = query("isPrimitive", "()Z", linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(is_primitive),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(name),
        W::Return,
        W::End,
    ]);
    let builder = TextBuilder::start(1, linker, &mut code)?;
    code.extend([W::LocalGet(0), W::LocalSet(OWNER)]);
    if release >= 11 {
        let component = query("getComponentType", CLASS, linker)?;
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(OWNER),
            W::Call(component),
            W::LocalTee(NAME),
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(NAME),
            W::LocalSet(OWNER),
            W::LocalGet(DEPTH),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(DEPTH),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(DEPTH),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
    }
    let class_modifiers = modifier("classModifiers", "()I", linker)?;
    let modifier_text = modifier("toString", "(I)Ljava/lang/String;", linker)?;
    let flags = query("getModifiers", "()I", linker)?;
    let array = linker
        .classes
        .reference_array()
        .expect("reflection type array storage");
    code.extend([
        W::LocalGet(0),
        W::Call(flags),
        W::Call(class_modifiers),
        W::I32And,
        W::LocalSet(FLAGS),
    ]);
    append_modifiers(&builder, -1, modifier_text, linker, &mut code);
    if release >= 25 {
        append_sealing(&builder, array, linker, &mut code)?;
    }
    let annotation = query("isAnnotation", "()Z", linker)?;
    code.extend([W::LocalGet(0), W::Call(annotation), W::If(BlockType::Empty)]);
    builder.append([W::Call(word("@", linker))], &mut code);
    code.push(W::End);
    let mut choices = vec![("isInterface", "interface "), ("isEnum", "enum ")];
    if release >= 17 {
        choices.push(("isRecord", "record "));
    }
    for (predicate, keyword) in &choices {
        code.extend([
            W::LocalGet(0),
            W::Call(query(predicate, "()Z", linker)?),
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word(keyword, linker)),
            W::Else,
        ]);
    }
    code.push(W::Call(word("class ", linker)));
    code.extend(std::iter::repeat_n(W::End, choices.len()));
    code.push(W::LocalSet(NAME));
    builder.append([W::LocalGet(NAME)], &mut code);
    if release >= 11 {
        code.push(W::End);
    }
    builder.append([W::LocalGet(OWNER), W::Call(name)], &mut code);
    let variables = query("getTypeParameters", TYPE_VARIABLES, linker)?;
    let type_name = virtual_call(
        Builtin::Generic(Generic::Type),
        "getTypeName",
        STRING,
        linker,
    )?;
    append_variables(
        &builder,
        [W::LocalGet(OWNER), W::Call(variables)],
        ">",
        array,
        type_name,
        linker,
        &mut code,
    )?;
    if release >= 11 {
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(DEPTH),
            W::I32Eqz,
            W::BrIf(1),
        ]);
        builder.append([W::Call(word("[]", linker))], &mut code);
        code.extend([
            W::LocalGet(DEPTH),
            W::I32Const(1),
            W::I32Sub,
            W::LocalSet(DEPTH),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    builder.finish(&mut code);
    code.push(W::End);
    Ok(Body::new(
        [
            PAYLOAD,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
        ],
        code,
    ))
}

fn append_sealing<R: Read + Seek>(
    builder: &TextBuilder,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let sealed = virtual_call(Builtin::Class, "isSealed", "()Z", linker)?;
    let parent = virtual_call(Builtin::Class, "getSuperclass", CLASS, linker)?;
    let interfaces = virtual_call(Builtin::Class, "getInterfaces", CLASSES, linker)?;
    code.extend([
        W::LocalGet(FLAGS),
        W::I32Const(i32::from(FINAL)),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(sealed),
        W::If(BlockType::Empty),
    ]);
    builder.append([W::Call(word("sealed ", linker))], code);
    code.push(W::Else);
    code.extend([
        W::Block(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::Call(parent),
        W::LocalTee(NAME),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(NAME),
        W::Call(sealed),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Br(2),
        W::End,
        W::End,
    ]);
    load_types(interfaces, array, code);
    code.push(W::Loop(BlockType::Empty));
    code.extend([
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Br(2),
        W::End,
    ]);
    code.extend(type_at(array, TYPES, INDEX));
    code.extend([
        W::Call(sealed),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Br(2),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::Unreachable,
        W::End,
        W::If(BlockType::Empty),
    ]);
    builder.append([W::Call(word("non-sealed ", linker))], code);
    code.extend([W::End, W::End, W::End]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn default_body<R: Read + Seek>(
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let flags = virtual_call(Builtin::Method, "getModifiers", "()I", linker)?;
    let owner = virtual_call(Builtin::Method, "getDeclaringClass", CLASS, linker)?;
    let interface = virtual_call(Builtin::Class, "isInterface", "()Z", linker)?;
    default_test(
        [W::LocalGet(0), W::Call(flags)],
        [W::LocalGet(0), W::Call(owner), W::Call(interface)],
        &mut code,
    );
    code.push(W::End);
    Ok(Body::new([], code))
}

fn default_test(
    modifiers: impl IntoIterator<Item = W<'static>>,
    interface: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(modifiers);
    code.extend([
        W::I32Const(i32::from(PUBLIC | ABSTRACT | STATIC)),
        W::I32And,
        W::I32Const(i32::from(PUBLIC)),
        W::I32Eq,
    ]);
    code.extend(interface);
    code.push(W::I32And);
}

fn modifier<R: Read + Seek>(name: &str, descriptor: &str, linker: &mut Linker<R>) -> Result<u32> {
    linker.call(
        OBJECT,
        &MethodRef {
            class: MODIFIER.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

fn append_modifiers<R: Read + Seek>(
    builder: &TextBuilder,
    mask: i32,
    format: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let bits = [W::LocalGet(FLAGS), W::I32Const(mask), W::I32And];
    code.extend(bits.iter().cloned());
    code.push(W::If(BlockType::Empty));
    builder.append(bits.into_iter().chain([W::Call(format)]), code);
    builder.append([W::Call(word(" ", linker))], code);
    code.push(W::End);
}

fn load_types(method: u32, array: u32, code: &mut Vec<W<'static>>) {
    load_type_array([W::LocalGet(0), W::Call(method)], array, code);
}

fn load_type_array(
    types: impl IntoIterator<Item = W<'static>>,
    array: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend(types);
    code.extend([
        W::LocalTee(TYPES),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::ArrayLen,
        W::LocalSet(COUNT),
        W::I32Const(0),
        W::LocalSet(INDEX),
    ]);
}

fn append_types<R: Read + Seek>(
    builder: &TextBuilder,
    array: u32,
    type_name: u32,
    varargs: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let item = type_at(array, TYPES, INDEX)
        .into_iter()
        .chain([W::Call(type_name)]);
    start_list(INDEX, COUNT, builder, ",", linker, code);
    if varargs {
        code.extend(item);
        code.push(W::LocalSet(NAME));
        append_vararg_name(
            builder,
            NAME,
            [
                W::LocalGet(VARARGS),
                W::LocalGet(COUNT),
                W::I32Const(1),
                W::I32Sub,
                W::LocalGet(INDEX),
                W::I32Eq,
                W::I32And,
            ],
            linker,
            code,
        )?;
    } else {
        builder.append(item, code);
    }
    end_list(INDEX, code);
    Ok(())
}

fn append_variables<R: Read + Seek>(
    builder: &TextBuilder,
    types: impl IntoIterator<Item = W<'static>>,
    closing: &'static str,
    array: u32,
    type_name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    load_type_array(types, array, code);
    code.extend([W::LocalGet(COUNT), W::If(BlockType::Empty)]);
    builder.append([W::Call(word("<", linker))], code);
    start_list(INDEX, COUNT, builder, ",", linker, code);
    builder.append(
        type_at(array, TYPES, INDEX)
            .into_iter()
            .chain([W::Call(type_name)]),
        code,
    );

    // Older OpenJDK targets print type variable names without their bounds.
    if linker.classes.target_release() >= 17 {
        let bounds = virtual_call(
            Builtin::Generic(Generic::Variable),
            "getBounds",
            TYPE_ARRAY,
            linker,
        )?;
        let object = linker.class_mirror(OBJECT).1;
        code.extend(type_at(array, TYPES, INDEX));
        code.extend([
            W::Call(bounds),
            W::LocalTee(BOUNDS),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::ArrayLen,
            W::LocalTee(BOUND_COUNT),
            W::I32Const(1),
            W::I32Eq,
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(BOUNDS),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::I32Const(0),
            W::ArrayGet(array),
            W::Call(object),
            W::RefEq,
            W::Else,
            W::I32Const(0),
            W::End,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        builder.append([W::Call(word(" extends ", linker))], code);
        code.extend([W::I32Const(0), W::LocalSet(BOUND_INDEX)]);
        start_list(BOUND_INDEX, BOUND_COUNT, builder, " & ", linker, code);
        builder.append(
            type_at(array, BOUNDS, BOUND_INDEX)
                .into_iter()
                .chain([W::Call(type_name)]),
            code,
        );
        end_list(BOUND_INDEX, code);
        code.push(W::End);
    }
    end_list(INDEX, code);
    builder.append([W::Call(word(closing, linker))], code);
    code.push(W::End);
    Ok(())
}

pub(super) fn append_vararg_name<R: Read + Seek>(
    builder: &TextBuilder,
    name: u32,
    varargs: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let suffix = virtual_call(Builtin::String, "endsWith", "(Ljava/lang/String;)Z", linker)?;
    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
    let substring = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    code.extend(varargs);
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(name),
        W::Call(word("[]", linker)),
        W::Call(suffix),
        W::Else,
        W::I32Const(0),
        W::End,
        W::If(BlockType::Empty),
    ]);
    builder.append(
        [
            W::LocalGet(name),
            W::I32Const(0),
            W::LocalGet(name),
            W::Call(length),
            W::I32Const(2),
            W::I32Sub,
            W::Call(substring),
        ],
        code,
    );
    builder.append([W::Call(word("...", linker))], code);
    code.push(W::Else);
    builder.append([W::LocalGet(name)], code);
    code.push(W::End);
    Ok(())
}

fn type_at(array: u32, local: u32, index: u32) -> [W<'static>; 4] {
    [
        W::LocalGet(local),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(index),
        W::ArrayGet(array),
    ]
}

fn start_list<R: Read + Seek>(
    index: u32,
    count: u32,
    builder: &TextBuilder,
    separator: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(index),
        W::If(BlockType::Empty),
    ]);
    builder.append([W::Call(word(separator, linker))], code);
    code.push(W::End);
}

fn end_list(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
