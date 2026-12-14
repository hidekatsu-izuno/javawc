//! Immutable symbolic class and method descriptors backed by a guest String.
mod compose;
pub(super) mod parts;
use super::*;
use crate::wasm::bytecode::{documents::throw, standard};

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match method {
        Method::Compose(op) => return compose::emit(op, class, linker, code),
        Method::Resolve(false) => return resolve_class(class, linker, code),
        Method::Resolve(true) => return resolve_method(class, linker, code),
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
        Method::Symbol(op @ (sym::PARAMETER | sym::RETURN)) => {
            return parts::get(op, class, linker, code);
        }
        Method::Symbol(operation) => {
            if method.access() & STATIC != 0 {
                nonnull(0, linker, code);
                code.push(W::LocalGet(0));
            } else {
                text(class, 0, linker, code)?;
            }
            return query(operation, linker, code);
        }
        Method::SymbolEquality(hash) => {
            if hash {
                text(class, 0, linker, code)?;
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
                text(class, 0, linker, code)?;
                text(class, 1, linker, code)?;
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
            code.push(W::LocalGet(0));
            constants::wrap(op == sym::METHOD, 0, linker, code)?;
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
                // Component queries keep local 0 alive for their cache update.
                let scratch = if matches!(op, sym::PARAMETER | sym::RETURN) {
                    text + 2
                } else {
                    0
                };
                constants::wrap(false, scratch, linker, code)?;
            }
        }
    }
    Ok(vec![ValType::I32, ARRAY])
}

// The descriptor renderer separates a hidden class suffix with a dot.
// This also catches hidden components nested inside array and method types.
pub(in crate::wasm::bytecode) fn describe<R: Read + Seek>(
    class: u32,
    method: bool,
    text: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalTee(text),
        W::I32Const(i32::from(b'.')),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", linker)?),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(text),
    ]);
    if method {
        parts::empty(code);
        code.push(W::StructNew(
            linker.builtin_instance(MethodSymbol.builtin()),
        ));
    } else {
        constants::wrap(false, text, linker, code)?;
    }
    code.extend([W::Else, W::RefNull(NULL_REF), W::End]);
    optional(class, linker, code)
}

fn resolve_class<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::boxing::Primitive;
    const TEXT: u32 = 2;
    const RANK: u32 = 3;
    const TAG: u32 = 4;
    const MIRROR: u32 = 5;
    // The symbol factories have already checked the descriptor grammar.
    field(class, 0, 0, code);
    code.extend([
        W::LocalSet(TEXT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(TEXT),
        W::LocalGet(RANK),
        W::Call(virtual_call(Builtin::String, "charAt", "(I)C", linker)?),
        W::LocalTee(TAG),
        W::I32Const(i32::from(b'[')),
        W::I32Ne,
        W::BrIf(1),
        W::LocalGet(RANK),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(RANK),
        W::Br(0),
        W::End,
        W::End,
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for primitive in Primitive::VALUES.into_iter().chain([Primitive::Void]) {
        code.extend([
            W::LocalGet(TAG),
            W::I32Const(i32::from(primitive.descriptor().as_bytes()[0])),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(linker.primitive_mirror(primitive).1),
            W::Br(1),
            W::End,
        ]);
    }
    // Use the caller's lookup for access and loader checks without initializing the class.
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(TEXT),
        W::LocalGet(RANK),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(TEXT),
        W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
        W::I32Const(1),
        W::I32Sub,
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            linker,
        )?),
        W::I32Const(i32::from(b'/')),
        W::I32Const(i32::from(b'.')),
        W::Call(virtual_call(
            Builtin::String,
            "replace",
            "(CC)Ljava/lang/String;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Language(language::Class::MethodHandlesLookup),
            "findClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            linker,
        )?),
        W::End,
        W::LocalSet(MIRROR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(RANK),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(MIRROR),
        W::Call(virtual_call(
            Builtin::Class,
            "arrayType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::LocalSet(MIRROR),
        W::LocalGet(RANK),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(RANK),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(MIRROR),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD])
}

fn resolve_method<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::reflection::generic::types::Class as Generic;
    const RESULT: u32 = 2;
    const INDEX: u32 = 3;
    let method = Builtin::Language(language::Class::MethodType);
    let lookup = Builtin::Language(language::Class::MethodHandlesLookup);
    let access = virtual_call(
        lookup,
        "accessClass",
        "(Ljava/lang/Class;)Ljava/lang/Class;",
        linker,
    )?;
    nonnull(1, linker, code);
    let unwrap_missing = linker.classes.target_release() >= 25;
    if unwrap_missing {
        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
    }
    text(class, 0, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            lookup,
            "lookupClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Class,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            linker,
        )?),
        W::Call(static_call(
            class,
            method,
            "fromMethodDescriptorString",
            "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalSet(RESULT),
    ]);
    // Java 25 propagates the underlying ClassNotFoundException. Earlier
    // supported releases expose the MethodType parser's TypeNotPresentException.
    if unwrap_missing {
        code.push(W::Br(2));
        exceptions::close_catch(code);
        let missing = linker.exception(Builtin::Generic(Generic::MissingType));
        code.extend([
            W::LocalTee(RESULT),
            W::RefTestNonNull(HeapType::Concrete(missing)),
            W::If(BlockType::Empty),
        ]);
        field(missing, exceptions::CAUSE_FIELD, RESULT, code);
        code.extend([
            W::Throw(exceptions::TAG),
            W::End,
            W::LocalGet(RESULT),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    // Resolve the complete descriptor before checking accessibility, in
    // return-type then parameter order. Avoid copying the parameter array.
    code.extend([
        W::LocalGet(1),
        W::LocalGet(RESULT),
        W::Call(virtual_call(
            method,
            "returnType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(access),
        W::Drop,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(RESULT),
        W::Call(virtual_call(method, "parameterCount", "()I", linker)?),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(RESULT),
        W::LocalGet(INDEX),
        W::Call(virtual_call(
            method,
            "parameterType",
            "(I)Ljava/lang/Class;",
            linker,
        )?),
        W::Call(access),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

fn text<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if linker.classes.target_release() == 17
        && linker.classes.builtin(class) == Some(MethodSymbol.builtin())
    {
        code.extend([
            W::LocalGet(local),
            W::Call(virtual_call(
                MethodTypeDesc.builtin(),
                "descriptorString",
                TEXT,
                linker,
            )?),
        ]);
    } else {
        field(class, 0, local, code);
    }
    Ok(())
}
