//! Java file objects and calls to the archive runtime's preopened filesystem.

pub(super) mod path;
mod temporary;
mod uri;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{BRIDGE, MethodRef, PUBLIC, STATIC, SYNTHETIC},
    wasm::archive_runtime::{
        Import,
        filesystem::{ROOT, attribute, mutation, path_attributes, real_path, text},
    },
};

use super::{
    Body,
    documents::{nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    sam, standard,
};

const STRING: &str = "()Ljava/lang/String;";
const FILE: &str = "()Ljava/io/File;";
const BOOLEAN: &str = "()Z";
const LONG: &str = "()J";
const FILE_ARRAY: &str = "()[Ljava/io/File;";
const STRING_ARRAY: &str = "()[Ljava/lang/String;";
const COMPARE: &str = "(Ljava/io/File;)I";
const PATH: u32 = 0;

#[derive(Clone, Copy)]
pub(super) enum Constructor {
    Name,
    Strings,
    File,
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Construct(Constructor),
    Path,
    Text(i32, bool),
    Attribute(i32, bool),
    SetPermission(i32),
    SetReadOnly,
    SetOwnerPermission(&'static str),
    Mutate(i32),
    DeleteOnExit,
    Equals,
    Compare,
    CompareBridge,
    Hash,
    List {
        files: bool,
        filter: Option<sam::Sam>,
    },
    Roots,
    ToPath,
    ToUri,
    ToUrl,
    FromUri,
    ResolveFile(bool),
    CanonicalPath,
    Temporary(bool),
}

impl Method {
    const OPERATIONS: &[(&str, &str, Self)] = &[
        (
            "<init>",
            "(Ljava/lang/String;)V",
            Self::Construct(Constructor::Name),
        ),
        (
            "<init>",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            Self::Construct(Constructor::Strings),
        ),
        (
            "<init>",
            "(Ljava/io/File;Ljava/lang/String;)V",
            Self::Construct(Constructor::File),
        ),
        ("<init>", "(Ljava/net/URI;)V", Self::FromUri),
        ("getPath", STRING, Self::Path),
        ("toString", STRING, Self::Path),
        ("getName", STRING, Self::Text(text::NAME, false)),
        ("getParent", STRING, Self::Text(text::PARENT, false)),
        ("getParentFile", FILE, Self::Text(text::PARENT, true)),
        ("getAbsolutePath", STRING, Self::Text(text::ABSOLUTE, false)),
        ("getAbsoluteFile", FILE, Self::ResolveFile(false)),
        ("getCanonicalPath", STRING, Self::CanonicalPath),
        ("getCanonicalFile", FILE, Self::ResolveFile(true)),
        (
            "isAbsolute",
            BOOLEAN,
            Self::Attribute(attribute::IS_ABSOLUTE, false),
        ),
        (
            "isHidden",
            BOOLEAN,
            Self::Attribute(attribute::IS_HIDDEN, false),
        ),
        ("exists", BOOLEAN, Self::Attribute(attribute::EXISTS, false)),
        (
            "isFile",
            BOOLEAN,
            Self::Attribute(attribute::IS_FILE, false),
        ),
        (
            "isDirectory",
            BOOLEAN,
            Self::Attribute(attribute::IS_DIRECTORY, false),
        ),
        ("canRead", BOOLEAN, Self::Attribute(attribute::READ, false)),
        (
            "canWrite",
            BOOLEAN,
            Self::Attribute(attribute::WRITE, false),
        ),
        (
            "canExecute",
            BOOLEAN,
            Self::Attribute(attribute::EXECUTE, false),
        ),
        ("setReadable", "(ZZ)Z", Self::SetPermission(0o400)),
        ("setWritable", "(ZZ)Z", Self::SetPermission(0o200)),
        ("setExecutable", "(ZZ)Z", Self::SetPermission(0o100)),
        ("setReadOnly", BOOLEAN, Self::SetReadOnly),
        ("deleteOnExit", "()V", Self::DeleteOnExit),
        (
            "setReadable",
            "(Z)Z",
            Self::SetOwnerPermission("setReadable"),
        ),
        (
            "setWritable",
            "(Z)Z",
            Self::SetOwnerPermission("setWritable"),
        ),
        (
            "setExecutable",
            "(Z)Z",
            Self::SetOwnerPermission("setExecutable"),
        ),
        ("length", LONG, Self::Attribute(attribute::LENGTH, true)),
        (
            "lastModified",
            LONG,
            Self::Attribute(attribute::LAST_MODIFIED, true),
        ),
        (
            "getTotalSpace",
            LONG,
            Self::Attribute(attribute::TOTAL_SPACE, true),
        ),
        (
            "getFreeSpace",
            LONG,
            Self::Attribute(attribute::FREE_SPACE, true),
        ),
        (
            "getUsableSpace",
            LONG,
            Self::Attribute(attribute::USABLE_SPACE, true),
        ),
        ("createNewFile", BOOLEAN, Self::Mutate(mutation::CREATE)),
        ("delete", BOOLEAN, Self::Mutate(mutation::DELETE)),
        ("mkdir", BOOLEAN, Self::Mutate(mutation::MKDIR)),
        ("mkdirs", BOOLEAN, Self::Mutate(mutation::MKDIRS)),
        (
            "renameTo",
            "(Ljava/io/File;)Z",
            Self::Mutate(mutation::RENAME),
        ),
        (
            "setLastModified",
            "(J)Z",
            Self::Mutate(mutation::LAST_MODIFIED),
        ),
        ("equals", "(Ljava/lang/Object;)Z", Self::Equals),
        ("compareTo", COMPARE, Self::Compare),
        ("compareTo", "(Ljava/lang/Object;)I", Self::CompareBridge),
        ("hashCode", "()I", Self::Hash),
        (
            "list",
            STRING_ARRAY,
            Self::List {
                files: false,
                filter: None,
            },
        ),
        (
            "list",
            "(Ljava/io/FilenameFilter;)[Ljava/lang/String;",
            Self::List {
                files: false,
                filter: Some(sam::FILENAME_FILTER),
            },
        ),
        (
            "listFiles",
            FILE_ARRAY,
            Self::List {
                files: true,
                filter: None,
            },
        ),
        (
            "listFiles",
            "(Ljava/io/FilenameFilter;)[Ljava/io/File;",
            Self::List {
                files: true,
                filter: Some(sam::FILENAME_FILTER),
            },
        ),
        (
            "listFiles",
            "(Ljava/io/FileFilter;)[Ljava/io/File;",
            Self::List {
                files: true,
                filter: Some(sam::FILE_FILTER),
            },
        ),
        ("listRoots", FILE_ARRAY, Self::Roots),
        ("toPath", "()Ljava/nio/file/Path;", Self::ToPath),
        ("toURL", "()Ljava/net/URL;", Self::ToUrl),
        ("toURI", "()Ljava/net/URI;", Self::ToUri),
        (
            "createTempFile",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/io/File;",
            Self::Temporary(false),
        ),
        (
            "createTempFile",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/io/File;)Ljava/io/File;",
            Self::Temporary(true),
        ),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::OPERATIONS
            .iter()
            .find(|&&(method, signature, _)| (method, signature) == (name, descriptor))
            .map(|&(_, _, operation)| operation)
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::OPERATIONS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Roots | Self::Temporary(_) => STATIC,
                Self::CompareBridge => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let class = linker.builtin_instance(Builtin::File);
        let string = linker.runtime_string();
        let chars = linker.classes.load("[C")?;
        let layout = Layout {
            class,
            string,
            chars,
        };
        let release = i32::from(linker.classes.target_release());
        let mut locals = Vec::new();
        match self {
            Self::Temporary(explicit) => {
                locals = temporary::create(explicit, &layout, linker, &mut code)?
            }
            Self::Construct(kind) => {
                let child = if matches!(kind, Constructor::Name) {
                    1
                } else {
                    2
                };
                nonnull(child, linker, &mut code);
                code.extend([W::LocalGet(0), cast(class)]);
                code.extend(standard::text(child, string, chars));
                let operation = match kind {
                    Constructor::Name => {
                        code.push(W::RefNull(HeapType::Concrete(chars)));
                        text::NORMALIZE
                    }
                    Constructor::Strings | Constructor::File => {
                        layout.optional_parent(matches!(kind, Constructor::File), &mut code);
                        text::RESOLVE_CHILD
                    }
                };
                code.extend([
                    W::I32Const(operation),
                    W::Call(linker.import(Import::FilePathText)),
                    cast(chars),
                    W::StructNew(string),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: PATH,
                    },
                ]);
            }
            Self::Path => code.extend(layout.path(0)),
            Self::ResolveFile(canonical) => {
                let path = super::documents::virtual_call(
                    Builtin::File,
                    if canonical {
                        "getCanonicalPath"
                    } else {
                        "getAbsolutePath"
                    },
                    STRING,
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::Call(path), W::LocalSet(1)]);
                nonnull(1, linker, &mut code);
                code.extend([W::LocalGet(1), W::RefNull(NULL_REF), W::StructNew(class)]);
                locals.push(PAYLOAD);
            }
            Self::CanonicalPath => {
                code.extend(layout.units(0));
                code.extend([
                    W::I32Const(real_path::FILE_CANONICAL),
                    W::I32Const(release),
                    W::Call(linker.import(Import::PathReal)),
                    cast(chars),
                    W::StructNew(string),
                    W::LocalSet(1),
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IOException),
                    W::LocalGet(1),
                    &mut code,
                );
                code.extend([W::End, W::LocalGet(1)]);
                locals.push(PAYLOAD);
            }
            Self::ToUrl => locals = uri::to_url(&layout, linker, &mut code)?,
            Self::ToUri => locals = uri::from_file(&layout, linker, &mut code)?,
            Self::FromUri => locals = uri::to_file(&layout, linker, &mut code)?,
            Self::Text(operation, file) => {
                code.extend(layout.units(0));
                code.extend([
                    W::RefNull(HeapType::Concrete(chars)),
                    W::I32Const(operation),
                    W::Call(linker.import(Import::FilePathText)),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::StructNew(string),
                ]);
                if file {
                    code.push(W::RefNull(NULL_REF));
                    code.push(W::StructNew(class));
                }
                locals.push(PAYLOAD);
            }
            Self::Attribute(operation, wide) => {
                code.extend(layout.units(0));
                code.extend([
                    W::I32Const(operation),
                    W::I32Const(release),
                    W::Call(linker.import(Import::FileAttribute)),
                ]);
                if !wide {
                    code.push(W::I32WrapI64);
                }
            }
            Self::SetPermission(_) | Self::SetReadOnly => {
                code.extend(layout.units(0));
                if release < 25 {
                    // Older releases pass the empty pathname to the operating system.
                    let path = if matches!(self, Self::SetReadOnly) {
                        1
                    } else {
                        3
                    };
                    code.extend([
                        W::LocalTee(path),
                        cast(chars),
                        W::ArrayLen,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                        W::LocalGet(path),
                        cast(chars),
                    ]);
                    locals.push(PAYLOAD);
                }
                code.extend([W::I32Const(path_attributes::UPDATE_MODE), W::I32Const(1)]);
                if let Self::SetPermission(owner) = self {
                    let all = owner | (owner >> 3) | (owner >> 6);
                    code.extend([
                        W::I32Const(owner),
                        W::I32Const(all),
                        W::LocalGet(2),
                        W::Select,
                        W::I32Const(1),
                        W::I32Const(-1),
                        W::LocalGet(1),
                        W::Select,
                        W::I32Mul,
                    ]);
                } else {
                    code.push(W::I32Const(-0o222));
                }
                code.extend([
                    W::Call(linker.import(Import::FileAttributeValue)),
                    W::I32Eqz,
                ]);
            }
            Self::SetOwnerPermission(name) => {
                let setter = super::documents::virtual_call(Builtin::File, name, "(ZZ)Z", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::Call(setter),
                ]);
            }
            Self::DeleteOnExit => {
                linker.import(Import::DeleteFilesOnExit);
                code.extend(layout.units(0));
                code.extend([
                    W::I32Const(release),
                    W::Call(linker.import(Import::RegisterFileDeletion)),
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalStateException),
                    W::Call(super::concat::word("Shutdown in progress", linker)),
                    &mut code,
                );
                code.push(W::End);
            }
            Self::Mutate(operation) => {
                match operation {
                    mutation::RENAME => nonnull(1, linker, &mut code),
                    mutation::LAST_MODIFIED => {
                        code.extend([
                            W::LocalGet(1),
                            W::I64Const(0),
                            W::I64LtS,
                            W::If(BlockType::Empty),
                        ]);
                        code.extend(exceptions::throw_new(
                            linker.exception(Builtin::IllegalArgumentException),
                        ));
                        code.push(W::End);
                    }
                    _ => {}
                }
                code.extend(layout.units(0));
                if operation == mutation::RENAME {
                    code.extend(layout.units(1));
                } else {
                    code.push(W::RefNull(HeapType::Concrete(chars)));
                }
                code.extend([
                    if operation == mutation::LAST_MODIFIED {
                        W::LocalGet(1)
                    } else {
                        W::I64Const(0)
                    },
                    W::I32Const(operation),
                    W::I32Const(release),
                    W::Call(linker.import(Import::FileMutation)),
                ]);
                if operation == mutation::CREATE {
                    code.extend([
                        W::LocalTee(1),
                        W::I32Const(0),
                        W::I32LtS,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::IOException),
                    ));
                    code.extend([W::End, W::LocalGet(1)]);
                    locals.push(ValType::I32);
                }
            }
            Self::Equals => {
                code.push(W::LocalGet(1));
                linker.type_test(class, &mut code);
                code.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                compare_virtual(&mut code, linker)?;
                code.push(W::I32Eqz);
            }
            Self::Compare => {
                nonnull(1, linker, &mut code);
                code.extend(layout.units(0));
                code.extend(layout.units(1));
                code.push(W::Call(linker.import(Import::CompareFilePaths)));
            }
            Self::CompareBridge => {
                code.push(W::LocalGet(1));
                linker.checked_cast(class, 2, &mut code);
                code.push(W::LocalSet(1));
                compare_virtual(&mut code, linker)?;
                locals.push(PAYLOAD);
            }
            Self::Hash => {
                let call = MethodRef {
                    class: "java/lang/String".into(),
                    name: "hashCode".into(),
                    descriptor: "()I".into(),
                };
                code.extend(layout.path(0));
                code.extend([
                    W::Call(linker.virtual_call(class, &call, false)?.0),
                    W::I32Const(1_234_321),
                    W::I32Xor,
                ]);
            }
            Self::List { files, filter } => {
                let names = linker.classes.load("[Ljava/lang/String;")?;
                code.extend(layout.units(0));
                code.extend([
                    W::I32Const(release),
                    W::ArrayNewFixed {
                        array_type_index: names,
                        array_size: 0,
                    },
                    W::StructNewDefault(string),
                    W::Call(linker.import(Import::FileList)),
                ]);
                if files || filter.is_some() {
                    locals = layout.list_entries(names, files, filter, linker, &mut code)?;
                } else {
                    code.push(W::RefCastNullable(HeapType::Concrete(names)));
                }
            }
            Self::Roots => {
                let array = linker.classes.load("[Ljava/io/File;")?;
                code.extend([
                    W::Call(super::concat::word(ROOT, linker)),
                    W::RefNull(NULL_REF),
                    W::StructNew(class),
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 1,
                    },
                ]);
            }
            Self::ToPath => {
                let paths = path::Layout::new(linker)?;
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::StructGet {
                        struct_type_index: class,
                        field_index: PATH + 1,
                    },
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                ]);
                code.extend(layout.path(0));
                code.push(W::RefNull(NULL_REF));
                paths.new_path(2, 3, linker, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: PATH + 1,
                    },
                    W::End,
                    W::LocalGet(1),
                ]);
                locals.extend([PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD]);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

struct Layout {
    class: u32,
    string: u32,
    chars: u32,
}

impl Layout {
    fn path(&self, file: u32) -> [W<'static>; 3] {
        [
            W::LocalGet(file),
            cast(self.class),
            W::StructGet {
                struct_type_index: self.class,
                field_index: PATH,
            },
        ]
    }

    fn units(&self, file: u32) -> impl Iterator<Item = W<'static>> {
        self.path(file)
            .into_iter()
            .chain(standard::backing(self.string, self.chars))
    }

    fn optional_parent(&self, file: bool, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::Ref(
                wasm_encoder::RefType::ARRAYREF,
            ))),
            W::RefNull(HeapType::Concrete(self.chars)),
            W::Else,
        ]);
        if file {
            code.extend(self.units(1));
        } else {
            code.extend(standard::text(1, self.string, self.chars));
        }
        code.push(W::End);
    }

    // FileList returns a snapshot. Call guest filters only after enumeration,
    // preserving directory order and the identity of every accepted File.
    fn list_entries<R: Read + Seek>(
        &self,
        names: u32,
        files: bool,
        filter: Option<sam::Sam>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let source = 1 + u32::from(filter.is_some());
        let (result, entry, index, count) = (source + 1, source + 2, source + 3, source + 4);
        let array = if files {
            linker.classes.load("[Ljava/io/File;")?
        } else {
            names
        };
        code.extend([
            W::LocalTee(source),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(source),
            cast(names),
        ]);
        // A name-only filter can compact the private snapshot in place.
        if files {
            code.extend([W::ArrayLen, W::ArrayNewDefault(array)]);
        }
        code.extend([
            W::LocalSet(result),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(index),
            W::LocalGet(source),
            cast(names),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(source),
            cast(names),
            W::LocalGet(index),
            W::ArrayGet(names),
            W::LocalSet(entry),
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(index),
        ]);
        if filter == Some(sam::FILENAME_FILTER) {
            accept(sam::FILENAME_FILTER, entry, linker, code)?;
        }
        if files {
            // Since Java 25, the empty path denotes the working directory.
            // Its children are relative names, unlike new File("", name).
            let empty_parent = linker.classes.target_release() >= 25;
            if empty_parent {
                code.extend(self.units(0));
                code.extend([
                    W::ArrayLen,
                    W::I32Eqz,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(entry),
                    W::Else,
                ]);
            }
            code.push(W::LocalGet(entry));
            code.extend(standard::backing(self.string, self.chars));
            code.extend(self.units(0));
            code.extend([
                W::I32Const(text::RESOLVE_CHILD),
                W::Call(linker.import(Import::FilePathText)),
                W::StructNew(self.string),
            ]);
            if empty_parent {
                code.push(W::End);
            }
            code.extend([
                W::RefNull(NULL_REF),
                W::StructNew(self.class),
                W::LocalSet(entry),
            ]);
        }
        if filter == Some(sam::FILE_FILTER) {
            accept(sam::FILE_FILTER, entry, linker, code)?;
        }
        code.extend([
            W::LocalGet(result),
            cast(array),
            W::LocalGet(count),
            W::LocalGet(entry),
            W::ArraySet(array),
            W::LocalGet(count),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(count),
            W::Br(0),
            W::End,
            W::End,
        ]);
        if filter.is_some() {
            code.extend([
                W::LocalGet(count),
                W::LocalGet(result),
                cast(array),
                W::ArrayLen,
                W::I32Ne,
                W::If(BlockType::Empty),
                W::LocalGet(count),
                W::ArrayNewDefault(array),
                W::LocalTee(source),
                cast(array),
                W::I32Const(0),
                W::LocalGet(result),
                cast(array),
                W::I32Const(0),
                W::LocalGet(count),
                W::ArrayCopy {
                    array_type_index_dst: array,
                    array_type_index_src: array,
                },
                W::LocalGet(source),
                W::Return,
                W::End,
            ]);
        }
        code.push(W::LocalGet(result));
        Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
    }
}

fn accept<R: Read + Seek>(
    filter: sam::Sam,
    entry: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let call = virtual_call(
        Builtin::Sam(filter),
        filter.method,
        filter.descriptor,
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
    ]);
    if filter == sam::FILENAME_FILTER {
        code.push(W::LocalGet(0));
    }
    code.extend([
        W::LocalGet(entry),
        W::Call(call),
        W::I32Eqz,
        W::BrIf(1),
        W::End,
    ]);
    Ok(())
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn compare_virtual<R: Read + Seek>(
    code: &mut Vec<W<'static>>,
    linker: &mut Linker<R>,
) -> Result<()> {
    let method = MethodRef {
        class: "java/io/File".into(),
        name: "compareTo".into(),
        descriptor: COMPARE.into(),
    };
    let owner = linker.classes.load_builtin(Builtin::File);
    let (call, _) = linker.virtual_call(owner, &method, false)?;
    code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(call)]);
    Ok(())
}
