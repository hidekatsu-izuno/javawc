//! Java file manager lookups and read-only JAR file objects.

use anyhow::Context;
use wasm_encoder::RefType;

use crate::wasm::archive_runtime::compiler_files as abi;

use super::*;

pub(super) const ARCHIVE: Builtin = Builtin::Compiler(ArchiveFileObject);
pub(super) const ARCHIVE_PATH: u32 = 2;
pub(in crate::wasm::bytecode::compiler) const ARCHIVE_MEMBER: u32 = 3;
const ARCHIVE_BASENAME: u32 = 4;
pub(super) const ARCHIVE_CHARSET: u32 = 5;
pub(super) const ARCHIVE_TOKEN: u32 = 6;
pub(in crate::wasm::bytecode::compiler) const ARCHIVE_FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::Ref(RefType::EXTERNREF),
];
const LOCATION_KIND: Builtin = Builtin::Compiler(FileManagerLocation);

#[derive(Clone, Copy)]
pub(super) enum Lookup {
    List,
    Find(bool),
}

struct Search {
    string: u32,
    chars: u32,
    storage: u32,
}

impl Search {
    const BATCH: u32 = 5;
    const STATUS: u32 = 6;
    const MESSAGE: u32 = 7;
    const RESULT: u32 = 8;
    const INDEX: u32 = 9;
    const KIND_INDEX: u32 = 10;
    const MEMBER_TOKEN: u32 = 11;
    const PATH_TEXT: u32 = 12;
    const MEMBER: u32 = 13;
    const URI: u32 = 14;
    const BASENAME: u32 = 15;
    const FILE: u32 = 16;
    const KIND_OBJECT: u32 = 17;

    fn locals(mode: Lookup) -> Vec<ValType> {
        let mut locals = Vec::new();
        if matches!(mode, Lookup::Find(_)) {
            locals.push(PAYLOAD);
        }
        locals.extend([
            ValType::Ref(RefType::EXTERNREF),
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::Ref(RefType::EXTERNREF),
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
        ]);
        locals
    }

    fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        linker.classes.load("[Ljava/lang/Object;")?;
        Ok(Self {
            string: linker.runtime_string(),
            chars: linker.classes.load("[C")?,
            storage: linker
                .classes
                .reference_array()
                .context("compiler file manager list")?,
        })
    }

    fn text(&self, local: u32, code: &mut Vec<W<'static>>) {
        code.extend(standard::text(local, self.string, self.chars));
    }

    fn wrap_text(&self, local: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(local),
            W::RefCastNonNull(HeapType::Concrete(self.chars)),
            W::StructNew(self.string),
        ]);
    }

    fn location_paths<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        get_paths(0, W::LocalGet(1), linker, code)?;
        code.extend([
            W::LocalTee(Self::RESULT),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            W::LocalGet(Self::RESULT),
            W::Call(virtual_call(
                Builtin::Collections(collections::Class::Collection),
                "toArray",
                "()[Ljava/lang/Object;",
                linker,
            )?),
            W::End,
            W::RefCastNullable(HeapType::Concrete(self.storage)),
        ]);
        Ok(())
    }

    fn submit<R: Read + Seek>(
        &self,
        mode: Lookup,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        require_package_location(linker, code)?;
        nonnull(2, linker, code);
        nonnull(3, linker, code);
        self.location_paths(linker, code)?;
        self.text(2, code);
        if matches!(mode, Lookup::Find(true)) {
            self.text(3, code);
        } else {
            code.push(W::RefNull(HeapType::Concrete(self.chars)));
        }
        let mode_value = match mode {
            Lookup::List => abi::LIST,
            Lookup::Find(false) => abi::FIND_JAVA,
            Lookup::Find(true) => abi::FIND_RESOURCE,
        };
        code.push(W::I32Const(mode_value));
        match mode {
            Lookup::Find(false) => ordinal(3, linker, code),
            Lookup::Find(true) => code.push(W::I32Const(0)),
            Lookup::List => list_flags(linker, code)?,
        }
        code.push(W::I32Const(i32::from(linker.classes.target_release())));
        let manager = linker.classes.load_builtin(MANAGER);
        field(manager, JAR_RELEASE, 0, code);
        field(manager, ARCHIVES, 0, code);
        code.push(W::RefAsNonNull);
        let import = if linker.classes.target_release() >= 11 {
            modules::system_name(1, linker, code);
            code.extend([
                W::LocalTee(Self::MESSAGE),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::RefNull(NULL_REF),
                W::Else,
            ]);
            self.text(Self::MESSAGE, code);
            code.extend([W::End, W::RefCastNullable(HeapType::Concrete(self.chars))]);
            Import::SearchJavaCompilerFilesInModule
        } else {
            Import::SearchJavaCompilerFiles
        };
        code.extend([
            W::Call(linker.import(import)),
            W::LocalSet(Self::BATCH),
            W::LocalSet(Self::MESSAGE),
            W::LocalTee(Self::STATUS),
            W::If(BlockType::Empty),
        ]);
        self.wrap_text(Self::MESSAGE, code);
        code.extend([
            W::LocalSet(Self::MESSAGE),
            W::LocalGet(Self::STATUS),
            W::I32Const(abi::BAD_NAME),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(Self::MESSAGE),
            code,
        );
        code.push(W::End);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IOException),
            W::LocalGet(Self::MESSAGE),
            code,
        );
        code.push(W::End);
        Ok(())
    }

    fn next_file<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        code.extend([
            W::LocalGet(Self::BATCH),
            W::RefAsNonNull,
            W::LocalGet(Self::INDEX),
            W::I32Const(0),
            W::ArrayNewDefault(self.chars),
            W::Call(linker.import(Import::JavaCompilerFileAt)),
            W::LocalSet(Self::MEMBER_TOKEN),
            W::LocalSet(Self::BASENAME),
            W::LocalSet(Self::URI),
            W::LocalSet(Self::MEMBER),
            W::LocalSet(Self::PATH_TEXT),
            W::LocalTee(Self::KIND_INDEX),
            W::I32Const(0),
            W::I32LtS,
            W::BrIf(1),
        ]);
        select_kind(Self::KIND_INDEX, linker, code);
        code.extend([
            W::LocalSet(Self::KIND_OBJECT),
            W::LocalGet(Self::MEMBER_TOKEN),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        self.wrap_text(Self::PATH_TEXT, code);
        path_from_string(linker, code)?;
        code.push(W::LocalSet(Self::FILE));
        path_file(Self::FILE, Self::KIND_OBJECT, linker, code)?;
        code.push(W::Else);
        self.archive(linker, code)?;
        code.extend([W::End, W::LocalSet(Self::FILE)]);
        Ok(())
    }

    fn archive<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let uri = Builtin::Http(super::super::super::http::Class::Uri);
        let create_uri = static_call(uri, "create", "(Ljava/lang/String;)Ljava/net/URI;", linker)?;
        let archive = linker.builtin_instance(ARCHIVE);
        self.wrap_text(Self::URI, code);
        code.extend([W::Call(create_uri), W::LocalGet(Self::KIND_OBJECT)]);
        for local in [Self::PATH_TEXT, Self::MEMBER, Self::BASENAME] {
            self.wrap_text(local, code);
        }
        let manager = linker.classes.load_builtin(MANAGER);
        field(manager, CHARSET, 0, code);
        code.extend([W::LocalGet(Self::MEMBER_TOKEN), W::StructNew(archive)]);
        Ok(())
    }
}

pub(super) fn require_package_location<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    if linker.classes.target_release() >= 11 {
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                LOCATION_KIND,
                "isModuleOrientedLocation",
                "()Z",
                linker,
            )?),
            W::If(BlockType::Empty),
        ]);
        let message = concat::word("expected a package-oriented location", linker);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::Call(message),
            code,
        );
        code.push(W::End);
    }
    Ok(())
}

fn list_flags<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let class = linker.classes.load_builtin(KIND);
    let contains = virtual_call(
        Builtin::Collections(collections::Class::Set),
        "contains",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    code.extend([
        W::Call(linker.initialize(class)),
        W::LocalGet(4),
        W::I32Const(4),
        W::I32Shl,
    ]);
    for (index, name) in file_objects::KINDS.iter().enumerate() {
        code.extend([
            W::LocalGet(3),
            W::GlobalGet(linker.object_constant(KIND, name).index),
            W::Call(contains),
            W::I32Const(index as i32),
            W::I32Shl,
            W::I32Or,
        ]);
    }
    Ok(())
}

fn select_kind<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let class = linker.classes.load_builtin(KIND);
    code.extend([
        W::Call(linker.initialize(class)),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for (index, name) in file_objects::KINDS.iter().enumerate() {
        code.extend([
            W::LocalGet(local),
            W::I32Const(index as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::GlobalGet(linker.object_constant(KIND, name).index),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([W::Unreachable, W::End]);
}

pub(super) fn lookup<R: Read + Seek>(
    mode: Lookup,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let search = Search::new(linker)?;
    search.submit(mode, linker, code)?;
    let list = if matches!(mode, Lookup::List) {
        let list = ListBuilder::new(linker)?;
        list.allocate(Search::RESULT, code);
        Some(list)
    } else {
        None
    };
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(Search::BATCH),
        W::RefIsNull,
        W::BrIf(0),
        W::Loop(BlockType::Empty),
    ]);
    search.next_file(linker, code)?;
    if let Some(list) = list {
        list.append(Search::RESULT, Search::FILE, code);
        code.extend([
            W::LocalGet(Search::INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(Search::INDEX),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(Search::RESULT),
        ]);
    } else {
        code.extend([
            W::LocalGet(Search::FILE),
            W::Return,
            W::End,
            W::End,
            W::RefNull(NULL_REF),
        ]);
    }
    Ok(Search::locals(mode))
}

pub(super) fn infer_name<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // location_paths shares the result slot used by lookup.
    let search = Search::new(linker)?;
    require_package_location(linker, code)?;
    nonnull(2, linker, code);
    let archive = linker.classes.load_builtin(ARCHIVE);
    modules::system_name(1, linker, code);
    code.extend([
        W::LocalTee(3),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    search.location_paths(linker, code)?;
    code.extend([
        W::Else,
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(archive)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    system_member(archive, 2, linker, code)?;
    code.extend([
        W::Else,
        W::I32Const(0),
        W::End,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::Call(concat::word("jrt:/", linker)),
        W::LocalGet(3),
        W::Call(linker.concatenate_strings(2)),
        W::ArrayNewFixed {
            array_type_index: search.storage,
            array_size: 1,
        },
        W::End,
        W::RefCastNullable(HeapType::Concrete(search.storage)),
    ]);
    code.extend([
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(archive)),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(archive, ARCHIVE_PATH, 2, code);
    code.push(W::Else);
    let file = require_path_file(2, linker, code);
    field(file, FILE_PATH, 2, code);
    code.extend([
        W::Call(virtual_call(PATH, "toString", STR, linker)?),
        W::End,
        W::LocalSet(3),
    ]);
    search.text(3, code);
    code.extend([
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(archive)),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(archive, ARCHIVE_MEMBER, 2, code);
    code.push(W::LocalSet(3));
    search.text(3, code);
    code.extend([
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::RefCastNullable(HeapType::Concrete(search.chars)),
        W::Call(linker.import(Import::InferJavaCompilerBinaryName)),
        W::LocalTee(3),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    search.wrap_text(3, code);
    code.push(W::End);
    Ok(vec![PAYLOAD; 6])
}

pub(super) fn archive_name<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.classes.load_builtin(ARCHIVE);
    if linker.classes.target_release() >= 11 {
        system_member(class, 0, linker, code)?;
        let uri = Builtin::Http(super::super::super::http::Class::Uri);
        code.extend([
            W::If(BlockType::Empty),
            W::Call(concat::word("/modules", linker)),
        ]);
        field(class, file_objects::JAVA_FILE_URI, 0, code);
        code.extend([
            W::Call(virtual_call(uri, "getPath", STR, linker)?),
            W::Call(linker.concatenate_strings(2)),
            W::Return,
            W::End,
        ]);
    }
    field(class, ARCHIVE_PATH, 0, code);
    let separator = if linker.classes.target_release() < 11 {
        "("
    } else {
        "(/"
    };
    code.push(W::Call(concat::word(separator, linker)));
    field(class, ARCHIVE_MEMBER, 0, code);
    code.extend([
        W::Call(concat::word(")", linker)),
        W::Call(linker.concatenate_strings(4)),
    ]);
    Ok(vec![])
}

pub(super) fn system_member<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let uri = Builtin::Http(super::super::super::http::Class::Uri);
    field(class, file_objects::JAVA_FILE_URI, local, code);
    code.extend([
        W::Call(virtual_call(uri, "getScheme", STR, linker)?),
        W::Call(concat::word("jrt", linker)),
        W::Call(linker.string_equals()),
    ]);
    Ok(())
}

pub(super) fn archive_compatible<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    nonnull(2, linker, code);
    let class = linker.classes.load_builtin(ARCHIVE);
    field(class, file_objects::JAVA_FILE_KIND, 0, code);
    code.extend([
        W::LocalGet(2),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(1),
    ]);
    let kind = linker.classes.load_builtin(KIND);
    field(kind, file_objects::JAVA_FILE_EXTENSION, 2, code);
    code.push(W::Call(linker.concatenate_strings(2)));
    field(class, ARCHIVE_BASENAME, 0, code);
    code.push(W::Call(linker.string_equals()));
    Ok(vec![])
}

pub(super) fn archive_equals<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.classes.load_builtin(ARCHIVE);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    let equal = linker.string_equals();
    for index in [ARCHIVE_PATH, ARCHIVE_MEMBER] {
        field(class, index, 0, code);
        field(class, index, 1, code);
        code.push(W::Call(equal));
    }
    code.push(W::I32And);
    Ok(vec![])
}

pub(super) fn archive_hash<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.classes.load_builtin(ARCHIVE);
    let hash = virtual_call(Builtin::String, "hashCode", "()I", linker)?;
    field(class, ARCHIVE_PATH, 0, code);
    code.extend([W::Call(hash), W::I32Const(31), W::I32Mul]);
    field(class, ARCHIVE_MEMBER, 0, code);
    code.extend([W::Call(hash), W::I32Add]);
    Ok(vec![])
}
