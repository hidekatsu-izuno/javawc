//! Read-only JRT paths backed by the application's virtual platform resources.
//! Never resolve a JRT name against the host filesystem or an external JDK.
mod packages;
mod view;
use super::*;
use crate::wasm::bytecode::filesystem::path::{access, basic};
use access::CHECK;
use basic::{QUERY, TIME, VIEW};
use directory::OPEN_DIR;
use packages::QUERY_PACKAGES;
pub(super) use view::real_path;

const SYSTEM: Builtin = Builtin::NioPath(JrtSystem);
const PROVIDER_TYPE: Builtin = Builtin::NioPath(JrtProvider);
pub(super) const PATH_TYPE: Builtin = Builtin::NioPath(JrtPath);
const ATTR: Builtin = Builtin::NioPath(JrtAttributes);
const NIL: W<'static> = W::RefNull(NULL_REF);
const I: ValType = ValType::I32;
const STATE: u32 = 1;
const SHARED: i32 = 0;
const PRIVATE: i32 = 1;
const CLOSED: i32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Lookup(bool, bool),
    Provider,
    System,
    Close,
    IsOpen,
    Make,
    Uri,
    Check,
    Query,
    Channel,
    List,
    Size,
    Directory(i32),
    Link,
    Same,
    Packages,
    View,
    ViewRead,
    SetTimes,
    Named(bool),
    Stores,
    Store,
    Supports(bool),
    StoreView,
    Time,
    Key,
}
impl Operation {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (JrtSystem,"javawcJrtPackages",QUERY_PACKAGES)=>Self::Packages,
        (JrtProvider,"isSameFile","(Ljava/nio/file/Path;Ljava/nio/file/Path;)Z")=>Self::Same,
        (JrtProvider,"readSymbolicLink","(Ljava/nio/file/Path;)Ljava/nio/file/Path;")=>Self::Link,
        (JrtProvider,"getFileSystem",URI_FS)=>Self::Lookup(false,false),
        (JrtProvider,"getPath",URI_PATH)=>Self::Lookup(true,false),
        (JrtProvider,"newFileSystem",URI_NEW_FS)=>Self::Lookup(false,true),
        (JrtProvider,"newDirectoryStream",OPEN_DIR)=>Self::List,
        (JrtProvider,"newByteChannel",OPEN)=>Self::Channel,
        (JrtProvider,"checkAccess",CHECK)=>Self::Check,
        (JrtProvider,"readAttributes",QUERY)=>Self::Query,
        (JrtProvider,"readAttributes","(Ljava/nio/file/Path;Ljava/lang/String;[Ljava/nio/file/LinkOption;)Ljava/util/Map;")=>Self::Named(false),
        (JrtProvider,"setAttribute","(Ljava/nio/file/Path;Ljava/lang/String;Ljava/lang/Object;[Ljava/nio/file/LinkOption;)V")=>Self::Named(true),
        (JrtProvider,"getFileAttributeView",VIEW)=>Self::View,
        (JrtView,"readAttributes","()Ljava/nio/file/attribute/BasicFileAttributes;")=>Self::ViewRead,
        (JrtView,"setTimes","(Ljava/nio/file/attribute/FileTime;Ljava/nio/file/attribute/FileTime;Ljava/nio/file/attribute/FileTime;)V")=>Self::SetTimes,
        (JrtSystem,"getFileStores",ITERABLE)=>Self::Stores,
        (JrtProvider,"getFileStore","(Ljava/nio/file/Path;)Ljava/nio/file/FileStore;")=>Self::Store,
        (JrtStore,"supportsFileAttributeView","(Ljava/lang/Class;)Z"|"(Ljava/lang/String;)Z")=>Self::Supports(descriptor=="(Ljava/lang/Class;)Z"),
        (JrtStore,"getFileStoreAttributeView","(Ljava/lang/Class;)Ljava/nio/file/attribute/FileStoreAttributeView;")=>Self::StoreView,
        (JrtSystem,"close","()V")=>Self::Close,
        (JrtSystem,"provider",PROVIDER)=>Self::Provider,
        (JrtSystem,"isOpen",BOOL)=>Self::IsOpen,
        (JrtSystem,"getPath",PATH_FACTORY)=>Self::Make,
        (JrtPath,"getFileSystem",FS)=>Self::System,
        (JrtPath,"toUri","()Ljava/net/URI;")=>Self::Uri,
        (JrtAttributes,"size","()J")=>Self::Size,
        (JrtAttributes,"isSymbolicLink",BOOL)=>Self::Directory(2),
        (JrtAttributes,"fileKey","()Ljava/lang/Object;")=>Self::Key,
        (JrtAttributes,"creationTime"|"lastModifiedTime"|"lastAccessTime",TIME)=>Self::Time,
        (JrtAttributes,"isDirectory"|"isRegularFile",BOOL)=>Self::Directory(i32::from(name=="isDirectory")),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let fs = l.builtin_instance(SYSTEM);
        match self {
            Self::View
            | Self::ViewRead
            | Self::Named(_)
            | Self::Store
            | Self::Stores
            | Self::Supports(_)
            | Self::StoreView => return view::emit(self, l, c),
            Self::SetTimes => throw(Builtin::ReadOnlyFileSystemException, l, c),
            Self::Same => return path::same(PATH_TYPE, l, c),
            Self::Packages => return packages::index(l, c),
            Self::Lookup(path, create) => return lookup(path, create, l, c),
            Self::Provider => field(fs, OWNER, 0, c),
            Self::System => field(l.builtin_instance(PATH_TYPE), MOUNT, 0, c),
            Self::Make => return path::make(PATH_TYPE, l, c),
            Self::Uri => return uri(l, c),
            Self::IsOpen => {
                field(fs, STATE, 0, c);
                c.extend([W::I32Const(CLOSED), W::I32Ne]);
            }
            Self::Close => {
                field(fs, STATE, 0, c);
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw(Builtin::UnsupportedOperationException, l, c);
                c.extend([
                    W::End,
                    W::LocalGet(0),
                    cast(fs),
                    W::I32Const(CLOSED),
                    W::StructSet {
                        struct_type_index: fs,
                        field_index: STATE,
                    },
                ]);
            }
            Self::Link | Self::Check | Self::Query | Self::Channel | Self::List => {
                return access(self, l, c);
            }
            Self::Size => {
                field(l.builtin_instance(ATTR), 0, 0, c);
                c.push(W::I64ExtendI32U);
            }
            Self::Directory(dir) => {
                field(l.builtin_instance(ATTR), 1, 0, c);
                // JRT counts a non-followed module link as both regular and symbolic.
                if dir == 0 {
                    c.extend([W::I32Const(1), W::I32Ne]);
                } else {
                    c.extend([W::I32Const(dir), W::I32Eq]);
                }
            }
            Self::Key => {
                let attr = l.builtin_instance(ATTR);
                field(attr, 1, 0, c);
                c.extend([
                    W::I32Const(2),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(concat::word("/modules", l)),
                ]);
                field(attr, 2, 0, c);
                field(attr, 2, 0, c);
                c.extend([
                    W::I32Const(47),
                    W::Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
                    W::Call(virtual_call(
                        Builtin::String,
                        "substring",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(l.concatenate_strings(2)),
                    W::Else,
                ]);
                field(attr, 2, 0, c);
                c.push(W::End);
            }
            Self::Time => c.extend([
                W::I64Const(0),
                W::Call(static_call(
                    Builtin::NioPath(FileTime),
                    "fromMillis",
                    "(J)Ljava/nio/file/attribute/FileTime;",
                    l,
                )?),
            ]),
        }
        Ok(vec![])
    }
}

fn reject<R: Read + Seek>(message: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::Call(concat::word(message, l)),
        c,
    );
    c.push(W::End);
}

fn lookup<R: Read + Seek>(
    path: bool,
    create: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let provider = l.builtin_instance(PROVIDER_TYPE);
    let fs = l.builtin_instance(SYSTEM);
    let name = if create { 3 } else { 2 };
    nonnull(1, l, c);
    if create {
        nonnull(2, l, c);
    }
    c.extend([
        W::Call(concat::word("jrt", l)),
        W::LocalGet(1),
        W::Call(virtual_call(URI, "getScheme", STRING, l)?),
        W::Call(virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::I32Eqz,
    ]);
    reject("URI does not match this provider", l, c);
    for (method, msg) in [
        ("getAuthority", "Authority component present"),
        ("getQuery", "Query component present"),
        ("getFragment", "Fragment component present"),
    ] {
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(URI, method, STRING, l)?),
            W::RefIsNull,
            W::I32Eqz,
        ]);
        reject(msg, l, c);
    }
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(URI, "getPath", STRING, l)?),
        W::LocalTee(name),
        W::RefIsNull,
    ]);
    reject(
        if path {
            "Invalid path component"
        } else {
            "Path component is undefined"
        },
        l,
        c,
    );
    c.extend([W::LocalGet(name), W::Call(concat::word("/", l))]);
    if path {
        c.extend([
            W::Call(virtual_call(
                Builtin::String,
                "startsWith",
                "(Ljava/lang/String;)Z",
                l,
            )?),
            W::I32Eqz,
            W::LocalGet(name),
            W::Call(concat::word("..", l)),
            W::Call(virtual_call(
                Builtin::String,
                "contains",
                "(Ljava/lang/CharSequence;)Z",
                l,
            )?),
            W::I32Or,
        ]);
        reject("Invalid path component", l, c);
    } else {
        c.extend([W::Call(l.string_equals()), W::I32Eqz]);
        reject("Path component should be '/'", l, c);
    }
    if create {
        c.extend([W::LocalGet(0), W::I32Const(PRIVATE), NIL, W::StructNew(fs)]);
    } else {
        field(provider, 0, 0, c);
        c.extend([
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            cast(provider),
            W::LocalGet(0),
            W::I32Const(SHARED),
            NIL,
            W::StructNew(fs),
            W::StructSet {
                struct_type_index: provider,
                field_index: 0,
            },
            W::End,
        ]);
        field(provider, 0, 0, c);
        if path {
            c.extend([
                W::Call(concat::word("/modules", l)),
                W::LocalGet(name),
                W::Call(l.concatenate_strings(2)),
                W::I32Const(0),
                W::ArrayNewDefault(l.classes.load("[Ljava/lang/String;")?),
                W::Call(virtual_call(
                    Builtin::NioPath(FileSystem),
                    "getPath",
                    PATH_FACTORY,
                    l,
                )?),
            ]);
        }
    }
    Ok(vec![PAYLOAD])
}

fn uri<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<Vec<ValType>> {
    let (ty, init) = constructor(
        URI,
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
        l,
    )?;
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(PATH, "toAbsolutePath", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "toString", STRING, l)?),
        W::LocalTee(1),
        W::Call(concat::word("/modules", l)),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
        W::Call(concat::word("jrt:/", l)),
    ]);
    http::uri::from_text(l, c);
    c.extend([
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(concat::word("/modules/", l)),
        W::Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::I32Eqz,
        W::LocalGet(1),
        W::Call(concat::word("..", l)),
        W::Call(virtual_call(
            Builtin::String,
            "contains",
            "(Ljava/lang/CharSequence;)Z",
            l,
        )?),
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IOError, l, c);
    c.extend([
        W::End,
        W::StructNewDefault(ty),
        W::LocalTee(2),
        W::Call(concat::word("jrt", l)),
        W::LocalGet(1),
        W::I32Const(8),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        NIL,
        W::Call(init),
        W::LocalGet(2),
    ]);
    Ok(vec![PAYLOAD; 2])
}

const NAME: u32 = 4;
const URL: u32 = 5;
const TEMP: u32 = 6;
const ENTRY_ID: u32 = 7;
const DIR: u32 = 8;
const INDEX: u32 = 9;

// The URL table is the sole namespace. Its entries already reflect module
// resolution and the classes included in this particular application.
fn access<R: Read + Seek>(
    op: Operation,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let path = l.builtin_instance(PATH_TYPE);
    let system = l.builtin_instance(SYSTEM);
    nonnull(1, l, c);
    if !matches!(op, Operation::Link) {
        nonnull(2, l, c);
    }
    c.push(W::LocalGet(1));
    l.type_test(path, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw(Builtin::NioPath(ProviderMismatch), l, c);
    c.push(W::End);
    field(path, MOUNT, 1, c);
    c.extend([
        cast(system),
        W::StructGet {
            struct_type_index: system,
            field_index: STATE,
        },
        W::I32Const(CLOSED),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NioPath(ClosedFileSystem), l, c);
    c.push(W::End);
    if matches!(op, Operation::Channel) {
        channel::require_read_only(l, c)?;
    }
    if matches!(op, Operation::Query) {
        crate::wasm::bytecode::filesystem::path::attributes::follows(3, 12, 13, l, c)?;
        let attr = l
            .classes
            .load_builtin(Builtin::NioPath(Class::BasicFile(basic::Kind::Attributes)));
        c.extend([
            W::LocalGet(2),
            W::Call(l.class_mirror(attr).1),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::UnsupportedOperationException, l, c);
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(PATH, "toAbsolutePath", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "normalize", TO_PATH, l)?),
        W::Call(virtual_call(PATH, "toString", STRING, l)?),
        W::LocalSet(NAME),
        W::Block(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(DIR),
    ]);
    packages::resolve(op, l, c)?;
    for root in ["/", "/modules", "/packages"] {
        c.extend([
            W::LocalGet(NAME),
            W::Call(concat::word(root, l)),
            W::Call(l.string_equals()),
            W::BrIf(0),
        ]);
    }
    c.extend([
        W::LocalGet(NAME),
        W::Call(concat::word("/modules/", l)),
        W::Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
        W::Call(concat::word("jrt:", l)),
        W::LocalGet(NAME),
        W::I32Const(8),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(l.concatenate_strings(2)),
        W::LocalTee(TEMP),
        W::Call(l.resource_url_by_address()),
        W::LocalTee(URL),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::Call(concat::word("/", l)),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(TEMP),
    ]);
    let table = l.resource_table()?;
    table.jrt_prefix(TEMP, INDEX, l, c)?;
    c.extend([W::BrIf(2), W::Else]);
    field(l.builtin_instance(Builtin::Url), 0, URL, c);
    c.extend([
        W::LocalSet(ENTRY_ID),
        W::I32Const(0),
        W::LocalSet(DIR),
        W::Br(2),
        W::End,
        W::End,
    ]);
    channel::path_error(false, NAME, TEMP, l, c)?;
    c.push(W::End);
    match op {
        Operation::Link => throw(Builtin::IOException, l, c),
        Operation::Channel => {
            c.extend([W::LocalGet(DIR), W::If(BlockType::Empty)]);
            channel::path_error(true, NAME, TEMP, l, c)?;
            c.extend([W::End, NIL]);
            table.jrt_length(ENTRY_ID, c);
            c.extend([
                W::I64ExtendI32U,
                W::LocalGet(URL),
                W::Call(stream(l)?),
                W::LocalTee(TEMP),
                W::LocalGet(TEMP),
                W::Call(channel::adapt(l)?),
                W::I64Const(0),
                W::StructNew(l.builtin_instance(Builtin::NioPath(JrtChannel))),
            ]);
        }
        Operation::Query => {
            c.extend([
                W::LocalGet(DIR),
                W::If(BlockType::Result(I)),
                W::I32Const(0),
                W::Else,
            ]);
            table.jrt_length(ENTRY_ID, c);
            c.extend([
                W::End,
                W::LocalGet(DIR),
                W::LocalGet(NAME),
                W::StructNew(l.builtin_instance(ATTR)),
            ]);
        }
        Operation::Check => {
            c.extend([W::I32Const(0), W::LocalSet(INDEX)]);
            attributes::check_modes(INDEX, l, c)?;
        }
        Operation::List => {
            c.extend([W::LocalGet(DIR), W::I32Eqz, W::If(BlockType::Empty)]);
            throw(Builtin::IoException(io::Class::NotDirectory), l, c);
            c.push(W::End);
            list(l, c)?;
        }
        _ => unreachable!(),
    }
    let mut locals = vec![
        PAYLOAD;
        match op {
            Operation::Link => 5,
            Operation::Check | Operation::List => 4,
            _ => 3,
        }
    ];
    locals.extend([I; 7]);
    locals.extend([PAYLOAD; 2]);
    Ok(locals)
}

fn stream<R: Read + Seek>(l: &mut Linker<R>) -> Result<u32> {
    virtual_call(Builtin::Url, "openStream", "()Ljava/io/InputStream;", l)
}

// Only materialize immediate child names. The shared directory iterator
// resolves these against the original Path and invokes the caller's filter.
fn list<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    const NAME: u32 = 4;
    const SET_LOCAL: u32 = 5;
    const PREFIX: u32 = 6;
    const LEN: u32 = 7;
    const END: u32 = 8;
    const INDEX: u32 = 9;
    const CURRENT: u32 = 14;
    let set = Builtin::Collections(collections::Class::LinkedHashSet);
    let (ty, init) = constructor(set, "()V", l)?;
    let add = virtual_call(set, "add", "(Ljava/lang/Object;)Z", l)?;
    let substring = virtual_call(Builtin::String, "substring", "(I)Ljava/lang/String;", l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(SET_LOCAL),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::LocalGet(NAME),
        W::Call(concat::word("/", l)),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
    ]);
    for child in ["modules", "packages"] {
        c.extend([
            W::LocalGet(SET_LOCAL),
            W::Call(concat::word(child, l)),
            W::Call(add),
            W::Drop,
        ]);
    }
    c.extend([
        W::Br(1),
        W::End,
        W::LocalGet(NAME),
        W::Call(concat::word("/modules", l)),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
        W::Call(concat::word("jrt:/", l)),
        W::LocalSet(PREFIX),
    ]);
    let table = l.resource_table()?;
    table.jrt_prefix(PREFIX, INDEX, l, c)?;
    c.extend([
        W::Drop,
        W::End,
        W::LocalGet(PREFIX),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(PREFIX),
        W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
        W::LocalSet(LEN),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    table.jrt_next(INDEX, c);
    c.extend([
        W::LocalTee(CURRENT),
        W::LocalGet(PREFIX),
        W::Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(SET_LOCAL),
        W::LocalGet(CURRENT),
        W::LocalGet(LEN),
        W::Call(substring),
        W::LocalTee(CURRENT),
        W::I32Const(47),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
        W::LocalTee(END),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(CURRENT),
        W::Else,
        W::LocalGet(CURRENT),
        W::I32Const(0),
        W::LocalGet(END),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            l,
        )?),
        W::End,
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(SET_LOCAL),
        W::StructNew(l.builtin_instance(directory::STREAM)),
    ]);
    Ok(())
}
