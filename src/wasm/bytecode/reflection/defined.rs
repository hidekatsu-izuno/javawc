//! Reflection adapters for members of classes defined after archive linkage.

pub(in crate::wasm::bytecode) mod access;
mod executables;
pub(in crate::wasm::bytecode) mod fields;
pub(in crate::wasm::bytecode) mod metadata;
pub(in crate::wasm::bytecode) mod methods;
mod references;

pub(in crate::wasm::bytecode) use executables::enumerate;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::{archive_runtime::Import, dynamic_class};

use super::{
    super::{
        Body, Signature, Value, arrays::ARRAY_HEAP, classes::OBJECT, documents, link::NULL_REF,
        standard,
    },
    Builtin, CLASS_ID, Call, InvokeHelper, Kind, Linker, Operation, PAYLOAD, Primitive, exceptions,
    parameters::{NAME_PRESENT, VARIABLE_ARITY},
};

pub(super) const OWNER: u32 = dynamic_class::METHOD_OWNER;
const NAME: u32 = dynamic_class::METHOD_NAME;
const PARAMETERS: u32 = dynamic_class::METHOD_PARAMETERS;
const RETURN: u32 = dynamic_class::METHOD_RETURN;
pub(super) const MODIFIERS: u32 = 7;
const HASH: u32 = 8;

pub(in crate::wasm::bytecode) fn lookup_constructor<R: Read + Seek>(
    public: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const REQUESTED: u32 = 1;
    const CANDIDATES: u32 = 2;
    const MEMBER: u32 = 3;
    const ACTUAL: u32 = 4;
    const INDEX: u32 = 5;
    const POSITION: u32 = 6;
    const LENGTH: u32 = 7;
    let class = linker.builtin_instance(Builtin::Class);
    let parameters = linker.classes.load("[Ljava/lang/Class;")?;
    let constructor = linker.builtin_instance(Builtin::ReflectConstructor);
    let constructors = linker.classes.load("[Ljava/lang/reflect/Constructor;")?;
    // Resolve the entire visible set before matching. The resulting mirrors
    // also distinguish same-named parameter types from different loaders.
    let mut code = vec![
        W::LocalGet(0),
        W::Call(linker.defined_constructors(public)),
        W::LocalSet(CANDIDATES),
        W::LocalGet(REQUESTED),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(REQUESTED),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::LocalSet(LENGTH),
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(CANDIDATES),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ];
    references::read_element(CANDIDATES, INDEX, constructors, &mut code);
    code.push(W::LocalSet(MEMBER));
    documents::field(constructor, PARAMETERS, MEMBER, &mut code);
    code.extend([
        W::LocalSet(ACTUAL),
        W::Block(BlockType::Empty),
        W::LocalGet(ACTUAL),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::LocalGet(LENGTH),
        W::I32Ne,
        W::BrIf(0),
        W::I32Const(0),
        W::LocalSet(POSITION),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(POSITION),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    references::read_element(ACTUAL, POSITION, parameters, &mut code);
    references::read_element(REQUESTED, POSITION, parameters, &mut code);
    code.extend([W::RefEq, W::I32Eqz, W::BrIf(2)]);
    references::advance(POSITION, &mut code);
    code.extend([
        W::LocalGet(MEMBER),
        W::RefCastNonNull(HeapType::Concrete(constructor)),
        W::Return,
        W::End,
    ]);
    references::advance(INDEX, &mut code);
    code.extend([
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::LocalGet(REQUESTED),
        W::Call(linker.reflect_missing_executable()),
        W::Unreachable,
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(class), Value::Ref(parameters)],
            result: Some(Value::Ref(constructor)),
        },
        Body::new(
            [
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

// A parent loader can resolve a class outside this image's linked set.
// Use the archive identity for that mirror and the defining VM's class ID
// for ordinary runtime definitions. The caller lends an unused i32 local.
fn declaration_owner<R: Read + Seek>(
    class: u32,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if linker.classes.has_runtime_definitions() {
        code.extend([
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(class)),
            W::Call(linker.import(Import::ReadArchiveClassId)),
            W::LocalTee(temporary),
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(temporary),
            W::Else,
        ]);
        documents::field(class, CLASS_ID, 0, code);
        code.push(W::End);
    } else {
        documents::field(class, CLASS_ID, 0, code);
    }
}

fn read_proxy_executables<R: Read + Seek>(
    class: u32,
    kind: Kind,
    public: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::I32Const(match kind {
            Kind::Method => 0,
            Kind::Constructor => 1,
            Kind::Field => 2,
        }),
        W::I32Const(i32::from(public)),
        W::Call(linker.import(Import::ReadProxyExecutables)),
    ]);
}

struct ResolvedExecutable {
    owner: u32,
    parameters: u32,
    member: u32,
    flags: u32,
}

#[derive(Clone, Copy)]
struct ResolvedMethod {
    name: u32,
    result: ResolvedReturn,
}

#[derive(Clone, Copy)]
enum ResolvedReturn {
    Primitive(u32),
    Mirror(u32),
}

impl ResolvedExecutable {
    fn emit<R: Read + Seek>(
        &self,
        details: Option<ResolvedMethod>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let kind = if details.is_some() {
            Kind::Method
        } else {
            Kind::Constructor
        };
        let class_name =
            documents::virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
        let hash = documents::virtual_call(Builtin::String, "hashCode", "()I", linker)?;
        let method = linker.builtin_instance(kind.builtin());
        code.extend([
            W::I32Const(0),
            W::LocalGet(self.member),
            W::RefNull(NULL_REF),
            W::LocalGet(self.owner),
        ]);
        if let Some(details) = details {
            code.push(W::LocalGet(details.name));
        } else {
            code.extend([W::LocalGet(self.owner), W::Call(class_name)]);
        }
        code.push(W::LocalGet(self.parameters));
        if let Some(details) = details {
            match details.result {
                ResolvedReturn::Primitive(result) => primitive_mirror(result, linker, code),
                ResolvedReturn::Mirror(mirror) => code.push(W::LocalGet(mirror)),
            }
        } else {
            code.push(W::Call(linker.primitive_mirror(Primitive::Void).1));
        }
        code.extend([
            W::LocalGet(self.flags),
            W::LocalGet(self.owner),
            W::Call(class_name),
            W::Call(hash),
        ]);
        if let Some(details) = details {
            code.extend([W::LocalGet(details.name), W::Call(hash), W::I32Xor]);
        }
        code.push(W::StructNew(method));
        Ok(())
    }
}

pub(in crate::wasm::bytecode) fn record_accessor<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const OWNER: u32 = 0;
    const NAME: u32 = 1;
    const RESULT: u32 = 2;
    const INDEX: u32 = 3;
    const MEMBER: u32 = 4;
    const FLAGS: u32 = 5;
    const PARAMETERS: u32 = 6;
    let owner = linker.builtin_instance(Builtin::Class);
    let method = linker.builtin_instance(Builtin::Method);
    let string = linker.runtime_string();
    let class_array = linker.classes.load("[Ljava/lang/Class;")?;
    let mut code = Vec::new();
    documents::field(owner, CLASS_ID, OWNER, &mut code);
    code.extend([
        W::LocalGet(INDEX),
        W::Call(linker.import(Import::ReadDefinedRecordAccessor)),
        W::LocalSet(FLAGS),
        W::LocalTee(MEMBER),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::ArrayNewFixed {
            array_type_index: class_array,
            array_size: 0,
        },
        W::LocalSet(PARAMETERS),
    ]);
    ResolvedExecutable {
        owner: OWNER,
        parameters: PARAMETERS,
        member: MEMBER,
        flags: FLAGS,
    }
    .emit(
        Some(ResolvedMethod {
            name: NAME,
            result: ResolvedReturn::Mirror(RESULT),
        }),
        linker,
        &mut code,
    )?;
    code.push(W::End);
    Ok((
        Signature {
            params: vec![
                Value::Ref(owner),
                Value::Ref(string),
                Value::Ref(owner),
                Value::Int,
            ],
            result: Some(Value::Ref(method)),
        },
        Body::new([ValType::I32, ValType::I32, PAYLOAD], code),
    ))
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
    ResolvedExecutable {
        owner,
        parameters,
        member,
        flags,
    }
    .emit(
        Some(ResolvedMethod {
            name,
            result: ResolvedReturn::Primitive(result),
        }),
        linker,
        code,
    )?;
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
    if_inline_metadata(method, OWNER, code);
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
    code.extend([W::Return, W::End, W::End]);
}

pub(super) fn access_flags(
    method: u32,
    location: super::member::Location,
    flags: super::member::Flags,
    code: &mut Vec<W<'static>>,
) {
    if_inline_metadata(method, OWNER, code);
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
    code.extend([W::Return, W::End, W::End]);
}

fn if_inline_metadata(member: u32, owner: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(member)),
        W::If(BlockType::Empty),
    ]);
    documents::field(member, owner, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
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
    const PARAMETER_TYPES: u32 = 8;
    const MODIFIER_BITS: u32 = 9;
    const EXECUTABLE_HASH: u32 = 10;

    let executable = linker.builtin_instance(Builtin::Executable);
    let method = linker.builtin_instance(Builtin::Method);
    let constructor = linker.builtin_instance(Builtin::ReflectConstructor);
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
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(method)),
        W::If(BlockType::Empty),
    ]);
    for (ty, end) in [(method, W::Else), (constructor, W::End)] {
        for (field, local) in [
            (PARAMETERS, PARAMETER_TYPES),
            (MODIFIERS, MODIFIER_BITS),
            (HASH, EXECUTABLE_HASH),
        ] {
            documents::field(ty, field, 0, &mut code);
            code.push(W::LocalSet(local));
        }
        code.push(end);
    }
    documents::field(executable, super::MEMBER_ID, 0, &mut code);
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
        W::LocalGet(PARAMETER_TYPES),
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
        W::LocalGet(MODIFIER_BITS),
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
        W::LocalGet(EXECUTABLE_HASH),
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
            params: vec![Value::Ref(executable)],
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
                PAYLOAD,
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

// Only runtime-defined class IDs are valid for the host initializer.
// Shared archive mirrors and the sentinel use a different dispatch path.
fn initialize_owner<R: Read + Seek>(
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let mirror = linker.builtin_instance(Builtin::Class);
    code.push(W::Block(BlockType::Empty));
    documents::field(mirror, CLASS_ID, owner, code);
    code.extend([
        W::I32Const(dynamic_class::CLASS_ID_BASE),
        W::I32LtS,
        W::BrIf(0),
    ]);
    documents::field(mirror, CLASS_ID, owner, code);
    code.extend([W::I32Const(i32::MAX), W::I32Eq, W::BrIf(0)]);
    documents::field(mirror, CLASS_ID, owner, code);
    code.extend([W::Call(linker.initialize_defined_class()), W::End]);
}

pub(in crate::wasm::bytecode) fn invoke<R: Read + Seek>(
    kind: Kind,
    special: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let method = linker.builtin_instance(kind.builtin());
    let mut code = Vec::new();
    let accessor =
        (!special && linker.classes.target_release() >= 21).then_some(if kind == Kind::Method {
            Call::Invoke
        } else {
            Call::Construct
        });
    if !special {
        // Reflection initializes the declaring class after access checks, before
        // it inspects the receiver or arguments.
        const DECLARING_CLASS: u32 = references::CLASSES;
        let mirror = linker.builtin_instance(Builtin::Class);
        documents::field(method, OWNER, 0, &mut code);
        code.push(W::LocalSet(DECLARING_CLASS)); // reused for parameter classes below
        if kind == Kind::Constructor {
            use crate::java::classfile::{ABSTRACT, ENUM};
            // An enum with abstract methods has both flags.
            for flag in [ENUM, ABSTRACT] {
                documents::field(
                    mirror,
                    dynamic_class::MIRROR_MODIFIERS,
                    DECLARING_CLASS,
                    &mut code,
                );
                code.extend([
                    W::I32Const(i32::from(flag)),
                    W::I32And,
                    W::If(BlockType::Empty),
                ]);
                super::invoke::reject_construction(flag == ENUM, linker, &mut code);
                code.push(W::End);
            }
        }
        initialize_owner(DECLARING_CLASS, linker, &mut code);
    }
    if kind == Kind::Method {
        check_receiver(method, accessor.is_some(), linker, &mut code)?;
    }
    let mut locals = references::check_arguments(method, accessor, linker, &mut code)?;
    documents::field(method, super::MEMBER_ID, 0, &mut code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::RefCastNullable(ARRAY_HEAP),
    ]);
    let import = if special {
        Import::CallDefinedSpecial
    } else {
        Import::CallDefinedInstance
    };
    locals.extend(execute(
        3 + locals.len() as u32,
        import,
        accessor,
        linker,
        &mut code,
    )?);
    let signature = Signature {
        params: vec![Value::Ref(method), Value::Ref(OBJECT), Value::Ref(OBJECT)],
        result: Some(Value::Ref(OBJECT)),
    };
    Ok((signature, Body::new(locals, code)))
}

fn check_receiver<R: Read + Seek>(
    method: u32,
    accessor: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let instance = documents::virtual_call(
        Builtin::Class,
        "isInstance",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    documents::field(method, MODIFIERS, 0, code);
    code.extend([
        W::I32Const(i32::from(crate::java::classfile::STATIC)),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if accessor {
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Call(linker.reflect_helper(InvokeHelper::NullReceiver { accessible: true })),
            W::Unreachable,
            W::End,
        ]);
    } else {
        documents::nonnull(1, linker, code);
    }
    documents::field(method, OWNER, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(instance),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if accessor {
        code.push(W::LocalGet(1));
        documents::field(method, OWNER, 0, code);
        code.extend([
            W::Call(documents::virtual_call(
                Builtin::Class,
                "getName",
                "()Ljava/lang/String;",
                linker,
            )?),
            W::Call(linker.reflect_helper(InvokeHelper::InvalidReceiver)),
            W::Unreachable,
        ]);
    } else {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalArgumentException),
        ));
    }
    code.extend([W::End, W::End]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn initialize<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let mut code = vec![
        W::LocalGet(0),
        W::Call(linker.check_class_preparation()),
        W::LocalGet(0),
        W::RefNull(ARRAY_HEAP),
    ];
    let locals = execute(1, Import::CallDefinedTypedMethod, None, linker, &mut code)?;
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
    import: Import,
    accessor: Option<Call>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (bits, result, status, detail) = (first, first + 1, first + 2, first + 3);
    let reference = first + 4;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let initialize = matches!(import, Import::CallDefinedTypedMethod);
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(import)),
    ]);
    code.extend([
        W::LocalSet(reference),
        W::LocalSet(detail),
        W::LocalSet(status),
        W::LocalSet(result),
        W::LocalSet(bits),
        // Initialization precedes entry into the reflective target. Propagate
        // its exact throwable before considering invocation wrappers or the
        // status-only fallback used by older runtimes.
        W::LocalGet(status),
        W::I32Const(dynamic_class::INITIALIZATION_EXCEPTION),
        W::I32GeU,
        W::LocalGet(reference),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(reference),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    if !initialize {
        code.extend([
            W::LocalGet(status),
            W::I32Const(dynamic_class::BODY_EXCEPTION),
            W::I32Eq,
            W::LocalGet(reference),
            W::RefIsNull,
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        // Preserve the original object, including traces captured in a
        // different image. Only the reflection wrapper originates here.
        let helper = accessor.map_or(InvokeHelper::TargetException, InvokeHelper::Wrap);
        code.extend([
            W::LocalGet(reference),
            W::Call(linker.reflect_helper(helper)),
            W::Unreachable,
            W::End,
        ]);
    }
    code.extend([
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
    code.extend([
        W::LocalGet(status),
        W::I32Const(dynamic_class::INSTANTIATION),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::InstantiationException),
    ));
    code.push(W::End);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::UnsupportedOperationException),
        W::LocalGet(detail),
        code,
    );
    code.push(W::End);
    let locals = vec![ValType::I64, ValType::I32, ValType::I32, PAYLOAD, PAYLOAD];
    if !initialize {
        code.extend([
            W::LocalGet(result),
            W::I32Const(i32::from(b'L')),
            W::I32Eq,
            W::LocalGet(result),
            W::I32Const(i32::from(b'[')),
            W::I32Eq,
            W::I32Or,
            W::If(BlockType::Empty),
            W::LocalGet(reference),
            W::Return,
            W::End,
        ]);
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
    Ok(locals)
}
