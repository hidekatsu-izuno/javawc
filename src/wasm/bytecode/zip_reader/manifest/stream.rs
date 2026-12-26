//! Streaming Manifest content through the standard Java I/O methods.

use super::*;

const WRITE: &str = "([BII)V";
const VERSION_HEADER: &str = "Manifest-Version";
const SIGNATURE_HEADER: &str = "Signature-Version";
const GET_VALUE: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const PUT_VALUE: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
const EXTERN: ValType = ValType::Ref(RefType::EXTERNREF);

pub(super) fn read<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUFFER: u32 = 2;
    const COUNT: u32 = 3;
    const STATE: u32 = 4;
    const TEMPLATE: u32 = 5;
    const CURRENT: u32 = 6;
    const RECORD_NAME: u32 = 7;
    const RECORD_VALUE: u32 = 8;
    const RECORD: u32 = 9;
    const SECTION_NAME: u32 = 10;
    const CHUNK: i32 = 8192;

    nonnull(1, linker, code);
    let read = virtual_call(Builtin::InputStream, "read", "([BII)I", linker)?;
    let bytes = linker.classes.load("[B")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let release = i32::from(linker.classes.target_release());
    code.extend([
        W::I32Const(CHUNK),
        W::ArrayNewDefault(bytes),
        W::LocalSet(BUFFER),
        W::I32Const(release),
        W::Call(linker.import(Import::JarManifestRead)),
        W::LocalSet(STATE),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::LocalSet(TEMPLATE),
    ]);
    field(class, MAIN, 0, code);
    code.extend([
        W::LocalSet(CURRENT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(STATE),
        W::RefAsNonNull,
        W::LocalGet(TEMPLATE),
        cast(chars),
        W::Call(linker.import(Import::JarManifestNext)),
        W::LocalSet(RECORD_VALUE),
        W::LocalSet(RECORD_NAME),
        W::LocalTee(RECORD),
        W::I32Const(abi::END),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(RECORD),
        W::I32Const(abi::NEED_INPUT),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(BUFFER),
        W::I32Const(0),
        W::I32Const(CHUNK),
        W::Call(read),
        W::LocalSet(COUNT),
        W::LocalGet(STATE),
        W::RefAsNonNull,
        W::LocalGet(BUFFER),
        cast(bytes),
        W::LocalGet(COUNT),
        W::Call(linker.import(Import::JarManifestPush)),
        W::Br(1),
        W::End,
        W::LocalGet(RECORD_NAME),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(SECTION_NAME),
        W::LocalGet(RECORD),
        W::I32Const(abi::INVALID),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::LocalGet(SECTION_NAME),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(RECORD),
        W::I32Const(abi::SECTION),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(class, ENTRIES, 0, code);
    code.extend([
        W::LocalGet(SECTION_NAME),
        W::Call(virtual_call(MAP, "get", KEY, linker)?),
        W::LocalTee(CURRENT),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let attributes = linker.builtin_instance(ATTRIBUTES);
    let init = constructor(ATTRIBUTES, "()V", class, linker)?;
    code.extend([
        W::StructNewDefault(attributes),
        W::LocalTee(CURRENT),
        W::Call(init),
    ]);
    field(class, ENTRIES, 0, code);
    code.extend([
        W::LocalGet(SECTION_NAME),
        W::LocalGet(CURRENT),
        W::Call(virtual_call(MAP, "put", PAIR, linker)?),
        W::Drop,
        W::End,
        W::Else,
        W::LocalGet(CURRENT),
        W::LocalGet(SECTION_NAME),
        W::LocalGet(RECORD_VALUE),
        cast(chars),
        W::StructNew(string),
        W::Call(virtual_call(ATTRIBUTES, "putValue", PUT_VALUE, linker)?),
        W::Drop,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        EXTERN,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

pub(super) fn write<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ATTR: u32 = 2;
    const VERSION_KEY: u32 = 3;
    const VERSION_VALUE: u32 = 4;
    const HEADER_NAME: u32 = 5;
    const HEADER_VALUE: u32 = 6;
    const TEMPLATE: u32 = 7;
    const OUTPUT_BYTES: u32 = 8;
    const SECTIONS: u32 = 9;
    const SECTION_ITERATOR: u32 = 10;
    const SECTION_ENTRY: u32 = 11;
    const ATTR_ITERATOR: u32 = 12;
    const ATTR_ENTRY: u32 = 13;

    nonnull(1, linker, code);
    let bytes = linker.classes.load("[B")?;
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(bytes),
        W::LocalSet(TEMPLATE),
    ]);
    let fold = Header {
        template: TEMPLATE,
        bytes: OUTPUT_BYTES,
        name: HEADER_NAME,
        value: HEADER_VALUE,
    };
    field(class, MAIN, 0, code);
    code.push(W::LocalSet(ATTR));
    let get_value = virtual_call(ATTRIBUTES, "getValue", GET_VALUE, linker)?;
    for (index, version) in [VERSION_HEADER, SIGNATURE_HEADER].into_iter().enumerate() {
        code.extend([
            W::Call(concat::word(version, linker)),
            W::LocalSet(VERSION_KEY),
            W::LocalGet(ATTR),
            W::LocalGet(VERSION_KEY),
            W::Call(get_value),
            W::LocalTee(VERSION_VALUE),
            W::RefIsNull,
        ]);
        if index == 0 {
            code.push(W::If(BlockType::Empty));
        } else {
            code.extend([W::Drop, W::End]);
        }
    }
    // Supply a version only on output, leaving the caller's attributes intact.
    code.extend([
        W::LocalGet(VERSION_VALUE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(ATTR),
        W::Call(virtual_call(ATTRIBUTES, "isEmpty", "()Z", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word(VERSION_HEADER, linker)),
        W::LocalSet(VERSION_KEY),
        W::Call(concat::word("1.0", linker)),
        W::LocalSet(VERSION_VALUE),
        W::End,
        W::End,
        W::LocalGet(VERSION_VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(VERSION_KEY),
        W::LocalSet(HEADER_NAME),
        W::LocalGet(VERSION_VALUE),
        W::LocalSet(HEADER_VALUE),
    ]);
    fold.write(true, linker, code)?;
    fold.attributes(
        ATTR,
        ATTR_ITERATOR,
        ATTR_ENTRY,
        Some(VERSION_KEY),
        linker,
        code,
    )?;
    code.push(W::End);
    blank_line(linker, code)?;
    field(class, ENTRIES, 0, code);
    code.push(W::LocalSet(SECTIONS));
    begin_entries(SECTIONS, SECTION_ITERATOR, MAP, linker, code)?;
    next_entry(SECTION_ITERATOR, SECTION_ENTRY, linker, code)?;
    code.extend([
        W::Call(concat::word("Name", linker)),
        W::LocalSet(HEADER_NAME),
    ]);
    entry_member(SECTION_ENTRY, "getKey", linker, code)?;
    let string = linker.runtime_string();
    linker.checked_cast(string, HEADER_VALUE, code);
    code.push(W::LocalSet(HEADER_VALUE));
    concat::object_string(HEADER_VALUE, linker, code)?;
    code.push(W::LocalSet(HEADER_VALUE));
    fold.write(false, linker, code)?;
    entry_member(SECTION_ENTRY, "getValue", linker, code)?;
    let attributes = linker.classes.load_builtin(ATTRIBUTES);
    linker.checked_cast(attributes, ATTR, code);
    code.push(W::LocalSet(ATTR));
    nonnull(ATTR, linker, code);
    fold.attributes(ATTR, ATTR_ITERATOR, ATTR_ENTRY, None, linker, code)?;
    blank_line(linker, code)?;
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::OutputStream, "flush", "()V", linker)?),
    ]);
    Ok(vec![PAYLOAD; 12])
}

#[derive(Clone, Copy)]
struct Header {
    template: u32,
    bytes: u32,
    name: u32,
    value: u32,
}

impl Header {
    fn write<R: Read + Seek>(
        self,
        version: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let chars = linker.classes.load("[C")?;
        let bytes = linker.classes.load("[B")?;
        let string = linker.runtime_string();
        field(string, 0, self.name, code);
        code.push(cast(chars));
        field(string, 0, self.value, code);
        let flags = i32::from(version) * abi::VERSION_LINE
            | i32::from(linker.classes.target_release() == 8) * abi::LEGACY_FOLD;
        code.extend([
            cast(chars),
            W::LocalGet(self.template),
            cast(bytes),
            W::I32Const(flags),
            W::Call(linker.import(Import::JarManifestFold)),
            W::LocalSet(self.bytes),
            W::LocalGet(1),
            W::LocalGet(self.bytes),
            W::I32Const(0),
            W::LocalGet(self.bytes),
            cast(bytes),
            W::ArrayLen,
            W::Call(virtual_call(Builtin::OutputStream, "write", WRITE, linker)?),
        ]);
        Ok(())
    }

    fn attributes<R: Read + Seek>(
        self,
        attrs: u32,
        iter: u32,
        entry: u32,
        skip: Option<u32>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        begin_entries(attrs, iter, ATTRIBUTES, linker, code)?;
        next_entry(iter, entry, linker, code)?;
        entry_member(entry, "getKey", linker, code)?;
        code.push(W::LocalSet(self.name));
        nonnull(self.name, linker, code);
        code.extend([
            W::LocalGet(self.name),
            W::Call(linker.object_to_string()?),
            W::LocalSet(self.name),
        ]);
        if let Some(skip) = skip {
            code.extend([
                W::LocalGet(self.name),
                W::LocalGet(skip),
                W::Call(virtual_call(
                    Builtin::String,
                    "equalsIgnoreCase",
                    "(Ljava/lang/String;)Z",
                    linker,
                )?),
                W::BrIf(0),
            ]);
        }
        entry_member(entry, "getValue", linker, code)?;
        let string = linker.runtime_string();
        linker.checked_cast(string, self.value, code);
        code.push(W::LocalSet(self.value));
        concat::object_string(self.value, linker, code)?;
        code.push(W::LocalSet(self.value));
        self.write(false, linker, code)?;
        code.extend([W::Br(0), W::End, W::End]);
        Ok(())
    }
}

fn blank_line<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let write = virtual_call(Builtin::OutputStream, "write", "(I)V", linker)?;
    for value in [13, 10] {
        code.extend([W::LocalGet(1), W::I32Const(value), W::Call(write)]);
    }
    Ok(())
}
