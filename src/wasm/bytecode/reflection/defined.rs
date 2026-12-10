//! Reflection adapters for methods of classes defined after archive linkage.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::{archive_runtime::Import, dynamic_class};

use super::{
    super::{
        Body, Signature, Value, arrays::ARRAY_HEAP, classes::OBJECT, documents, link::NULL_REF,
        standard,
    },
    Builtin, CLASS_ID, Linker, Operation, PAYLOAD, Primitive, exceptions,
    parameters::{NAME_PRESENT, VARIABLE_ARITY},
};
use crate::wasm::bytecode::arrays::Helper as ArrayHelper;

const OWNER: u32 = 3;
const NAME: u32 = 4;
const PARAMETERS: u32 = 5;
const RETURN: u32 = 6;
const MODIFIERS: u32 = 7;
const HASH: u32 = 8;

pub(in crate::wasm::bytecode) fn lookup<R: Read + Seek>(
    public: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const FLAGS: u32 = 3;
    const RESULT: u32 = 4;
    const MEMBER: u32 = 5;
    let class = linker.builtin_instance(Builtin::Class);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let parameters = linker.classes.load("[Ljava/lang/Class;")?;
    let method = linker.builtin_instance(Builtin::Method);
    let mut code = Vec::new();
    documents::nonnull(1, linker, &mut code);
    documents::field(class, CLASS_ID, 0, &mut code);
    code.extend(standard::text(1, string, chars));
    code.extend([
        W::LocalGet(2),
        W::RefCastNullable(ARRAY_HEAP),
        W::I32Const(i32::from(public)),
        W::Call(linker.import(Import::LookupDefinedMethod)),
        W::LocalSet(FLAGS),
        W::LocalSet(RESULT),
        W::LocalTee(MEMBER),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(linker.reflect_missing_executable()),
        W::Unreachable,
    ]);
    code.extend([
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::I32Const(0),
        W::ArrayNewDefault(parameters),
        W::Else,
        W::LocalGet(2),
        W::Call(linker.array_helper(ArrayHelper::Clone)),
        W::End,
        W::LocalSet(2),
    ]);
    ResolvedMethod {
        owner: 0,
        name: 1,
        parameters: 2,
        result: RESULT,
        member: MEMBER,
        flags: FLAGS,
    }
    .emit(linker, &mut code)?;
    code.push(W::End);
    let signature = Signature {
        params: vec![
            Value::Ref(class),
            Value::Ref(string),
            Value::Ref(parameters),
        ],
        result: Some(Value::Ref(method)),
    };
    Ok((signature, Body::new([ValType::I32; 3], code)))
}

struct ResolvedMethod {
    owner: u32,
    name: u32,
    parameters: u32,
    result: u32,
    member: u32,
    flags: u32,
}

impl ResolvedMethod {
    fn emit<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let class_name =
            documents::virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
        let hash = documents::virtual_call(Builtin::String, "hashCode", "()I", linker)?;
        let method = linker.builtin_instance(Builtin::Method);
        code.extend([
            W::I32Const(0),
            W::LocalGet(self.member),
            W::RefNull(NULL_REF),
            W::LocalGet(self.owner),
            W::LocalGet(self.name),
            W::LocalGet(self.parameters),
        ]);
        primitive_mirror(self.result, linker, code);
        code.extend([
            W::LocalGet(self.flags),
            W::LocalGet(self.owner),
            W::Call(class_name),
            W::Call(hash),
            W::LocalGet(self.name),
            W::Call(hash),
            W::I32Xor,
            W::StructNew(method),
        ]);
        Ok(())
    }
}

fn primitive_mirror<R: Read + Seek>(
    descriptor: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    for primitive in Primitive::VALUES.into_iter().chain([Primitive::Void]) {
        code.extend([
            W::LocalGet(descriptor),
            W::I32Const(i32::from(primitive.descriptor().as_bytes()[0])),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(linker.primitive_mirror(primitive).1),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([W::Unreachable, W::End]);
}

pub(super) struct EnclosingLocals {
    pub owner: u32,
    pub owner_id: u32,
    pub name: u32,
    pub descriptor: u32,
    pub first: u32,
}

pub(super) fn enclosing<R: Read + Seek>(
    kind: super::Kind,
    locals: EnclosingLocals,
    not_found: &[W<'static>],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let EnclosingLocals {
        owner,
        owner_id,
        name,
        descriptor,
        first,
    } = locals;
    let (parameter_descriptors, flags, result, member) = (first, first + 1, first + 2, first + 3);
    let integer_array = linker.classes.load("[I")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.push(W::LocalGet(owner_id));
    code.extend(standard::text(name, string, chars));
    code.extend(standard::text(descriptor, string, chars));
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(integer_array),
        W::Call(linker.import(Import::LookupDefinedExecutable)),
        W::LocalSet(parameter_descriptors),
        W::LocalSet(flags),
        W::LocalSet(result),
        W::LocalTee(member),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend_from_slice(not_found);
    code.push(W::End);
    let unsupported =
        exceptions::throw_new(linker.exception(Builtin::UnsupportedOperationException));
    if kind == super::Kind::Constructor {
        code.extend(unsupported);
        return Ok(vec![PAYLOAD, ValType::I32, ValType::I32, ValType::I32]);
    }
    code.extend([
        W::LocalGet(member),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    code.extend(unsupported);
    code.push(W::End);
    let (length, index, parameter, parameters) = (first + 4, first + 5, first + 6, first + 7);
    let class_array = linker.classes.load("[Ljava/lang/Class;")?;
    code.extend([
        W::LocalGet(parameter_descriptors),
        W::RefCastNonNull(HeapType::Concrete(integer_array)),
        W::ArrayLen,
        W::LocalTee(length),
        W::ArrayNewDefault(class_array),
        W::LocalSet(parameters),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(parameter_descriptors),
        W::RefCastNonNull(HeapType::Concrete(integer_array)),
        W::LocalGet(index),
        W::ArrayGet(integer_array),
        W::LocalSet(parameter),
        W::LocalGet(parameters),
        W::RefCastNonNull(HeapType::Concrete(class_array)),
        W::LocalGet(index),
    ]);
    primitive_mirror(parameter, linker, code);
    code.extend([
        W::ArraySet(class_array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    ResolvedMethod {
        owner,
        name,
        parameters,
        result,
        member,
        flags,
    }
    .emit(linker, code)?;
    code.push(W::Return);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

pub(super) fn metadata(
    method: u32,
    operation: Operation,
    clone_array: Option<u32>,
    code: &mut Vec<W<'static>>,
) {
    let field = match operation {
        Operation::Name => NAME,
        Operation::Owner => OWNER,
        Operation::ReturnType => RETURN,
        Operation::ParameterTypes | Operation::Count => PARAMETERS,
        Operation::Modifiers | Operation::TestModifier(_) => MODIFIERS,
        Operation::Hash => HASH,
        _ => return,
    };
    code.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    documents::field(method, field, 0, code);
    match operation {
        Operation::ParameterTypes => code.push(W::Call(clone_array.expect("parameter copy"))),
        Operation::Count => code.extend([W::RefCastNonNull(ARRAY_HEAP), W::ArrayLen]),
        Operation::Modifiers => code.extend([W::I32Const(0xffff), W::I32And]),
        Operation::TestModifier(flag) => code.extend([
            W::I32Const(i32::from(flag)),
            W::I32And,
            W::I32Eqz,
            W::I32Eqz,
        ]),
        _ => {}
    }
    code.extend([W::Return, W::End]);
}

pub(super) fn access_flags(
    method: u32,
    location: super::member::Location,
    flags: super::member::Flags,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    documents::field(method, MODIFIERS, 0, code);
    code.extend([W::LocalTee(1), W::I32Const(0xffff), W::I32And]);
    flags.select(
        location,
        [
            W::LocalGet(1),
            W::I32Const(dynamic_class::DECLARING_CLASS_MAJOR_SHIFT),
            W::I32ShrU,
            W::LocalTee(1),
            W::I32Const(i32::from(flags.major)),
            W::LocalGet(1),
            W::Select,
        ],
        code,
    );
    code.extend([W::Return, W::End]);
}

pub(in crate::wasm::bytecode) fn parameters<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const NAMES: u32 = 1;
    const FLAGS: u32 = 2;
    const ERROR: u32 = 3;
    const ARRAY: u32 = 4;
    const LENGTH: u32 = 5;
    const INDEX: u32 = 6;
    const PARAMETER_FLAGS: u32 = 7;

    let method = linker.builtin_instance(Builtin::Method);
    let entry = linker.builtin_instance(Builtin::ReflectParameter);
    let output = linker.classes.load("[Ljava/lang/reflect/Parameter;")?;
    let refs = linker
        .classes
        .reference_array()
        .expect("parameter array storage");
    let flags = linker.classes.load("[I")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let mut code = Vec::new();
    documents::field(method, super::MEMBER_ID, 0, &mut code);
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(refs),
        W::I32Const(0),
        W::ArrayNewDefault(flags),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::ReadDefinedParameters)),
        W::LocalSet(ERROR),
        W::LocalSet(FLAGS),
        W::LocalSet(NAMES),
        W::LocalGet(ERROR),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Else,
        W::LocalGet(ERROR),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalSet(ERROR),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::MalformedParametersException),
        W::LocalGet(ERROR),
        &mut code,
    );
    code.extend([
        W::End,
        W::LocalGet(FLAGS),
        W::RefCastNonNull(HeapType::Concrete(flags)),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::ArrayNewDefault(output),
        W::LocalSet(ARRAY),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(FLAGS),
        W::RefCastNonNull(HeapType::Concrete(flags)),
        W::LocalGet(INDEX),
        W::ArrayGet(flags),
        W::LocalSet(PARAMETER_FLAGS),
        W::LocalGet(ARRAY),
        W::RefCastNonNull(HeapType::Concrete(output)),
        W::LocalGet(INDEX),
        W::LocalGet(0),
    ]);
    documents::field(method, PARAMETERS, 0, &mut code);
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(refs)),
        W::LocalGet(INDEX),
        W::ArrayGet(refs),
        W::LocalGet(NAMES),
        W::RefCastNonNull(HeapType::Concrete(refs)),
        W::LocalGet(INDEX),
        W::ArrayGet(refs),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalGet(PARAMETER_FLAGS),
        W::I32Const(0xffff),
        W::I32And,
        W::LocalGet(INDEX),
        W::LocalGet(PARAMETER_FLAGS),
        W::I32Const(dynamic_class::PARAMETER_NAME_PRESENT),
        W::I32And,
        W::I32Eqz,
        W::I32Eqz,
        W::I32Const(NAME_PRESENT),
        W::I32Mul,
    ]);
    documents::field(method, MODIFIERS, 0, &mut code);
    code.extend([
        W::I32Const(i32::from(crate::java::classfile::VARARGS)),
        W::I32And,
        W::I32Eqz,
        W::I32Eqz,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(LENGTH),
        W::I32Eq,
        W::I32And,
        W::I32Const(VARIABLE_ARITY),
        W::I32Mul,
        W::I32Or,
    ]);
    documents::field(method, HASH, 0, &mut code);
    code.extend([
        W::LocalGet(INDEX),
        W::I32Xor,
        W::RefNull(NULL_REF),
        W::StructNew(entry),
        W::ArraySet(output),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(ARRAY),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(method)],
            result: Some(Value::Ref(output)),
        },
        Body::new(
            [
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                ValType::I32,
            ],
            code,
        ),
    ))
}

pub(in crate::wasm::bytecode) fn unbox<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let mut code = Vec::new();
    for primitive in Primitive::VALUES {
        let wrapper = linker.classes.load_builtin(Builtin::Wrapper(primitive));
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(wrapper)),
            W::If(BlockType::Empty),
            W::I32Const(i32::from(primitive.descriptor().as_bytes()[0])),
            W::Return,
            W::End,
        ]);
    }
    code.extend([W::I32Const(0), W::End]);
    (
        Signature {
            params: vec![Value::Ref(OBJECT)],
            result: Some(Value::Int),
        },
        Body::new([], code),
    )
}

pub(in crate::wasm::bytecode) fn invoke<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let method = linker.builtin_instance(Builtin::Method);
    let mut code = Vec::new();
    documents::field(method, MODIFIERS, 0, &mut code);
    let public = dynamic_class::PUBLIC_DECLARING_CLASS | i32::from(crate::java::classfile::PUBLIC);
    code.extend([
        W::I32Const(public),
        W::I32And,
        W::I32Const(public),
        W::I32Eq,
    ]);
    documents::field(method, super::ACCESSIBLE, 0, &mut code);
    code.extend([W::I32Or, W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalAccessException),
    ));
    code.push(W::End);
    documents::field(method, super::MEMBER_ID, 0, &mut code);
    code.extend([W::LocalGet(1), W::RefCastNullable(ARRAY_HEAP)]);
    let locals = execute(2, false, linker, &mut code)?;
    let signature = Signature {
        params: vec![Value::Ref(method), Value::Ref(OBJECT)],
        result: Some(Value::Ref(OBJECT)),
    };
    Ok((signature, Body::new(locals, code)))
}

pub(in crate::wasm::bytecode) fn initialize<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let mut code = vec![W::LocalGet(0), W::RefNull(ARRAY_HEAP)];
    let locals = execute(1, true, linker, &mut code)?;
    Ok((
        Signature {
            params: vec![Value::Int],
            result: None,
        },
        Body::new(locals, code),
    ))
}

fn execute<R: Read + Seek>(
    first: u32,
    initialize: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (bits, result, status, detail) = (first, first + 1, first + 2, first + 3);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::CallDefinedMethod)),
        W::LocalSet(detail),
        W::LocalSet(status),
        W::LocalSet(result),
        W::LocalSet(bits),
        W::LocalGet(status),
        W::If(BlockType::Empty),
        W::LocalGet(detail),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Else,
        W::LocalGet(detail),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalSet(detail),
        W::End,
    ]);
    for (index, name) in dynamic_class::EXCEPTION_CLASSES.iter().enumerate() {
        let exception = Builtin::by_name(&name.replace('.', "/")).expect("Java exception");
        for (base, wrap) in [
            (dynamic_class::BODY_EXCEPTION, true),
            (dynamic_class::INITIALIZATION_EXCEPTION, false),
        ] {
            code.extend([
                W::LocalGet(status),
                W::I32Const(base + index as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            code.extend(exceptions::new_throwable(
                linker.exception(exception),
                W::RefNull(NULL_REF),
                W::LocalGet(detail),
                false,
            ));
            if wrap {
                code.push(W::LocalSet(detail));
                code.extend(exceptions::new_throwable(
                    linker.exception(Builtin::InvocationTargetException),
                    W::LocalGet(detail),
                    W::RefNull(NULL_REF),
                    true,
                ));
            }
            code.extend([W::Throw(exceptions::TAG), W::End]);
        }
    }
    code.extend([
        W::LocalGet(status),
        W::I32Const(dynamic_class::BAD_ARGUMENT),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(detail),
        code,
    );
    code.push(W::End);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::UnsupportedOperationException),
        W::LocalGet(detail),
        code,
    );
    code.push(W::End);
    if !initialize {
        for primitive in Primitive::VALUES {
            code.extend([
                W::LocalGet(result),
                W::I32Const(i32::from(primitive.descriptor().as_bytes()[0])),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(bits),
            ]);
            match primitive {
                Primitive::Long => {}
                Primitive::Double => code.push(W::F64ReinterpretI64),
                Primitive::Float => code.extend([W::I32WrapI64, W::F32ReinterpretI32]),
                _ => code.push(W::I32WrapI64),
            }
            code.extend([
                W::Call(linker.wrapper_factory(primitive)),
                W::Return,
                W::End,
            ]);
        }
        code.push(W::RefNull(NULL_REF));
    }
    code.push(W::End);
    Ok(vec![ValType::I64, ValType::I32, ValType::I32, PAYLOAD])
}
