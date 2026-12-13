//! HotSpot checkcast diagnostics, computed only on the failing branch.
use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{boxing::Primitive, documents::virtual_call, language, resource};

const SOURCE: u32 = 0;
const TARGET: u32 = 1;
const LOADER: u32 = 2;
const LABEL: u32 = 3;
const MODULE: u32 = 4;

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let mirror = linker.classes.load_builtin(Builtin::Class);
    let signature = Signature {
        params: vec![Value::Ref(OBJECT), Value::Ref(mirror)],
        result: Some(Value::Ref(linker.runtime_string())),
    };
    let mut code = vec![
        W::LocalGet(SOURCE),
        W::Call(linker.object_class_function()),
        W::LocalSet(SOURCE),
    ];
    if linker.classes.target_release() == 8 {
        code.extend(field(mirror, SOURCE, NAME));
        code.push(W::Call(concat::word(" cannot be cast to ", linker)));
        code.extend(field(mirror, TARGET, NAME));
        code.extend([W::Call(linker.concatenate_strings(3)), W::End]);
        return Ok((signature, Body::new([], code)));
    }
    code.push(W::Call(concat::word("class ", linker)));
    code.extend(field(mirror, SOURCE, NAME));
    code.push(W::Call(concat::word(" cannot be cast to class ", linker)));
    code.extend(field(mirror, TARGET, NAME));
    code.push(W::Call(concat::word(" (", linker)));
    code.extend(field(mirror, SOURCE, NAME));
    code.extend(field(mirror, SOURCE, resource::lookup::MODULE));
    code.extend(field(mirror, TARGET, resource::lookup::MODULE));
    code.extend([W::RefEq, W::If(BlockType::Result(PAYLOAD))]);
    code.push(W::Call(concat::word(" and ", linker)));
    code.extend(field(mirror, TARGET, NAME));
    code.push(W::Call(concat::word(" are in ", linker)));
    code.push(W::Call(linker.concatenate_strings(3)));
    code.push(W::Else);
    code.push(W::Call(concat::word(" is in ", linker)));
    location(mirror, SOURCE, linker, &mut code)?;
    code.push(W::Call(concat::word("; ", linker)));
    code.extend(field(mirror, TARGET, NAME));
    code.push(W::Call(concat::word(" is in ", linker)));
    code.extend([W::Call(linker.concatenate_strings(5)), W::End]);
    location(mirror, TARGET, linker, &mut code)?;
    code.extend([
        W::Call(concat::word(")", linker)),
        W::Call(linker.concatenate_strings(9)),
        W::End,
    ]);
    Ok((signature, Body::new([PAYLOAD; 3], code)))
}

fn location<R: Read + Seek>(
    mirror: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let module = linker
        .classes
        .load_builtin(Builtin::Language(language::Class::Module));
    let loader = linker.classes.load_builtin(Builtin::ClassLoader);
    code.extend(field(mirror, local, resource::lookup::MODULE));
    code.extend([
        W::LocalTee(MODULE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(field(module, MODULE, 0));
    code.extend([
        W::LocalSet(MODULE),
        W::End,
        W::LocalGet(MODULE),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("unnamed module", linker)),
        W::Else,
        W::Call(concat::word("module ", linker)),
        W::LocalGet(MODULE),
        W::Call(linker.concatenate_strings(2)),
        W::End,
        W::Call(concat::word(" of loader ", linker)),
    ]);
    // Static mirrors store a loader scope, dynamically defined classes a loader object.
    code.push(W::LocalGet(local));
    code.push(W::Call(virtual_call(
        Builtin::Class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?));
    code.extend([
        W::LocalTee(LOADER),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("'bootstrap'", linker)),
        W::Else,
    ]);
    code.extend(field(loader, LOADER, resource::LOADER_NAME));
    code.extend([
        W::LocalTee(LABEL),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(LOADER),
        W::Call(linker.object_class_function()),
        W::RefCastNonNull(HeapType::Concrete(mirror)),
        W::StructGet {
            struct_type_index: mirror,
            field_index: NAME,
        },
        W::Else,
        W::Call(concat::word("'", linker)),
        W::LocalGet(LABEL),
        W::Call(concat::word("'", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::End,
        W::LocalSet(LABEL),
    ]);
    // Custom loaders can use the same name as a built-in loader.
    for scope in [resource::SYSTEM, resource::PLATFORM] {
        code.extend(field(loader, LOADER, resource::LOADER_SCOPE));
        code.extend([W::I32Const(i32::from(scope)), W::I32Eq]);
    }
    let identity = linker.call(
        OBJECT,
        &MethodRef {
            class: Builtin::System.name().into(),
            name: "identityHashCode".into(),
            descriptor: "(Ljava/lang/Object;)I".into(),
        },
        false,
    )?;
    let hex = linker.call(
        OBJECT,
        &MethodRef {
            class: Primitive::Int.wrapper().into(),
            name: "toHexString".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.extend([
        W::I32Or,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(LABEL),
        W::Else,
        W::LocalGet(LABEL),
        W::Call(concat::word(" @", linker)),
        W::LocalGet(LOADER),
        W::Call(identity),
        W::Call(hex),
        W::Call(linker.concatenate_strings(3)),
        W::End,
        W::End,
        W::Call(linker.concatenate_strings(3)),
    ]);
    Ok(())
}
