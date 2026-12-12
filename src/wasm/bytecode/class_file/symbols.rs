//! Immutable symbolic class and method descriptors backed by a guest String.
use super::*;
use crate::wasm::bytecode::{documents::throw, standard};

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match method {
        Method::MemberSymbol(is_method) => {
            let (owner, name, factory, desc) = if is_method {
                (
                    MethodModel,
                    "methodType",
                    MethodTypeDesc,
                    "(Ljava/lang/String;)Ljava/lang/constant/MethodTypeDesc;",
                )
            } else {
                (
                    FieldModel,
                    "fieldType",
                    ClassDesc,
                    "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
                )
            };
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(owner.builtin(), name, UTF8, linker)?),
                W::Call(virtual_call(
                    Utf8Entry.builtin(),
                    "stringValue",
                    TEXT,
                    linker,
                )?),
                W::Call(static_call(
                    class,
                    factory.builtin(),
                    "ofDescriptor",
                    desc,
                    linker,
                )?),
            ]);
        }
        Method::EntrySymbol => {
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    ClassEntry.builtin(),
                    "asInternalName",
                    TEXT,
                    linker,
                )?),
            ]);
            return query(sym::ENTRY, linker, code);
        }
        Method::Symbol(operation) => {
            if method.access() & STATIC != 0 {
                nonnull(0, linker, code);
                code.push(W::LocalGet(0));
            } else {
                field(class, 0, 0, code);
            }
            return query(operation, linker, code);
        }
        Method::SymbolEquality(hash) => {
            if hash {
                field(class, 0, 0, code);
                code.push(W::Call(virtual_call(
                    Builtin::String,
                    "hashCode",
                    "()I",
                    linker,
                )?));
            } else {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                field(class, 0, 0, code);
                field(class, 0, 1, code);
                code.extend([
                    W::Call(linker.string_equals()),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
        }
        Method::Parameters(list) => {
            let owner = MethodTypeDesc.builtin();
            if list {
                collections::snapshot_list(linker, code, |linker, code| {
                    code.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(
                            owner,
                            "parameterArray",
                            "()[Ljava/lang/constant/ClassDesc;",
                            linker,
                        )?),
                    ]);
                    Ok(())
                })?;
            } else {
                let array = linker.classes.load("[Ljava/lang/constant/ClassDesc;")?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(owner, "parameterCount", "()I", linker)?),
                    W::LocalTee(1),
                    W::ArrayNewDefault(array),
                    W::LocalSet(2),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(3),
                    W::LocalGet(1),
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(2),
                    cast(array),
                    W::LocalGet(3),
                    W::LocalGet(0),
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        owner,
                        "parameterType",
                        "(I)Ljava/lang/constant/ClassDesc;",
                        linker,
                    )?),
                    W::ArraySet(array),
                    W::LocalGet(3),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(3),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(2),
                ]);
                return Ok(vec![ValType::I32, PAYLOAD, ValType::I32]);
            }
        }
        _ => unreachable!(),
    }
    Ok(Vec::new())
}

fn query<R: Read + Seek>(
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let indexed = matches!(operation, sym::ARRAY | sym::PARAMETER);
    let number = 1 + u32::from(indexed);
    let text = number + 1;
    let op = if operation == sym::ONE_DIMENSION {
        sym::ARRAY
    } else {
        operation
    };
    code.extend(standard::backing(string, chars));
    code.extend([
        W::I32Const(op),
        if indexed {
            W::LocalGet(1)
        } else {
            W::I32Const(1)
        },
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::SymbolicDescriptor)),
        W::LocalSet(text),
        W::LocalTee(number),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    throw(
        if op == sym::PARAMETER {
            Builtin::ArrayIndexOutOfBoundsException
        } else {
            Builtin::IllegalArgumentException
        },
        linker,
        code,
    );
    code.push(W::End);
    match op {
        sym::COUNT | sym::IS_ARRAY | sym::PRIMITIVE | sym::REFERENCE => {
            code.push(W::LocalGet(number))
        }
        sym::CLASS | sym::METHOD => {
            let result = if op == sym::METHOD {
                MethodSymbol
            } else {
                ClassSymbol
            };
            code.extend([
                W::LocalGet(0),
                W::StructNew(linker.builtin_instance(result.builtin())),
            ]);
        }
        _ => {
            if op == sym::COMPONENT {
                code.extend([
                    W::LocalGet(text),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                ]);
            }
            code.extend([W::LocalGet(text), cast(chars), W::StructNew(string)]);
            if matches!(
                op,
                sym::BINARY
                    | sym::INTERNAL
                    | sym::ENTRY
                    | sym::ARRAY
                    | sym::COMPONENT
                    | sym::PARAMETER
                    | sym::RETURN
            ) {
                code.push(W::StructNew(linker.builtin_instance(ClassSymbol.builtin())));
            }
        }
    }
    Ok(vec![ValType::I32, ARRAY])
}
