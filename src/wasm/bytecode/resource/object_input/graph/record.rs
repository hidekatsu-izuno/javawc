//! Restore a serializable record by invoking its linked canonical constructor.

use super::*;

const INSTANCE: u32 = 2;
const FIELD_NAMES: u32 = 3;
const FIELD_INDEX: u32 = 4;
const PRIMITIVES: u32 = 5;
const REFERENCES: u32 = 6;
const FAILURE: u32 = 7;
const MESSAGE: u32 = 8;
const FIRST_ARGUMENT: u32 = 9;
const OBJECT_ARRAY: &str = "[Ljava/lang/Object;";

pub(in crate::wasm::bytecode) struct Dispatch {
    class: u32,
    wire: u32,
    signature: Signature,
    unsupported: u32,
    message: u32,
}

impl Dispatch {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        Self {
            class: linker.builtin_instance(Builtin::Class),
            wire: linker.builtin_instance(WIRE_CLASS),
            signature: construct_signature(linker),
            unsupported: linker.exception(Builtin::UnsupportedOperationException),
            message: concat::word("Record class is not linked for deserialization", linker),
        }
    }

    pub fn emit(self, targets: &[(u32, u32)]) -> (Signature, Body) {
        let mut code = Vec::new();
        field(self.wire, wire_values::MIRROR, 0, &mut code);
        code.push(W::LocalSet(2));
        field(
            self.class,
            crate::wasm::bytecode::reflection::CLASS_ID,
            2,
            &mut code,
        );
        code.push(W::LocalSet(3));
        for &(target, constructor) in targets {
            code.extend([
                W::LocalGet(3),
                W::I32Const(target as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(constructor),
                W::Return,
                W::End,
            ]);
        }
        exceptions::throw_new_with_message(self.unsupported, W::Call(self.message), &mut code);
        code.push(W::End);
        (self.signature, Body::new([PAYLOAD, ValType::I32], code))
    }
}

pub(super) fn read<R: Read + Seek>(
    stream: u32,
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let (slot, handle, store, grown, value) = (3, 4, 5, 6, 7);
    let mut code = Vec::new();
    // A shared record remains null until the canonical constructor finishes.
    handles::save(
        stream,
        value,
        Some(1),
        handle,
        store,
        grown,
        linker,
        &mut code,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(2),
        null(),
        W::I32Const(0),
        W::Call(linker.object_graph(Helper::ReadValues)),
        W::LocalSet(slot),
        W::LocalGet(2),
        W::LocalGet(slot),
        W::Call(linker.object_graph(Helper::ConstructRecord)),
        W::LocalSet(value),
        W::LocalGet(1),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    handles::replace(stream, handle, value, linker, &mut code)?;
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(value),
        W::LocalGet(1),
        W::LocalGet(handle),
        W::Call(linker.object_graph(Helper::Resolve)),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Int, Value::Ref(wire)],
            result: Some(Value::Ref(OBJECT_TYPE)),
        },
        Body::new([PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD], code),
    ))
}

pub(super) fn find_field<R: Read + Seek>(linker: &mut Linker<R>) -> Result<(Signature, Body)> {
    let array = linker.classes.load(OBJECT_ARRAY)?;
    let string = linker.runtime_string();
    let equals = linker.string_equals();
    let code = vec![
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
        W::LocalGet(0),
        cast(array),
        W::ArrayLen,
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(2),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        cast(array),
        W::LocalGet(3),
        W::ArrayGet(array),
        W::LocalGet(1),
        W::Call(equals),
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
        W::I32Const(-1),
        W::End,
    ];
    Ok((
        Signature {
            params: vec![Value::Ref(array), Value::Ref(string)],
            result: Some(Value::Int),
        },
        Body::new([ValType::I32, ValType::I32], code),
    ))
}

pub(in crate::wasm::bytecode) fn factory<R: Read + Seek>(
    target: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let signature = construct_signature(linker);
    let slot = linker.classes.load_builtin(fields::SLOT);
    let wire = linker.classes.load_builtin(WIRE_CLASS);
    let archive = linker.classes.file(target).expect("linked record");
    let components = archive.record_components().expect("record components");
    let descriptor = format!(
        "({})V",
        components
            .iter()
            .map(|component| component.descriptor.as_str())
            .collect::<String>(),
    );
    let mut code = Vec::new();
    if !archive
        .methods
        .iter()
        .any(|method| method.name == "<init>" && method.descriptor == descriptor)
    {
        allocation::creation_message(
            wire,
            0,
            "record canonical constructor not found",
            INSTANCE,
            linker,
            &mut code,
        );
        exceptions::throw_new_with_message(
            linker.exception(INVALID_CLASS),
            W::LocalGet(INSTANCE),
            &mut code,
        );
        code.push(W::End);
        return Ok((signature, Body::new([PAYLOAD], code)));
    }

    let ctor = MethodRef {
        class: archive.name.clone(),
        name: "<init>".into(),
        descriptor,
    };
    let parameters = linker.signature(&ctor.descriptor)?.params;
    let function = linker
        .construct(target, &ctor, target, target)?
        .expect("record constructor");
    linker.reflect_allocate(target)?;

    // An empty record class slot may have been elided when staging data.
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(slot, fields::SLOT_DESCRIPTOR, 1, &mut code);
    code.extend([W::LocalGet(0), W::RefEq, W::If(BlockType::Empty)]);
    for (owner, member, receiver, destination) in [
        (wire, fields::NAMES, 0, FIELD_NAMES),
        (slot, fields::SLOT_PRIMITIVES, 1, PRIMITIVES),
        (slot, fields::SLOT_REFERENCES, 1, REFERENCES),
    ] {
        field(owner, member, receiver, &mut code);
        code.push(W::LocalSet(destination));
    }
    code.extend([W::End, W::End]);

    exceptions::open_catch(&mut code);
    for (index, (component, &parameter)) in components.iter().zip(&parameters).enumerate() {
        code.extend([
            W::LocalGet(FIELD_NAMES),
            W::Call(concat::word(&component.name, linker)),
            W::Call(linker.object_graph(Helper::FindRecordField)),
            W::LocalTee(FIELD_INDEX),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Result(parameter.wasm())),
            default(parameter),
            W::Else,
        ]);
        argument(
            parameter,
            component.descriptor.as_bytes()[0],
            linker,
            &mut code,
        )?;
        code.extend([W::End, W::LocalSet(FIRST_ARGUMENT + index as u32)]);
    }
    code.extend([
        W::Call(linker.initialize(target)),
        W::StructNewDefault(target),
        W::LocalTee(INSTANCE),
    ]);
    code.extend((0..parameters.len() as u32).map(|i| W::LocalGet(FIRST_ARGUMENT + i)));
    code.extend([W::Call(function), W::LocalGet(INSTANCE), W::Return]);
    exceptions::close_catch(&mut code);
    constructor_error(linker, &mut code)?;
    code.push(W::End);

    let mut locals = vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ];
    locals.extend(parameters.into_iter().map(Value::wasm));
    Ok((signature, Body::new(locals, code)))
}

fn construct_signature<R: Read + Seek>(linker: &mut Linker<R>) -> Signature {
    let wire = linker.classes.load_builtin(WIRE_CLASS);
    let slot = linker.classes.load_builtin(fields::SLOT);
    Signature {
        params: vec![Value::Ref(wire), Value::Ref(slot)],
        result: Some(Value::Ref(OBJECT_TYPE)),
    }
}

fn argument<R: Read + Seek>(
    parameter: Value,
    kind: u8,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if let Value::Ref(class) = parameter {
        let array = linker.classes.load(OBJECT_ARRAY)?;
        if class != OBJECT_TYPE {
            code.push(W::Call(linker.class_mirror(class).1));
        }
        code.extend([
            W::LocalGet(REFERENCES),
            cast(array),
            W::LocalGet(FIELD_INDEX),
            W::ArrayGet(array),
        ]);
        if class != OBJECT_TYPE {
            code.push(W::Call(virtual_call(
                Builtin::Class,
                "cast",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                linker,
            )?));
        }
    } else {
        let array = linker.classes.load("[J")?;
        code.extend([
            W::LocalGet(PRIMITIVES),
            cast(array),
            W::LocalGet(FIELD_INDEX),
            W::ArrayGet(array),
        ]);
        match kind {
            b'J' => {}
            b'D' => code.push(W::F64ReinterpretI64),
            b'F' => code.extend([W::I32WrapI64, W::F32ReinterpretI32]),
            b'B' => code.extend([W::I32WrapI64, W::I32Extend8S]),
            b'S' => code.extend([W::I32WrapI64, W::I32Extend16S]),
            b'Z' => code.extend([W::I64Eqz, W::I32Eqz]),
            _ => code.push(W::I32WrapI64),
        }
    }
    Ok(())
}

fn default(kind: Value) -> W<'static> {
    match kind {
        Value::Int => W::I32Const(0),
        Value::Long => W::I64Const(0),
        Value::Float => W::F32Const(0.0.into()),
        Value::Double => W::F64Const(0.0.into()),
        _ => null(),
    }
}

fn constructor_error<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let error = linker.classes.load_builtin(Builtin::Error);
    let exception = linker.classes.load_builtin(Builtin::Exception);
    let message = virtual_call(
        Builtin::Throwable,
        "getMessage",
        "()Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(error)),
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(exception)),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(FAILURE),
        W::Call(message),
        W::Else,
        W::Call(concat::word(
            "ReflectiveOperationException during deserialization",
            linker,
        )),
        W::End,
        W::LocalSet(MESSAGE),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(INVALID_OBJECT),
        W::LocalGet(FAILURE),
        W::LocalGet(MESSAGE),
        true,
    ));
    code.push(W::Throw(exceptions::TAG));
    Ok(())
}
