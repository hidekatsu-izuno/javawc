use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::Import,
        bytecode::{
            collections, concat,
            documents::{nonnull, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG},
            link::{Linker, NULL_REF},
            nio,
            sam::Sam,
        },
    },
};

use super::factory;

const BUFFER: Builtin = Builtin::Nio(nio::Class::ByteBuffer);
const SET: Builtin = Builtin::Collections(collections::Class::Set);
const NEEDS_PACKAGES: i32 = 4;

pub(super) fn read<R: Read + Seek>(
    buffer: bool,
    supplier: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let token = 1 + u32::from(supplier);
    let consumed = token + 1;
    let flags = token + 2;
    let text = token + 3;
    let packages = token + 4;
    let bytes = token + 5;
    if supplier {
        nonnull(1, linker, code);
    }
    if buffer {
        buffer_bytes(bytes, linker, code)?;
    } else {
        let stream = linker.classes.load_builtin(Builtin::InputStream);
        let (read, _) = linker.special_call(
            stream,
            &MethodRef {
                class: Builtin::InputStream.name().into(),
                name: "readAllBytes".into(),
                descriptor: "()[B".into(),
            },
            false,
        )?;
        code.extend([W::LocalGet(0), W::Call(read)]);
    }
    let byte_array = linker.classes.load("[B")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(byte_array)),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::I32Const(i32::from(linker.classes.preview_enabled())),
        W::Call(linker.import(Import::ReadModuleDescriptor)),
        W::StructNew(string),
        W::LocalSet(text),
        W::LocalSet(flags),
        W::LocalSet(consumed),
        W::LocalTee(token),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let invalid = linker.exception(Builtin::InvalidModuleDescriptorException);
    exceptions::throw_new_with_message(invalid, W::LocalGet(text), code);
    code.push(W::End);

    if buffer {
        let position = virtual_call(Builtin::Nio(nio::Class::Buffer), "position", "()I", linker)?;
        let set_position = virtual_call(BUFFER, "position", "(I)Ljava/nio/ByteBuffer;", linker)?;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(0),
            W::Call(position),
            W::LocalGet(consumed),
            W::I32Add,
            W::Call(set_position),
            W::Drop,
        ]);
    }
    if supplier {
        code.extend([
            W::LocalGet(flags),
            W::I32Const(NEEDS_PACKAGES),
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        supplied_packages(buffer, packages, linker, code)?;
        code.extend([
            W::LocalGet(packages),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.push(W::LocalGet(packages));
        let set_class = linker.classes.load_builtin(SET);
        linker.type_test(set_class, code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ClassCastException),
        ));
        code.push(W::End);
        code.push(W::LocalGet(packages));
        let set = Builtin::Collections(collections::Class::Collection);
        let contains_all = virtual_call(set, "containsAll", "(Ljava/util/Collection;)Z", linker)?;
        code.push(W::LocalGet(token));
        names(false, linker, code)?;
        code.extend([W::Call(contains_all), W::I32Eqz, W::If(BlockType::Empty)]);
        let message = concat::word("package finder omitted a declared package", linker);
        exceptions::throw_new_with_message(invalid, W::Call(message), code);
        code.push(W::End);
        let copy = factory(
            SET,
            "copyOf",
            "(Ljava/util/Collection;)Ljava/util/Set;",
            linker,
        )?;
        code.extend([
            W::LocalGet(packages),
            W::Call(copy),
            W::LocalSet(packages),
            W::End,
            W::End,
        ]);
    }
    descriptor(token, flags, text, packages, linker, code)?;
    Ok(vec![
        ValType::Ref(RefType::EXTERNREF),
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

pub(in crate::wasm::bytecode::language) fn descriptor<R: Read + Seek>(
    token: u32,
    flags: u32,
    text: u32,
    packages: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(super::Kind::Descriptor.implementation());
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::LocalGet(text),
        W::I32Const(0),
        W::LocalGet(flags),
        W::LocalGet(packages),
        W::RefNull(NULL_REF),
        W::LocalGet(token),
    ]);
    for selector in [0, 1] {
        code.extend([
            W::LocalGet(token),
            W::RefAsNonNull,
            W::I32Const(selector),
            W::I32Const(0),
            W::ArrayNewDefault(chars),
            W::Call(linker.import(Import::ModuleDescriptorText)),
            W::LocalTee(text),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            W::LocalGet(text),
            W::RefCastNonNull(HeapType::Concrete(chars)),
            W::StructNew(string),
            W::End,
        ]);
    }
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
    ]);
    code.push(W::StructNew(class));
    Ok(())
}

fn buffer_bytes<R: Read + Seek>(
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[B")?;
    let remaining = virtual_call(Builtin::Nio(nio::Class::Buffer), "remaining", "()I", linker)?;
    let position = virtual_call(Builtin::Nio(nio::Class::Buffer), "position", "()I", linker)?;
    let get_int = virtual_call(BUFFER, "getInt", "(I)I", linker)?;
    let duplicate = virtual_call(BUFFER, "duplicate", "()Ljava/nio/ByteBuffer;", linker)?;
    let get = virtual_call(BUFFER, "get", "([B)Ljava/nio/ByteBuffer;", linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(remaining),
        W::I32Const(4),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(0),
        W::Call(position),
        W::Call(get_int),
        W::I32Const(0xcafe_babe_u32 as i32),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    let error = linker.exception(Builtin::InvalidModuleDescriptorException);
    let magic = concat::word("Bad magic number", linker);
    exceptions::throw_new_with_message(error, W::Call(magic), code);
    code.extend([W::End, W::End]);
    code.extend([
        W::LocalGet(0),
        W::Call(remaining),
        W::ArrayNewDefault(array),
        W::LocalSet(bytes),
        W::LocalGet(0),
        W::Call(duplicate),
        W::LocalGet(bytes),
        W::Call(get),
        W::Drop,
        W::LocalGet(bytes),
    ]);
    Ok(())
}

fn supplied_packages<R: Read + Seek>(
    buffer: bool,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let supplier = Builtin::Sam(Sam::by_name("java/util/function/Supplier").expect("Supplier"));
    let get = virtual_call(supplier, "get", "()Ljava/lang/Object;", linker)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::LocalGet(1), W::Call(get), W::LocalSet(result), W::Br(2)]);
    exceptions::close_catch(code);
    code.push(W::LocalTee(result));
    let unchecked = linker.classes.load_builtin(Builtin::UncheckedIOException);
    linker.type_test(unchecked, code);
    code.push(W::If(BlockType::Empty));
    let cause = virtual_call(
        Builtin::UncheckedIOException,
        "getCause",
        "()Ljava/io/IOException;",
        linker,
    )?;
    code.extend([W::LocalGet(result), W::Call(cause)]);
    if buffer {
        code.push(W::LocalSet(result));
        let class = linker.exception(Builtin::UncheckedIOException);
        exceptions::wrap_cause(class, result, linker, code)?;
    }
    code.extend([
        W::Throw(TAG),
        W::End,
        W::LocalGet(result),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(())
}

pub(super) fn names<R: Read + Seek>(
    uses: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    linker.classes.load("[Ljava/lang/Object;")?;
    let array = linker.classes.reference_array().expect("Object array");
    let set = factory(SET, "of", "([Ljava/lang/Object;)Ljava/util/Set;", linker)?;
    code.extend([
        W::RefAsNonNull,
        W::I32Const(i32::from(uses)),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::StructNewDefault(string),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::Call(linker.import(Import::ModuleDescriptorNames)),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::Call(set),
    ]);
    Ok(())
}
