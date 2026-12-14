//! ImageIO stream adapters over WasmGC BufferedImage and the preopened filesystem.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        documents::{cast, read_stream, throw},
        filesystem::path,
        link::NULL_REF,
        standard,
    },
};
use wasm_encoder::RefType;

const FILES: Builtin = Builtin::NioPath(path::Class::Files);
const IMAGE: Builtin = Builtin::Desktop(BufferedImage);
const IO_ERROR: Builtin = Builtin::Desktop(ImageIoException);
const READ_FILE: &str = "(Ljava/io/File;)Ljava/awt/image/BufferedImage;";
const WRITE_FILE: &str = "(Ljava/awt/image/RenderedImage;Ljava/lang/String;Ljava/io/File;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Names(&'static [&'static str], bool),
    Scan,
    CreateStream(bool),
    UseCache(bool),
    CacheDirectory(bool),
    Read(bool),
    ReadImageStream,
    WriteImageStream,
    Url,
    Write(bool),
    Error(bool),
}

// List only installed codecs. Aliases match the JDK's registered spellings.
// A fresh array is returned even if the caller modified the previous one.
const NAMES: &[&str] = &[
    "BMP", "bmp", "jpeg", "JPEG", "jpg", "JPG", "png", "PNG", "WBMP", "wbmp", "GIF", "gif",
];
const SUFFIXES: &[&str] = &["bmp", "jpeg", "jpg", "png", "wbmp", "gif"];
const MIME: &[&str] = &[
    "image/bmp",
    "image/jpeg",
    "image/png",
    "image/x-png",
    "image/vnd.wap.wbmp",
    "image/gif",
];

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ImageIo, "getReaderFormatNames" | "getWriterFormatNames", "()[Ljava/lang/String;") => Self::Names(NAMES,name.starts_with("getReader")),
        (ImageIo, "getReaderMIMETypes" | "getWriterMIMETypes", "()[Ljava/lang/String;") => Self::Names(MIME,name.starts_with("getReader")),
        (ImageIo, "getReaderFileSuffixes" | "getWriterFileSuffixes", "()[Ljava/lang/String;") => Self::Names(SUFFIXES,name.starts_with("getReader")),
        (ImageIo, "scanForPlugins", "()V") => Self::Scan,
        (ImageIo, "createImageInputStream", "(Ljava/lang/Object;)Ljavax/imageio/stream/ImageInputStream;") => Self::CreateStream(true),
        (ImageIo, "createImageOutputStream", "(Ljava/lang/Object;)Ljavax/imageio/stream/ImageOutputStream;") => Self::CreateStream(false),
        (ImageIo, "getUseCache", "()Z") => Self::UseCache(false),
        (ImageIo, "setUseCache", "(Z)V") => Self::UseCache(true),
        (ImageIo, "getCacheDirectory", "()Ljava/io/File;") => Self::CacheDirectory(false),
        (ImageIo, "setCacheDirectory", "(Ljava/io/File;)V") => Self::CacheDirectory(true),
        (ImageIo, "read", "(Ljavax/imageio/stream/ImageInputStream;)Ljava/awt/image/BufferedImage;") => Self::ReadImageStream,
        (ImageIo, "write", "(Ljava/awt/image/RenderedImage;Ljava/lang/String;Ljavax/imageio/stream/ImageOutputStream;)Z") => Self::WriteImageStream,
        (ImageIo, "read", READ_FILE | "(Ljava/io/InputStream;)Ljava/awt/image/BufferedImage;") => Self::Read(descriptor == READ_FILE),
        (ImageIo, "read", "(Ljava/net/URL;)Ljava/awt/image/BufferedImage;") => Self::Url,
        (ImageIo, "write", WRITE_FILE | "(Ljava/awt/image/RenderedImage;Ljava/lang/String;Ljava/io/OutputStream;)Z") => Self::Write(descriptor == WRITE_FILE),
        (ImageIoException, "<init>", "(Ljava/lang/String;)V" | "(Ljava/lang/String;Ljava/lang/Throwable;)V") => Self::Error(descriptor.contains("Throwable")),
    }
    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Error(_)) {
            PUBLIC
        } else {
            PUBLIC | STATIC
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Scan => super::super::imagespi::scan(class, linker, code),
            Self::Names(names, reader) => {
                let tiff: &[&str] = if linker.classes.target_release() < 9 {
                    &[]
                } else if names == NAMES {
                    &["TIFF", "TIF", "tiff", "tif"]
                } else if names == MIME {
                    &["image/tiff"]
                } else {
                    &["tif", "tiff"]
                };
                for name in names.iter().chain(tiff) {
                    code.push(literal(name, linker));
                }
                code.push(W::ArrayNewFixed {
                    array_type_index: linker.classes.load("[Ljava/lang/String;")?,
                    array_size: (names.len() + tiff.len()) as u32,
                });
                let getter = if names == NAMES {
                    "getFormatNames"
                } else if names == MIME {
                    "getMIMETypes"
                } else {
                    "getFileSuffixes"
                };
                super::super::imagespi::names(class, reader, getter, linker, code)
            }
            Self::CreateStream(input) => {
                super::super::imagespi::create_stream(class, input, linker, code)
            }
            Self::UseCache(set) => {
                let (disabled, _) = linker.image_io_cache();
                if set {
                    code.extend([W::LocalGet(0), W::I32Eqz, W::GlobalSet(disabled)]);
                } else {
                    code.extend([W::GlobalGet(disabled), W::I32Eqz]);
                }
                Ok(vec![])
            }
            Self::CacheDirectory(set) => {
                let (_, directory) = linker.image_io_cache();
                if set {
                    code.extend([
                        W::LocalGet(0),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                    ]);
                    require_directory(linker, code)?;
                    code.push(W::End);
                    linker.publish_shared_object(0, code);
                    code.extend([
                        W::LocalGet(0),
                        W::RefCastNullable(HeapType::Concrete(
                            linker.classes.load_builtin(Builtin::File),
                        )),
                        W::GlobalSet(directory),
                    ]);
                } else {
                    code.push(W::GlobalGet(directory));
                }
                Ok(vec![])
            }
            Self::Read(file) => read(class, file, false, linker, code),
            Self::ReadImageStream => read(class, false, true, linker, code),
            Self::WriteImageStream => write(class, false, true, linker, code),
            Self::Url => read_url(class, linker, code),
            Self::Write(file) => write(class, file, false, linker, code),
            Self::Error(cause) => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: DETAIL_FIELD,
                    },
                ]);
                if cause {
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(2),
                        exceptions::set_cause(class),
                    ]);
                }
                Ok(vec![])
            }
        }
    }
}

fn require<R: Read + Seek>(
    slot: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(slot), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        literal(message, linker),
        code,
    );
    code.push(W::End);
}

fn to_path<R: Read + Seek>(
    file: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(file),
        W::Call(virtual_call(
            Builtin::File,
            "toPath",
            "()Ljava/nio/file/Path;",
            linker,
        )?),
    ]);
    Ok(())
}

fn require_directory<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::Call(virtual_call(Builtin::File, "isDirectory", "()Z", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        literal("Not a directory!", linker),
        code,
    );
    code.push(W::End);
    Ok(())
}

// Codec buffers stay in memory when the application has no explicit cache
// directory. Temporary files must live under a guest filesystem preopen.
fn begin_cache<R: Read + Seek>(
    class: u32,
    file: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (disabled, directory) = linker.image_io_cache();
    code.extend([
        W::GlobalGet(disabled),
        W::GlobalGet(directory),
        W::RefIsNull,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::GlobalGet(directory),
    ]);
    require_directory(linker, code)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        literal("imageio", linker),
        literal(".tmp", linker),
        W::GlobalGet(directory),
        W::Call(static_call(
            class,
            Builtin::File,
            "createTempFile",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/io/File;)Ljava/io/File;",
            linker,
        )?),
        W::LocalSet(file),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(file),
        W::RefTestNonNull(HeapType::Concrete(
            linker.classes.load_builtin(Builtin::IOException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(file),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(IO_ERROR),
        W::LocalGet(file),
        literal("Can't create cache file!", linker),
        true,
    ));
    code.extend([
        W::Throw(exceptions::TAG),
        W::End,
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    Ok(())
}

fn end_cache<R: Read + Seek>(
    file: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let delete = virtual_call(Builtin::File, "delete", "()Z", linker)?;
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([
        W::LocalGet(file),
        W::Call(delete),
        W::Drop,
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(file),
        W::Call(delete),
        W::Drop,
        W::Else,
    ]);
    Ok(())
}

// Spool the stream into the already-created temporary file. Do not unlink
// and reopen it via Files.copy(REPLACE_EXISTING).
fn spool<R: Read + Seek>(
    class: u32,
    file: u32,
    output: u32,
    bytes: u32,
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    to_path(file, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load("[Ljava/nio/file/OpenOption;")?),
        W::Call(static_call(
            class,
            FILES,
            "newOutputStream",
            "(Ljava/nio/file/Path;[Ljava/nio/file/OpenOption;)Ljava/io/OutputStream;",
            linker,
        )?),
        W::LocalSet(output),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    let close = virtual_call(Builtin::OutputStream, "close", "()V", linker)?;
    const SIZE: i32 = 16 * 1024;
    code.extend([
        W::I32Const(SIZE),
        W::ArrayNewDefault(linker.classes.load("[B")?),
        W::LocalSet(bytes),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(bytes),
        W::I32Const(0),
        W::I32Const(SIZE),
        W::Call(virtual_call(
            Builtin::InputStream,
            "read",
            "([BII)I",
            linker,
        )?),
        W::LocalTee(count),
        W::I32Const(0),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(output),
        W::LocalGet(bytes),
        W::I32Const(0),
        W::LocalGet(count),
        W::Call(virtual_call(
            Builtin::OutputStream,
            "write",
            "([BII)V",
            linker,
        )?),
        W::Br(0),
        W::End,
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalGet(output),
        W::Call(close),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(output),
        W::Call(close),
    ]);
    Ok(())
}

fn read<R: Read + Seek>(
    class: u32,
    file: bool,
    stream: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const DATA: u32 = 1;
    const BUFFER: u32 = 2;
    const WIDTH: u32 = 3;
    const HEIGHT: u32 = 4;
    const KIND: u32 = 5;
    const CACHE: u32 = 6;
    const SINK: u32 = 7;
    require(0, "input == null!", linker, code);
    let input = Builtin::ImageStream(super::super::imagestream::Class::ImageInputStream);
    if stream {
        super::super::documents::read_stream_from(0, DATA, input, linker, code)?;
        code.push(W::Drop);
    } else {
        if file {
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(Builtin::File, "canRead", "()Z", linker)?),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                linker.exception(IO_ERROR),
                literal("Can't read input file!", linker),
                code,
            );
            code.push(W::End);
        } else {
            begin_cache(class, CACHE, linker, code)?;
            spool(class, CACHE, SINK, DATA, WIDTH, linker, code)?;
        }
        let bytes = linker.classes.load("[B")?;
        to_path(if file { 0 } else { CACHE }, linker, code)?;
        code.extend([
            W::Call(static_call(
                class,
                FILES,
                "readAllBytes",
                "(Ljava/nio/file/Path;)[B",
                linker,
            )?),
            W::LocalSet(DATA),
            W::I32Const(0),
            W::Call(linker.import(Import::DocumentBuffer)),
            W::LocalTee(BUFFER),
            W::RefAsNonNull,
            W::LocalGet(DATA),
            cast(bytes),
            W::LocalGet(DATA),
            cast(bytes),
            W::ArrayLen,
            W::Call(linker.import(Import::DocumentAppend)),
        ]);
        if !file {
            end_cache(CACHE, linker, code)?;
            read_stream(0, DATA, false, linker, code)?;
            code.extend([W::Drop, W::End]);
        }
    }
    code.extend([
        W::LocalGet(BUFFER),
        W::RefAsNonNull,
        W::I32Const(i32::from(linker.classes.target_release())),
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load("[I")?),
        W::Call(linker.import(Import::ImageDecode)),
        W::LocalSet(KIND),
        W::LocalSet(HEIGHT),
        W::LocalSet(WIDTH),
        W::LocalSet(DATA),
        W::LocalGet(KIND),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    throw(IO_ERROR, linker, code);
    code.extend([
        W::End,
        W::LocalGet(KIND),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    if stream {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(input, "close", "()V", linker)?),
        ]);
    }
    code.extend([
        W::LocalGet(WIDTH),
        W::LocalGet(HEIGHT),
        W::LocalGet(KIND),
        W::LocalGet(DATA),
        W::LocalGet(WIDTH),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(IMAGE)),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::Ref(RefType::EXTERNREF),
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn write<R: Read + Seek>(
    class: u32,
    file: bool,
    stream: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const WIDTH: u32 = 3;
    const HEIGHT: u32 = 4;
    const OUT: u32 = 5;
    const STATUS: u32 = 6;
    const CACHE: u32 = 7;
    require(2, "output == null!", linker, code);
    require(0, "image == null!", linker, code);
    require(1, "formatName == null!", linker, code);
    let image = linker.classes.load_builtin(IMAGE);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(image)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    for (slot, method) in [(WIDTH, "getWidth"), (HEIGHT, "getHeight")] {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(IMAGE, method, "()I", linker)?),
            W::LocalSet(slot),
        ]);
    }
    code.extend(standard::text(
        1,
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    // getRGB handles translated subimages, packed formats and premultiplication.
    code.extend([
        W::LocalGet(0),
        W::I32Const(0),
        W::I32Const(0),
        W::LocalGet(WIDTH),
        W::LocalGet(HEIGHT),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::LocalGet(WIDTH),
        W::Call(virtual_call(IMAGE, "getRGB", "(IIII[III)[I", linker)?),
        cast(linker.classes.load("[I")?),
        W::LocalGet(WIDTH),
        W::LocalGet(HEIGHT),
        W::LocalGet(0),
        W::Call(virtual_call(IMAGE, "getType", "()I", linker)?),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load("[B")?),
        W::Call(linker.import(Import::ImageEncode)),
        W::LocalSet(STATUS),
        W::LocalSet(OUT),
        W::LocalGet(STATUS),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    throw(IO_ERROR, linker, code);
    code.extend([
        W::End,
        W::LocalGet(STATUS),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    if stream {
        let output = Builtin::ImageStream(super::super::imagestream::Class::ImageOutputStream);
        code.extend([
            W::LocalGet(2),
            W::LocalGet(OUT),
            W::Call(virtual_call(output, "write", "([B)V", linker)?),
            W::LocalGet(2),
            W::Call(virtual_call(output, "flush", "()V", linker)?),
        ]);
    } else {
        if !file {
            begin_cache(class, CACHE, linker, code)?;
        }
        to_path(if file { 2 } else { CACHE }, linker, code)?;
        code.extend([
            W::LocalGet(OUT),
            W::I32Const(0),
            W::ArrayNewDefault(linker.classes.load("[Ljava/nio/file/OpenOption;")?),
            W::Call(static_call(
                class,
                FILES,
                "write",
                "(Ljava/nio/file/Path;[B[Ljava/nio/file/OpenOption;)Ljava/nio/file/Path;",
                linker,
            )?),
            W::Drop,
        ]);
        if !file {
            // The complete encoded image is still live. Keep the cache file
            // visible during the callback without reopening and reading it.
            code.extend([
                W::LocalGet(2),
                W::LocalGet(OUT),
                W::I32Const(0),
                W::LocalGet(OUT),
                cast(linker.classes.load("[B")?),
                W::ArrayLen,
                W::Call(virtual_call(
                    Builtin::OutputStream,
                    "write",
                    "([BII)V",
                    linker,
                )?),
            ]);
            end_cache(CACHE, linker, code)?;
            code.extend([
                W::LocalGet(2),
                W::LocalGet(OUT),
                W::Call(virtual_call(
                    Builtin::OutputStream,
                    "write",
                    "([B)V",
                    linker,
                )?),
                W::End,
                W::LocalGet(2),
                W::Call(virtual_call(Builtin::OutputStream, "flush", "()V", linker)?),
            ]);
        }
    }
    code.push(W::I32Const(1));
    Ok(vec![
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

// An input stream supplied by the caller remains open. A URL stream belongs
// to ImageIO and must also be closed when the decoder rejects the input.
fn read_url<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INPUT: u32 = 1;
    const TEMP: u32 = 2;
    require(0, "input == null!", linker, code);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Url,
            "openStream",
            "()Ljava/io/InputStream;",
            linker,
        )?),
        W::LocalSet(INPUT),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(TEMP),
        W::RefTestNonNull(HeapType::Concrete(
            linker.classes.load_builtin(Builtin::IOException),
        )),
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(IO_ERROR),
        W::LocalGet(TEMP),
        literal("Can't get input stream from URL!", linker),
        true,
    ));
    code.extend([
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(TEMP),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    let read = static_call(
        class,
        Builtin::Desktop(ImageIo),
        "read",
        "(Ljava/io/InputStream;)Ljava/awt/image/BufferedImage;",
        linker,
    )?;
    let close = virtual_call(Builtin::InputStream, "close", "()V", linker)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(INPUT),
        W::Call(read),
        W::LocalSet(TEMP),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalGet(INPUT),
        W::Call(close),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(INPUT),
        W::Call(close),
        W::LocalGet(TEMP),
    ]);
    Ok(vec![PAYLOAD; 2])
}
