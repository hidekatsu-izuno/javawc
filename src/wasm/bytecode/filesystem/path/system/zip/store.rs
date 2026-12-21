//! FileStore describes the archive itself. Capacity of a writable mount
//! comes from the filesystem containing the backing file.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    filesystem::path::{basic, file_store},
};

const STORE: Builtin = Builtin::NioPath(ZipStore);
const API: Builtin = Builtin::NioPath(Class::FileStore(file_store::Kind::Store));
const GET_STORE: &str = "(Ljava/nio/file/Path;)Ljava/nio/file/FileStore;";
const ATTR: &str = "(Ljava/lang/String;)Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    List,
    Open,
    Name,
    Supports(bool),
    Space(&'static str),
    Attribute,
    None,
}
impl Operation {
    runtime_methods! {
        [pub(super) fn] class,_name,descriptor=>Self;
        (ZipSystem,"getFileStores",ITERABLE)=>Self::List,
        (ZipProvider,"getFileStore",GET_STORE)=>Self::Open,
        (ZipStore,"name",STRING)=>Self::Name,
        (ZipStore,"supportsFileAttributeView","(Ljava/lang/Class;)Z"|"(Ljava/lang/String;)Z")=>Self::Supports(descriptor=="(Ljava/lang/Class;)Z"),
        (ZipStore,"getTotalSpace","()J")=>Self::Space("getTotalSpace"),
        (ZipStore,"getUsableSpace","()J")=>Self::Space("getUsableSpace"),
        (ZipStore,"getUnallocatedSpace","()J")=>Self::Space("getUnallocatedSpace"),
        (ZipStore,"getAttribute",ATTR)=>Self::Attribute,
        (ZipStore,"getFileStoreAttributeView","(Ljava/lang/Class;)Ljava/nio/file/attribute/FileStoreAttributeView;")=>Self::None,
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let store = l.builtin_instance(STORE);
        let fs = l.builtin_instance(FILE);
        match self {
            Self::List => {
                check(0, l, c);
                collections::singleton_list(l, c, |c| {
                    field(fs, SOURCE, 0, c);
                    field(fs, posix::DEFAULTS, 0, c);
                    field(fs, READ_ONLY, 0, c);
                    c.push(W::StructNew(store))
                })?;
            }
            Self::Open => {
                nonnull(1, l, c);
                let path = l.builtin_instance(MEMBER);
                c.push(W::LocalGet(1));
                l.type_test(path, c);
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw(Builtin::NioPath(ProviderMismatch), l, c);
                c.push(W::End);
                c.extend([
                    W::LocalGet(1),
                    W::Call(attributes::snapshot_call(l)?),
                    W::Drop,
                ]);
                field(path, MOUNT, 1, c);
                c.push(W::LocalSet(2));
                field(fs, SOURCE, 2, c);
                field(fs, posix::DEFAULTS, 2, c);
                field(fs, READ_ONLY, 2, c);
                c.push(W::StructNew(store));
                return Ok(vec![PAYLOAD]);
            }
            Self::Name => {
                field(store, 0, 0, c);
                c.extend([
                    W::Call(virtual_call(PATH, "toString", STRING, l)?),
                    W::Call(concat::word("/", l)),
                    W::Call(l.concatenate_strings(2)),
                ]);
            }
            Self::Supports(class) => {
                nonnull(1, l, c);
                if class {
                    let view = l.classes.load_builtin(basic::BASIC_VIEW);
                    c.extend([W::LocalGet(1), W::Call(l.class_mirror(view).1), W::RefEq]);
                } else {
                    for name in ["basic", "zip"] {
                        c.extend([
                            W::LocalGet(1),
                            W::Call(concat::word(name, l)),
                            W::Call(l.string_equals()),
                        ]);
                    }
                    c.push(W::I32Or);
                }
                field(store, 1, 0, c);
                c.extend([W::RefIsNull, W::I32Eqz]);
                for (name, view) in [
                    ("posix", basic::posix::VIEW_TYPE),
                    ("owner", basic::owner::VIEW_TYPE),
                ] {
                    c.push(W::LocalGet(1));
                    if class {
                        let ty = l.classes.load_builtin(view);
                        c.extend([W::Call(l.class_mirror(ty).1), W::RefEq]);
                    } else {
                        c.extend([W::Call(concat::word(name, l)), W::Call(l.string_equals())]);
                    }
                }
                c.extend([W::I32Or, W::I32And, W::I32Or]);
            }
            Self::Space("getTotalSpace") => {
                field(store, 0, 0, c);
                c.push(W::Call(static_call(
                    Builtin::NioPath(Files),
                    "size",
                    "(Ljava/nio/file/Path;)J",
                    l,
                )?));
            }
            Self::Space(name) => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(API, "isReadOnly", BOOL, l)?),
                    W::If(BlockType::Result(ValType::I64)),
                    W::I64Const(0),
                    W::Else,
                ]);
                field(store, 0, 0, c);
                c.extend([
                    W::Call(static_call(
                        Builtin::NioPath(Files),
                        "getFileStore",
                        GET_STORE,
                        l,
                    )?),
                    W::Call(virtual_call(API, name, "()J", l)?),
                    W::End,
                ]);
            }
            Self::Attribute => {
                nonnull(1, l, c);
                for (key, name) in [
                    ("totalSpace", "getTotalSpace"),
                    ("usableSpace", "getUsableSpace"),
                    ("unallocatedSpace", "getUnallocatedSpace"),
                ] {
                    c.extend([
                        W::LocalGet(1),
                        W::Call(concat::word(key, l)),
                        W::Call(l.string_equals()),
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Call(virtual_call(API, name, "()J", l)?),
                        W::Call(static_call(
                            Builtin::Wrapper(Primitive::Long),
                            "valueOf",
                            "(J)Ljava/lang/Long;",
                            l,
                        )?),
                        W::Return,
                        W::End,
                    ]);
                }
                throw(Builtin::UnsupportedOperationException, l, c);
            }
            Self::None => c.push(W::RefNull(NULL_REF)),
        }
        Ok(vec![])
    }
}
