use wasm_encoder::HeapType;

use super::{
    super::{
        documents::{self, Class as Document, nonnull, virtual_call},
        http, nio, writers,
    },
    *,
};

pub(super) const KINDS: &[&str] = &["SOURCE", "CLASS", "HTML", "OTHER"];
pub(super) const FILE_KIND: &str = "Ljavax/tools/JavaFileObject$Kind;";
pub(super) const JAVA_FILE_URI: u32 = 0;
pub(super) const JAVA_FILE_KIND: u32 = 1;
pub(super) const JAVA_FILE_EXTENSION: u32 = 2;
const FILE_CONTENT: u32 = 2;
const FILE: Builtin = Builtin::Compiler(SimpleJavaFileObject);
const URI: Builtin = Builtin::Http(http::Class::Uri);
const INIT: &str = "(Ljava/net/URI;Ljavax/tools/JavaFileObject$Kind;)V";
const GET_CONTENT: &str = "(Z)Ljava/lang/CharSequence;";
const TO_URI: &str = "()Ljava/net/URI;";
const GET_KIND: &str = "()Ljavax/tools/JavaFileObject$Kind;";
const OUTPUT: &str = "()Ljava/io/OutputStream;";

pub(in crate::wasm::bytecode) fn file_extension(ordinal: usize) -> &'static str {
    [".java", ".class", ".html", ""][ordinal]
}

pub(super) fn modifiers(release: u16) -> &'static [&'static str] {
    if release >= 17 {
        &[
            "PUBLIC",
            "PROTECTED",
            "PRIVATE",
            "ABSTRACT",
            "DEFAULT",
            "STATIC",
            "SEALED",
            "NON_SEALED",
            "FINAL",
            "TRANSIENT",
            "VOLATILE",
            "SYNCHRONIZED",
            "NATIVE",
            "STRICTFP",
        ]
    } else {
        &[
            "PUBLIC",
            "PROTECTED",
            "PRIVATE",
            "ABSTRACT",
            "DEFAULT",
            "STATIC",
            "FINAL",
            "TRANSIENT",
            "VOLATILE",
            "SYNCHRONIZED",
            "NATIVE",
            "STRICTFP",
        ]
    }
}

pub(super) fn modifier_text<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    ordinal(0, linker, code);
    code.push(W::LocalSet(1));
    for (ordinal, name) in modifiers(linker.classes.target_release())
        .iter()
        .enumerate()
    {
        let text = name.to_ascii_lowercase().replace('_', "-");
        code.extend([
            W::LocalGet(1),
            W::I32Const(ordinal as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(concat::word(&text, linker)),
            W::Return,
            W::End,
        ]);
    }
    code.push(W::Unreachable);
    vec![ValType::I32]
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Uri,
    Name,
    Unsupported,
    Reader,
    Writer,
    LastModified,
    Delete,
    Kind,
    Compatible,
    PathCompatible,
    Unknown,
    Text,
    ForSource,
    Content,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let class = linker.builtin_instance(Builtin::Compiler(class));
        match self {
            Self::Init => {
                nonnull(1, linker, code);
                nonnull(2, linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(URI, "getPath", STR, linker)?),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Call(concat::word("URI must have a path: ", linker)),
                    W::LocalGet(1),
                    W::Call(virtual_call(URI, "toString", STR, linker)?),
                    W::Call(linker.concatenate_strings(2)),
                    W::LocalSet(3),
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    W::LocalGet(3),
                    code,
                );
                code.push(W::End);
                set(class, JAVA_FILE_URI, 0, 1, code);
                set(class, JAVA_FILE_KIND, 0, 2, code);
                return Ok(vec![PAYLOAD]);
            }
            Self::Uri => field(class, JAVA_FILE_URI, 0, code),
            Self::Name => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(FILE, "toUri", TO_URI, linker)?),
                    W::Call(virtual_call(URI, "getPath", STR, linker)?),
                ]);
            }
            Self::Unsupported => {
                documents::throw(Builtin::UnsupportedOperationException, linker, code)
            }
            Self::Reader => return reader(linker, code),
            Self::Writer => {
                let writer = Builtin::Writer(writers::Class::OutputStreamWriter);
                let writer_class = linker.builtin_instance(writer);
                code.extend([
                    W::StructNewDefault(writer_class),
                    W::LocalTee(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(FILE, "openOutputStream", OUTPUT, linker)?),
                    W::Call(constructor(
                        writer,
                        "(Ljava/io/OutputStream;)V",
                        OBJECT,
                        linker,
                    )?),
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::LastModified => code.push(W::I64Const(0)),
            Self::Delete => code.push(W::I32Const(0)),
            Self::Kind => field(class, JAVA_FILE_KIND, 0, code),
            Self::PathCompatible => {
                // Managed paths compare a single filename, not a URI path suffix.
                nonnull(1, linker, code);
                nonnull(2, linker, code);
                field(class, JAVA_FILE_KIND, 0, code);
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
                let kind = linker.classes.load_builtin(Builtin::Compiler(JavaFileKind));
                field(kind, JAVA_FILE_EXTENSION, 2, code);
                code.push(W::Call(linker.concatenate_strings(2)));
                manager::path_basename(linker, code)?;
                code.push(W::Call(linker.string_equals()));
            }
            Self::Compatible => return compatible(linker, code),
            Self::Unknown => code.push(W::RefNull(NULL_REF)),
            Self::Text => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::Object,
                        "getClass",
                        "()Ljava/lang/Class;",
                        linker,
                    )?),
                    W::Call(virtual_call(Builtin::Class, "getName", STR, linker)?),
                    W::Call(concat::word("[", linker)),
                    W::LocalGet(0),
                    W::Call(virtual_call(FILE, "toUri", TO_URI, linker)?),
                    W::LocalSet(1),
                ]);
                concat::object_string(1, linker, code)?;
                code.extend([
                    W::Call(concat::word("]", linker)),
                    W::Call(linker.concatenate_strings(4)),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::ForSource => {
                let source = linker.builtin_instance(Builtin::Compiler(SourceFileObject));
                let kind = Builtin::Compiler(JavaFileKind);
                let kind_class = linker.classes.load_builtin(kind);
                code.extend([
                    W::StructNewDefault(source),
                    W::LocalTee(2),
                    W::LocalGet(0),
                    W::Call(linker.initialize(kind_class)),
                    W::GlobalGet(linker.object_constant(kind, "SOURCE").index),
                    W::Call(constructor(FILE, INIT, class, linker)?),
                ]);
                set(source, FILE_CONTENT, 2, 1, code);
                code.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD]);
            }
            Self::Content => field(class, FILE_CONTENT, 0, code),
        }
        Ok(vec![])
    }
}

fn set(class: u32, index: u32, target: u32, value: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(target),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::LocalGet(value),
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

pub(super) fn constructor<R: Read + Seek>(
    builtin: Builtin,
    descriptor: &str,
    caller: u32,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let owner = linker.classes.load_builtin(builtin);
    let method = MethodRef {
        class: builtin.name().into(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    };
    Ok(linker
        .construct(caller, &method, owner, owner)?
        .expect("non-Object constructor"))
}

fn compatible<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let kind = linker.builtin_instance(Builtin::Compiler(JavaFileKind));
    let uri = virtual_call(FILE, "toUri", TO_URI, linker)?;
    let path = virtual_call(URI, "getPath", STR, linker)?;
    let suffix = virtual_call(Builtin::String, "endsWith", "(Ljava/lang/String;)Z", linker)?;
    nonnull(2, linker, code);
    concat::object_string(1, linker, code)?;
    field(kind, JAVA_FILE_EXTENSION, 2, code);
    code.extend([
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(3),
        W::LocalGet(2),
        W::LocalGet(0),
        W::Call(virtual_call(FILE, "getKind", GET_KIND, linker)?),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(0),
        W::Call(uri),
        W::Call(path),
        W::Call(linker.string_equals()),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(uri),
        W::Call(path),
        W::Call(concat::word("/", linker)),
        W::LocalGet(3),
        W::Call(linker.concatenate_strings(2)),
        W::Call(suffix),
        W::Return,
        W::End,
        W::I32Const(0),
    ]);
    Ok(vec![PAYLOAD])
}

fn reader<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CONTENT: u32 = 2;
    const READER: u32 = 3;
    let buffer = Builtin::Nio(nio::Class::CharBuffer);
    let buffer_class = linker.builtin_instance(buffer);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(FILE, "getCharContent", GET_CONTENT, linker)?),
        W::LocalTee(CONTENT),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    documents::throw(Builtin::UnsupportedOperationException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(CONTENT),
        W::RefTestNonNull(HeapType::Concrete(buffer_class)),
        W::If(BlockType::Empty),
        W::LocalGet(CONTENT),
        W::Call(virtual_call(buffer, "hasArray", "()Z", linker)?),
        W::If(BlockType::Empty),
    ]);
    let array = Builtin::Document(Document::CharArrayReader);
    let array_class = linker.builtin_instance(array);
    code.extend([
        W::StructNewDefault(array_class),
        W::LocalTee(READER),
        W::LocalGet(CONTENT),
        W::Call(virtual_call(buffer, "array", "()[C", linker)?),
        W::Call(constructor(array, "([C)V", OBJECT, linker)?),
        W::LocalGet(READER),
        W::Return,
        W::End,
        W::End,
    ]);
    let string = Builtin::Document(Document::StringReader);
    let string_class = linker.builtin_instance(string);
    code.extend([
        W::StructNewDefault(string_class),
        W::LocalTee(READER),
        W::LocalGet(CONTENT),
        W::Call(linker.object_to_string()?),
        W::Call(constructor(
            string,
            "(Ljava/lang/String;)V",
            OBJECT,
            linker,
        )?),
        W::LocalGet(READER),
    ]);
    Ok(vec![PAYLOAD; 2])
}
