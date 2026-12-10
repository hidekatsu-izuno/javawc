//! Field-backed VarHandles use the same live guest storage as Java reflection.

pub(super) mod access;
mod policy;

use super::*;
use crate::java::classfile::{FINAL, STATIC};
use crate::wasm::bytecode::{
    documents::{cast, virtual_call},
    reflection::ACCESSIBLE,
};

pub(in crate::wasm::bytecode) const FIND: &str =
    "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/invoke/VarHandle;";
pub(super) const FIELD_HANDLE: Builtin = Builtin::Language(Class::FieldVarHandle);
pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32];
const MEMBER: u32 = 3;
const COORDINATE: u32 = 4;
const VARIABLE: u32 = 5;
const MODIFIERS: u32 = 6;
const CLASS: &str = "()Ljava/lang/Class;";
const STRING: &str = "()Ljava/lang/String;";
const HANDLE_LIST: Builtin = Builtin::Collections(collections::Class::List);

pub(in crate::wasm::bytecode) fn create<R: Read + Seek>(
    static_field: bool,
    lookup: u32,
    search: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (member, flags, owner, coordinate, temp) = (4, 5, 6, 7, 8);
    for arg in 0..=3 {
        nonnull(arg, linker, code);
    }
    let mut locals = vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD];
    locals.extend(policy::reference_access(lookup, temp, linker, code)?);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(search),
        W::LocalTee(member),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    member_error(
        Builtin::NoSuchFieldException,
        "no such field: ",
        1,
        static_field,
        temp,
        linker,
        code,
    )?;
    let modifiers = virtual_call(Builtin::Field, "getModifiers", "()I", linker)?;
    let declaring = virtual_call(Builtin::Field, "getDeclaringClass", CLASS, linker)?;
    code.extend([
        W::End,
        W::LocalGet(member),
        W::Call(declaring),
        W::LocalSet(owner),
        W::LocalGet(member),
        W::Call(modifiers),
        W::LocalTee(flags),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::I32Eqz,
        W::I32Const(i32::from(!static_field)),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    member_error(
        Builtin::IllegalAccessException,
        if static_field {
            "expected a static field: "
        } else {
            "expected a non-static field: "
        },
        owner,
        !static_field,
        temp,
        linker,
        code,
    )?;
    code.extend([
        W::End,
        if static_field {
            W::RefNull(NULL_REF)
        } else {
            W::LocalGet(1)
        },
        W::LocalSet(coordinate),
    ]);
    policy::member_access([flags, owner, coordinate, temp], static_field, linker, code)?;
    let accessible = linker.classes.load_builtin(Builtin::AccessibleObject);
    code.extend([
        W::LocalGet(member),
        cast(accessible),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: accessible,
            field_index: ACCESSIBLE,
        },
        W::I32Const(-1),
        W::I32Const(0),
        W::I32Const(0),
        W::LocalGet(member),
        W::LocalGet(coordinate),
        W::LocalGet(3),
        W::LocalGet(flags),
        W::StructNew(linker.builtin_instance(FIELD_HANDLE)),
    ]);
    Ok(locals)
}

fn member_error<R: Read + Seek>(
    error: Builtin,
    prefix: &str,
    owner: u32,
    static_field: bool,
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let name = virtual_call(Builtin::Class, "getName", STRING, linker)?;
    let kind = if static_field {
        "/getStatic"
    } else {
        "/getField"
    };
    code.extend([
        W::Call(concat::word(prefix, linker)),
        W::LocalGet(owner),
        W::Call(name),
        W::Call(concat::word(".", linker)),
        W::LocalGet(2),
        W::Call(concat::word("/", linker)),
        W::LocalGet(3),
        W::Call(name),
        W::Call(concat::word(kind, linker)),
    ]);
    let mut columns = 7;
    if error == Builtin::IllegalAccessException {
        code.push(W::Call(concat::word(", from ", linker)));
        policy::lookup_description(linker, code)?;
        columns += 2;
    }

    code.extend([
        W::Call(linker.concatenate_strings(columns)),
        W::LocalSet(temp),
    ]);
    exceptions::throw_new_with_message(linker.exception(error), W::LocalGet(temp), code);
    Ok(())
}

pub(in crate::wasm::bytecode) fn search<R: Read + Seek>(
    recurse: u32,
    fields: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.classes.load_builtin(Builtin::Class);
    let string = linker.runtime_string();
    let member = linker.classes.load_builtin(Builtin::Field);
    let field_array = linker.classes.load("[Ljava/lang/reflect/Field;")?;
    let interface_array = linker.classes.load("[Ljava/lang/Class;")?;
    let (array, index, candidate) = (3, 4, 5);
    let name = virtual_call(Builtin::Field, "getName", STRING, linker)?;
    let get_type = virtual_call(Builtin::Field, "getType", CLASS, linker)?;
    let interfaces = virtual_call(
        Builtin::Class,
        "getInterfaces",
        "()[Ljava/lang/Class;",
        linker,
    )?;
    let parent = virtual_call(Builtin::Class, "getSuperclass", CLASS, linker)?;
    let equal = linker.string_equals();
    let mut code = vec![
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(fields),
        W::LocalSet(array),
    ];
    open_array(array, field_array, index, &mut code);
    code.extend([
        W::LocalTee(candidate),
        W::Call(name),
        W::LocalGet(1),
        W::Call(equal),
        W::LocalGet(candidate),
        W::Call(get_type),
        W::LocalGet(2),
        W::RefEq,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(candidate),
        W::Return,
        W::End,
    ]);
    close_array(index, &mut code);
    code.extend([
        W::LocalGet(0),
        W::Call(interfaces),
        W::LocalSet(array),
        W::I32Const(0),
        W::LocalSet(index),
    ]);
    open_array(array, interface_array, index, &mut code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(recurse),
        W::LocalTee(candidate),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(candidate),
        W::Return,
        W::End,
    ]);
    close_array(index, &mut code);
    code.extend([
        W::LocalGet(0),
        W::Call(parent),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(recurse),
        W::End,
    ]);
    let signature = Signature {
        params: vec![Value::Ref(class), Value::Ref(string), Value::Ref(class)],
        result: Some(Value::Ref(member)),
    };
    Ok((signature, Body::new([PAYLOAD, ValType::I32, PAYLOAD], code)))
}

fn open_array(array: u32, array_type: u32, index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(array),
        cast(array_type),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(array),
        cast(array_type),
        W::LocalGet(index),
        W::ArrayGet(array_type),
    ]);
}

fn close_array(index: u32, code: &mut Vec<W<'static>>) {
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

pub(super) fn field_metadata<R: Read + Seek>(
    operation: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let implementation = linker.classes.load_builtin(FIELD_HANDLE);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(implementation)),
        W::If(BlockType::Empty),
    ]);
    match operation {
        Method::VariableType => field(implementation, VARIABLE, 0, code),
        Method::CoordinateTypes => coordinates(class, implementation, linker, code)?,
        Method::Description => {
            code.push(W::Call(concat::word("VarHandle[varType=", linker)));
            field(implementation, VARIABLE, 0, code);
            code.extend([
                W::Call(virtual_call(Builtin::Class, "getTypeName", STRING, linker)?),
                W::Call(concat::word(", coord=", linker)),
            ]);
            coordinates(class, implementation, linker, code)?;
            code.extend([
                W::Call(virtual_call(Builtin::Object, "toString", STRING, linker)?),
                W::Call(concat::word("]", linker)),
                W::Call(linker.concatenate_strings(5)),
            ]);
        }
        _ => unreachable!("VarHandle field metadata"),
    }
    code.extend([W::Return, W::End]);
    Ok(())
}

fn coordinates<R: Read + Seek>(
    class: u32,
    implementation: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let empty = MethodRef {
        class: HANDLE_LIST.name().into(),
        name: "of".into(),
        descriptor: "()Ljava/util/List;".into(),
    };
    let singleton = MethodRef {
        class: HANDLE_LIST.name().into(),
        name: "of".into(),
        descriptor: "(Ljava/lang/Object;)Ljava/util/List;".into(),
    };
    field(implementation, COORDINATE, 0, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(linker.call(class, &empty, true)?),
        W::Else,
    ]);
    field(implementation, COORDINATE, 0, code);
    code.extend([W::Call(linker.call(class, &singleton, true)?), W::End]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn nestmates<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.classes.load_builtin(Builtin::Class);
    let array = linker.classes.load("[I")?;
    let count = linker.classes.count();
    let hosts = (0..count)
        .flat_map(|class| linker.classes.loaded_nest_host(class).to_le_bytes())
        .collect();
    let data = linker.passive_data(hosts);
    let table = linker.global(Value::Ref(array));
    let mut code = vec![
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ];
    for (local, id) in [(0, 2), (1, 3)] {
        field(
            class,
            crate::wasm::bytecode::reflection::CLASS_ID,
            local,
            &mut code,
        );
        code.extend([
            W::LocalTee(id),
            W::I32Const(count as i32),
            W::I32GeU,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::GlobalGet(table),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::I32Const(count as i32),
        W::ArrayNewData {
            array_type_index: array,
            array_data_index: data,
        },
        W::GlobalSet(table),
        W::End,
    ]);
    for id in [2, 3] {
        code.extend([
            W::GlobalGet(table),
            cast(array),
            W::LocalGet(id),
            W::ArrayGet(array),
        ]);
    }
    code.extend([W::I32Eq, W::End]);
    Ok((
        Signature {
            params: vec![Value::Ref(class); 2],
            result: Some(Value::Int),
        },
        Body::new([ValType::I32; 2], code),
    ))
}
