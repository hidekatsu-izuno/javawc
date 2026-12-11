//! Materialize and use fields declared by classes loaded after archive linkage.

use super::super::{ACCESSIBLE, Call, MEMBER_ID, Type, invoke, member};
use super::{executables::TypeResolution, *};
use crate::java::classfile::{FINAL, STATIC};

const OWNER: u32 = 2;
const NAME: u32 = 3;
const TYPE: u32 = 4;
const FLAGS: u32 = 5;
const HASH: u32 = 6;
const FIELDS: &str = "()[Ljava/lang/reflect/Field;";

pub(in crate::wasm::bytecode) fn declared<R: Read + Seek>(
    public: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const METADATA: u32 = 1;
    const TYPES: u32 = 2;
    const OUTPUT: u32 = 3;
    const INDEX: u32 = 4;
    const LENGTH: u32 = 5;
    const MEMBER_NAME: u32 = 6;
    const RESOLVED: u32 = 7;
    const PRIMITIVE: u32 = 8;
    const CAUSE: u32 = 9;

    let class = linker.builtin_instance(Builtin::Class);
    let field = linker.builtin_instance(Builtin::Field);
    let fields = linker.classes.load("[Ljava/lang/reflect/Field;")?;
    let refs = linker.classes.load("[Ljava/lang/Object;")?;
    let integers = linker.classes.load("[I")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let class_name =
        documents::virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
    let hash = documents::virtual_call(Builtin::String, "hashCode", "()I", linker)?;
    let mut code = Vec::new();
    documents::field(class, CLASS_ID, 0, &mut code);
    code.push(W::I32Const(i32::from(public)));
    for array in [integers, refs, chars] {
        code.extend([W::I32Const(0), W::ArrayNewDefault(array)]);
    }
    code.extend([
        W::Call(linker.import(Import::ReadDefinedFields)),
        W::LocalSet(TYPES),
        W::LocalTee(METADATA),
        W::RefCastNonNull(HeapType::Concrete(integers)),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::I32Const(1),
        W::I32ShrU,
        W::ArrayNewDefault(fields),
        W::LocalSet(OUTPUT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    references::read_element(TYPES, INDEX, refs, &mut code);
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalSet(MEMBER_NAME),
        W::LocalGet(OUTPUT),
        W::RefCastNonNull(HeapType::Concrete(fields)),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32ShrU,
        W::I32Const(0),
    ]);
    references::read_element(METADATA, INDEX, integers, &mut code);
    code.extend([W::LocalGet(0), W::LocalGet(MEMBER_NAME)]);
    for (array, ty) in [(TYPES, refs), (METADATA, integers)] {
        code.extend([
            W::LocalGet(array),
            W::RefCastNonNull(HeapType::Concrete(ty)),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::ArrayGet(ty),
        ]);
        if array == TYPES {
            TypeResolution {
                owner: 0,
                value: RESOLVED,
                kind: PRIMITIVE,
                cause: CAUSE,
                chars,
                string,
            }
            .emit(linker, &mut code)?;
        }
    }
    code.extend([
        W::LocalGet(0),
        W::Call(class_name),
        W::Call(hash),
        W::LocalGet(MEMBER_NAME),
        W::Call(hash),
        W::I32Xor,
        W::StructNew(field),
        W::ArraySet(fields),
        W::LocalGet(INDEX),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OUTPUT),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(class)],
            result: Some(Value::Ref(fields)),
        },
        Body::new(
            [
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
            ],
            code,
        ),
    ))
}

pub(in crate::wasm::bytecode) fn query<R: Read + Seek>(
    search: bool,
    public: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Class);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let field = linker.builtin_instance(Builtin::Field);
    let fields = linker.classes.load("[Ljava/lang/reflect/Field;")?;
    let declared = if public {
        linker.declared_public_fields()
    } else {
        documents::virtual_call(Builtin::Class, "getDeclaredFields", FIELDS, linker)?
    };
    let superclass = documents::virtual_call(
        Builtin::Class,
        "getSuperclass",
        "()Ljava/lang/Class;",
        linker,
    )?;
    let interfaces = documents::virtual_call(
        Builtin::Class,
        "getInterfaces",
        "()[Ljava/lang/Class;",
        linker,
    )?;
    let name = documents::virtual_call(Builtin::Field, "getName", "()Ljava/lang/String;", linker)?;
    let mut code = vec![W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))];
    if search {
        code.extend(standard::text(1, string, chars));
    } else {
        code.push(W::RefNull(ARRAY_HEAP));
    }
    code.extend([
        W::I32Const(i32::from(public)),
        W::I32Const(0),
        W::ArrayNewDefault(fields),
        W::RefFunc(declared),
        W::RefFunc(superclass),
        W::RefFunc(interfaces),
        W::RefFunc(name),
        W::Call(linker.import(Import::QueryDefinedFields)),
    ]);
    if search {
        code.extend([
            W::LocalSet(2),
            W::Drop,
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NoSuchFieldException),
            W::LocalGet(1),
            &mut code,
        );
        code.extend([
            W::End,
            W::LocalGet(2),
            W::RefCastNonNull(HeapType::Concrete(field)),
        ]);
    } else {
        code.extend([W::Drop, W::RefCastNonNull(HeapType::Concrete(fields))]);
    }
    code.push(W::End);
    let mut params = vec![Value::Ref(class)];
    if search {
        params.push(Value::Ref(string));
    }
    Ok((
        Signature {
            params,
            result: Some(Value::Ref(if search { field } else { fields })),
        },
        Body::new(std::iter::repeat_n(PAYLOAD, usize::from(search)), code),
    ))
}

pub(in crate::wasm::bytecode::reflection) fn metadata(
    field: u32,
    operation: Operation,
    flags: Option<member::Flags>,
    code: &mut Vec<W<'static>>,
) {
    let slot = match operation {
        Operation::Name => NAME,
        Operation::Owner => OWNER,
        Operation::ReturnType => TYPE,
        Operation::Hash => HASH,
        Operation::Modifiers
        | Operation::TestModifier(_)
        | Operation::MemberAccessFlags(Some(member::Location::Field)) => FLAGS,
        _ => return,
    };
    code.extend([
        W::LocalGet(1),
        W::I32Const(dynamic_class::FIELD_ID_LIMIT),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    documents::field(field, slot, 0, code);
    match operation {
        Operation::Modifiers => code.extend([W::I32Const(0xffff), W::I32And]),
        Operation::TestModifier(flag) => code.extend([
            W::I32Const(i32::from(flag)),
            W::I32And,
            W::I32Eqz,
            W::I32Eqz,
        ]),
        Operation::MemberAccessFlags(Some(location)) => {
            code.extend([W::LocalTee(1), W::I32Const(0xffff), W::I32And]);
            flags.expect("linked field access flags").select(
                location,
                [
                    W::LocalGet(1),
                    W::I32Const(dynamic_class::DECLARING_CLASS_MAJOR_SHIFT),
                    W::I32ShrU,
                ],
                code,
            );
        }
        _ => {}
    }
    code.extend([W::Return, W::End]);
}

pub(in crate::wasm::bytecode) fn access<R: Read + Seek>(
    caller: u32,
    call: Call,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let signature = call.signature(true, linker)?;
    let first = signature.params.len() as u32;
    let (flags, ty, reference, read_only) = (first, first + 1, first + 2, first + 3);
    let type_id = first + 4;
    let field = linker.builtin_instance(Builtin::Field);
    let denied = linker.exception(Builtin::IllegalAccessException);
    let illegal = linker.exception(Builtin::IllegalArgumentException);
    let instance = documents::virtual_call(
        Builtin::Class,
        "isInstance",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    let check = call == Call::CanAccess;
    let mut code = Vec::new();
    documents::field(field, FLAGS, 0, &mut code);
    code.push(W::LocalSet(flags));
    let instance_field = [
        W::LocalGet(flags),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::I32Eqz,
    ];
    if check {
        code.extend(instance_field.clone());
        code.extend([W::LocalGet(1), W::RefIsNull, W::I32Eq]);
        throw_if(illegal, &mut code);
    } else {
        code.extend(instance_field.clone());
        code.push(W::If(BlockType::Empty));
        documents::nonnull(1, linker, &mut code);
        code.push(W::End);
        permission(field, flags, caller, linker, &mut code);
        code.push(W::I32Eqz);
        throw_if(denied, &mut code);
    }
    code.extend(instance_field);
    code.push(W::If(BlockType::Empty));
    documents::field(field, OWNER, 0, &mut code);
    code.extend([W::LocalGet(1), W::Call(instance), W::I32Eqz]);
    throw_if(illegal, &mut code);
    code.push(W::End);
    if check {
        permission(field, flags, caller, linker, &mut code);
        code.push(W::End);
        return Ok((signature, Body::new([ValType::I32], code)));
    }

    if call.writes() {
        code.extend([
            W::LocalGet(flags),
            W::I32Const(i32::from(FINAL)),
            W::I32And,
            W::If(BlockType::Result(ValType::I32)),
        ]);
        code.extend([
            W::LocalGet(flags),
            W::I32Const(i32::from(STATIC)),
            W::I32And,
        ]);
        if linker.classes.target_release() >= 17 {
            for name in ["isRecord", "isHidden"] {
                let predicate = documents::virtual_call(Builtin::Class, name, "()Z", linker)?;
                documents::field(field, OWNER, 0, &mut code);
                code.extend([W::Call(predicate), W::I32Or]);
            }
        }
        documents::field(field, ACCESSIBLE, 0, &mut code);
        code.extend([W::I32Eqz, W::I32Or]);
        code.extend([W::Else, W::I32Const(0), W::End, W::LocalSet(read_only)]);
    }

    documents::field(field, TYPE, 0, &mut code);
    code.push(W::LocalSet(ty));
    let class = linker.builtin_instance(Builtin::Class);
    documents::field(class, CLASS_ID, ty, &mut code);
    code.push(W::LocalSet(type_id));
    for primitive in Primitive::VALUES {
        code.extend([
            W::LocalGet(type_id),
            W::I32Const(primitive.mirror_id()),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        match call {
            Call::Get(target) if target.is_none_or(|target| primitive.widens_to(target)) => {
                load_field_args(field, false, &mut code);
                code.extend([
                    W::I64Const(0),
                    W::RefNull(NULL_REF),
                    W::Call(linker.import(Import::AccessDefinedField)),
                    W::Drop,
                ]);
                unpack(primitive, &mut code);
                if let Some(target) = target {
                    primitive.convert(target, &mut code);
                } else {
                    code.push(W::Call(linker.wrapper_factory(primitive)));
                }
                code.push(W::Return);
            }
            Call::Set(source) if source.is_none_or(|source| source.widens_to(primitive)) => {
                code.push(W::LocalGet(read_only));
                throw_if(denied, &mut code);
                load_field_args(field, true, &mut code);
                code.push(W::LocalGet(2));
                if let Some(source) = source {
                    source.convert(primitive, &mut code);
                } else {
                    invoke::argument(Type::Primitive(primitive), linker, &mut code);
                }
                pack(primitive, &mut code);
                code.extend([
                    W::RefNull(NULL_REF),
                    W::Call(linker.import(Import::AccessDefinedField)),
                    W::Drop,
                    W::Drop,
                    W::Return,
                ]);
            }
            _ => code.extend(exceptions::throw_new(illegal)),
        }
        code.push(W::End);
    }
    match call {
        Call::Get(None) => {
            load_field_args(field, false, &mut code);
            code.extend([
                W::I64Const(0),
                W::RefNull(NULL_REF),
                W::Call(linker.import(Import::AccessDefinedField)),
                W::LocalSet(reference),
                W::Drop,
                W::LocalGet(reference),
            ]);
        }
        Call::Set(None) => {
            code.push(W::LocalGet(read_only));
            throw_if(denied, &mut code);
            code.extend([
                W::LocalGet(2),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Else,
            ]);
            code.extend([
                W::LocalGet(ty),
                W::LocalGet(2),
                W::Call(instance),
                W::I32Eqz,
            ]);
            throw_if(illegal, &mut code);
            code.push(W::End);
            load_field_args(field, true, &mut code);
            code.extend([
                W::I64Const(0),
                W::LocalGet(2),
                W::Call(linker.import(Import::AccessDefinedField)),
                W::Drop,
                W::Drop,
            ]);
        }
        _ => code.extend(exceptions::throw_new(illegal)),
    }
    code.push(W::End);
    Ok((
        signature,
        Body::new(
            [ValType::I32, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32],
            code,
        ),
    ))
}

fn permission<R: Read + Seek>(
    field: u32,
    flags: u32,
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    documents::field(field, ACCESSIBLE, 0, code);
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::Call(linker.class_mirror(caller).1),
    ]);
    documents::field(field, OWNER, 0, code);
    code.extend([
        W::LocalGet(flags),
        W::LocalGet(1),
        W::Call(linker.check_defined_member_access()),
        W::End,
    ]);
}

pub(in crate::wasm::bytecode::reflection) fn can_override(
    field: u32,
    caller_mirror: u32,
    check: u32,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::Call(caller_mirror));
    documents::field(field, OWNER, 0, code);
    documents::field(field, FLAGS, 0, code);
    code.push(W::Call(check));
}

fn throw_if(exception: u32, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(exception));
    code.push(W::End);
}

fn load_field_args(field: u32, write: bool, code: &mut Vec<W<'static>>) {
    documents::field(field, MEMBER_ID, 0, code);
    code.extend([W::LocalGet(1), W::I32Const(i32::from(write))]);
}

fn pack(primitive: Primitive, code: &mut Vec<W<'static>>) {
    match primitive {
        Primitive::Long => {}
        Primitive::Double => code.push(W::I64ReinterpretF64),
        Primitive::Float => code.extend([W::I32ReinterpretF32, W::I64ExtendI32U]),
        _ => code.push(W::I64ExtendI32S),
    }
}

fn unpack(primitive: Primitive, code: &mut Vec<W<'static>>) {
    match primitive {
        Primitive::Long => {}
        Primitive::Double => code.push(W::F64ReinterpretI64),
        Primitive::Float => code.extend([W::I32WrapI64, W::F32ReinterpretI32]),
        _ => code.push(W::I32WrapI64),
    }
}
