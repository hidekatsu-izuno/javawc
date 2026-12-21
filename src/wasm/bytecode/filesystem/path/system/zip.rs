//! A jar: mount owns a ZipFile. URI mounts live in the provider's map, while
//! Path mounts have independent lifetimes even for the same backing file.
use super::super::channel::Kind;
use super::*;
use crate::wasm::archive_runtime::zip_file as abi;
use crate::wasm::bytecode::{
    documents::{field, throw},
    exceptions::io,
    http, zip_reader,
};
mod attributes;
mod channel;
mod directory;
mod edit;
mod jrt;
mod mount;
mod named;
mod output;
mod path;
mod posix;
mod release;
mod store;

const ZIP: Builtin = Builtin::ZipReader(zip_reader::Class::File);
const ENTRY: Builtin = Builtin::ZipReader(zip_reader::Class::Entry);
const URI: Builtin = Builtin::Http(http::Class::Uri);
const PATH: Builtin = Builtin::NioPath(Path);
const FILE: Builtin = Builtin::NioPath(ZipSystem);
const PROVIDER_CLASS: Builtin = Builtin::NioPath(ZipProvider);
const MEMBER: Builtin = Builtin::NioPath(ZipPath);
const CHANNEL: Builtin = Builtin::NioPath(ZipChannel);
const MAP: Builtin = Builtin::Collections(collections::Class::HashMap);
const OPEN: &str = "(Ljava/nio/file/Path;Ljava/util/Set;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/channels/SeekableByteChannel;";
const SEEK: &str = "(J)Ljava/nio/channels/SeekableByteChannel;";
const BUFFER: &str = "(Ljava/nio/ByteBuffer;)I";
const TO_PATH: &str = "()Ljava/nio/file/Path;";
const GET_STREAM: &str = "(Ljava/util/zip/ZipEntry;)Ljava/io/InputStream;";

// File system fields. A null archive marks a closed mount.
const OWNER: u32 = 0;
const ARCHIVE: u32 = 1;
const KEY: u32 = 2;
const SOURCE: u32 = 3;
const ALIASES: u32 = 6;
const IMPLICIT: u32 = 7;
const READ_ONLY: u32 = 8;
const STORED: u32 = 9;
const PRINCIPALS: u32 = 10;
// ZipPath owns a lexical Path and a reference to the mount. Only SOURCE
// may be passed to host I/O. Entry names never become host paths.
const LEXICAL: u32 = 0;
const MOUNT: u32 = 1;
const DIRECTORY_SUFFIX: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Mount(bool),
    Lookup(bool),
    Provider,
    IsOpen,
    Close,
    Roots,
    Views(bool),
    Jrt(jrt::Operation),
    MakePath,
    Name,
    System,
    Lexical(Class, &'static str, &'static str),
    Uri,
    Input,
    ReadOnly,
    ReadOnlyFlag(Class),
    Change(i32),
    Transfer(bool),
    Same,
    Channel(Class, &'static str),
    Attribute(attributes::Operation),
    Directory(directory::Operation),
    Store(store::Operation),
}

impl Op {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| jrt::Operation::operation(class, name, descriptor).map(Self::Jrt))
            .or_else(|| {
                attributes::Operation::operation(class, name, descriptor).map(Self::Attribute)
            })
            .or_else(|| {
                directory::Operation::operation(class, name, descriptor).map(Self::Directory)
            })
            .or_else(|| store::Operation::operation(class, name, descriptor).map(Self::Store))
    }
    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(jrt::Operation::operation_signatures(class))
            .chain(attributes::Operation::operation_signatures(class))
            .chain(directory::Operation::operation_signatures(class))
            .chain(store::Operation::operation_signatures(class))
    }
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (ZipProvider,"newFileSystem",URI_NEW_FS|PATH_ENV)=>Self::Mount(descriptor==URI_NEW_FS),
        (ZipProvider,"getFileSystem",URI_FS)=>Self::Lookup(false),
        (ZipProvider,"getPath",URI_PATH)=>Self::Lookup(true),
        (ZipProvider,"newByteChannel",OPEN)=>Self::Input,
        (ZipProvider,"isSameFile","(Ljava/nio/file/Path;Ljava/nio/file/Path;)Z")=>Self::Same,
        (ZipProvider,"copy"|"move","(Ljava/nio/file/Path;Ljava/nio/file/Path;[Ljava/nio/file/CopyOption;)V")=>Self::Transfer(name=="move"),
        (JrtProvider,"copy"|"move","(Ljava/nio/file/Path;Ljava/nio/file/Path;[Ljava/nio/file/CopyOption;)V")=>Self::ReadOnly,
        (ZipSystem|ZipStore,"isReadOnly",BOOL)=>Self::ReadOnlyFlag(class),
        (ZipProvider,"createDirectory"|"javawcCreateDirectories","(Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute;)V")=>Self::Change(if name == "createDirectory" { abi::FS_MKDIR } else { abi::FS_MKDIRS }),
        (ZipProvider,"delete","(Ljava/nio/file/Path;)V")=>Self::Change(abi::FS_DELETE),
        (JrtProvider,"createDirectory","(Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute;)V")=>Self::ReadOnly,
        (JrtProvider,"delete","(Ljava/nio/file/Path;)V")=>Self::ReadOnly,
        (ZipSystem,"provider",PROVIDER)=>Self::Provider,
        (ZipSystem,"isOpen",BOOL)=>Self::IsOpen,
        (ZipSystem,"close","()V")=>Self::Close,
        (ZipSystem|JrtSystem,"getRootDirectories",ITERABLE)=>Self::Roots,
        (ZipSystem|JrtSystem,"supportedFileAttributeViews",SET)=>Self::Views(class==JrtSystem),
        (ZipSystem,"getPath",PATH_FACTORY)=>Self::MakePath,
        (ZipSystem,"toString",STRING)=>Self::Name,
        (ZipPath,"getFileSystem",FS)=>Self::System,
        (ZipPath,"toUri","()Ljava/net/URI;")=>Self::Uri,
        (ZipChannel|ZipWriteChannel|JrtChannel,"isOpen",BOOL)=>Self::Channel(class,"isOpen"),
        (ZipChannel|ZipWriteChannel|JrtChannel,"close","()V")=>Self::Channel(class,"close"),
        (ZipChannel|ZipWriteChannel|JrtChannel,"read"|"write",BUFFER)=>Self::Channel(class,if name=="read" {"read"} else {"write"}),
        (ZipChannel|ZipWriteChannel|JrtChannel,"position"|"size","()J")=>Self::Channel(class,if name=="size" {"size"} else {"position"}),
        (ZipChannel|ZipWriteChannel|JrtChannel,"position"|"truncate",SEEK)=>Self::Channel(class,if name=="position" {"seek"} else {"truncate"}),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Mount(uri) => return mount::access(uri, true, false, l, c),
            Self::Lookup(path) => return mount::access(true, false, path, l, c),
            Self::Close => return mount::close(l, c),
            Self::Provider => field(l.builtin_instance(FILE), OWNER, 0, c),
            Self::Name => {
                field(l.builtin_instance(FILE), SOURCE, 0, c);
                c.push(W::Call(virtual_call(PATH, "toString", STRING, l)?));
            }
            Self::IsOpen => {
                field(l.builtin_instance(FILE), ARCHIVE, 0, c);
                c.extend([W::RefIsNull, W::I32Eqz]);
            }
            Self::Roots => {
                let root = concat::word("/", l);
                let empty = l.classes.load("[Ljava/lang/String;")?;
                let get = virtual_call(Builtin::NioPath(FileSystem), "getPath", PATH_FACTORY, l)?;
                collections::singleton_list(l, c, |c| {
                    c.extend([
                        W::LocalGet(0),
                        W::Call(root),
                        W::I32Const(0),
                        W::ArrayNewDefault(empty),
                        W::Call(get),
                    ])
                })?;
            }
            Self::Jrt(op) => return op.emit(l, c),
            Self::Views(jrt) => {
                let set = Builtin::Collections(collections::Class::HashSet);
                let (ty, new) = constructor(set, "()V", l)?;
                c.extend([W::StructNewDefault(ty), W::LocalTee(1), W::Call(new)]);
                for &view in if jrt {
                    &["basic", "jrt"][..]
                } else {
                    &["basic", "zip", "posix"][..]
                } {
                    if view == "posix" {
                        field(l.builtin_instance(FILE), posix::DEFAULTS, 0, c);
                        c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    }
                    c.extend([
                        W::LocalGet(1),
                        W::Call(concat::word(view, l)),
                        W::Call(virtual_call(set, "add", "(Ljava/lang/Object;)Z", l)?),
                        W::Drop,
                    ]);
                    if view == "posix" {
                        c.push(W::End);
                    }
                }
                c.extend([
                    W::LocalGet(1),
                    W::Call(static_call(
                        Builtin::Collections(collections::Class::Collections),
                        "unmodifiableSet",
                        "(Ljava/util/Set;)Ljava/util/Set;",
                        l,
                    )?),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::MakePath => return path::make(MEMBER, l, c),
            Self::System => field(l.builtin_instance(MEMBER), MOUNT, 0, c),
            Self::Lexical(k, n, d) => return path::lexical(Builtin::NioPath(k), n, d, l, c),
            Self::Uri => return path::uri(l, c),
            Self::Transfer(moving) => return edit::transfer(moving, l, c),
            Self::Change(op) => return edit::change(op, l, c),
            Self::ReadOnlyFlag(class) => field(
                l.builtin_instance(Builtin::NioPath(class)),
                if class == ZipSystem { READ_ONLY } else { 2 },
                0,
                c,
            ),
            Self::ReadOnly => throw(Builtin::ReadOnlyFileSystemException, l, c),
            Self::Same => return path::same(MEMBER, l, c),
            Self::Input => return channel::open(l, c),
            Self::Store(op) => return op.emit(l, c),
            Self::Directory(op) => return op.emit(l, c),
            Self::Attribute(op) => return op.emit(l, c),
            Self::Channel(k, op) => return channel::emit(k, op, l, c),
        }
        Ok(vec![])
    }
}

fn check<R: Read + Seek>(owner: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    field(l.builtin_instance(FILE), ARCHIVE, owner, c);
    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::NioPath(ClosedFileSystem), l, c);
    c.push(W::End);
}
