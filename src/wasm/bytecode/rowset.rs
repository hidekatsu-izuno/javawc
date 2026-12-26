//! JDBC RowSet factories and disconnected rows in the guest GC heap.
mod columns;
mod connection;
pub(super) use connection::resolve_conflict;
mod cursor;
mod join;
mod key_columns;
mod match_columns;
mod original;
mod populate;
mod xml;
use super::{
    Body,
    boxing::Primitive,
    collections::Class as Coll,
    concat,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
    rowbase, sql, threads,
};
use crate::java::classfile::{FINAL, MethodRef, PROTECTED, PUBLIC, STATIC};
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};
use crate::wasm::bytecode::NIL;
const I: ValType = ValType::I32;
const BASE: Builtin = Builtin::RowBase(rowbase::Class::Base);
const LIST: Builtin = Builtin::Collections(Coll::ArrayList);
const SQL: Builtin = Builtin::Sql(sql::Class::Exception);
const UNSUPPORTED: Builtin = Builtin::Sql(sql::Class::FeatureNotSupported);
const START: u32 = rowbase::BASE_FIELDS.len() as u32;
const META: u32 = START;
const ROWS: u32 = START + 1;
const POS: u32 = START + 2;
const BUFFER: u32 = START + 3;
const INSERT: u32 = START + 4;
const WAS_NULL: u32 = START + 5;
const CLOSED: u32 = START + 6;
const PAGE: u32 = START + 7;
const TABLE: u32 = START + 8;
const KEYS: u32 = START + 9;
const FILTER: u32 = START + 10;
const ORIGINALS: u32 = START + 11;
const FLAGS: u32 = START + 12;
const MATCH: u32 = START + 13;
const CONNECTION: u32 = START + 14;
const MATCH_NAMES: u32 = START + 15;
const SOURCES: u32 = START + 16;
const TABLES: u32 = START + 17;
const VIEW: u32 = START + 18;
const ROW: &str = "[Ljava/lang/Object;";
const FACTORY: &str = "javax/sql/rowset/RowSetFactory";
const CACHE: &str = "javax/sql/rowset/CachedRowSet";
const RESULT: &str = "java/sql/ResultSet";
const META_API: &str = "java/sql/ResultSetMetaData";
const FACTORY_IMPL: &str = "com/sun/rowset/RowSetFactoryImpl";
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Provider,
    Factory,
    Cached,
    Jdbc,
    Web,
    Filtered,
    Join,
}
impl Class {
    pub(super) const ALL: &[Self] = &[Provider, Factory, Cached, Jdbc, Web, Filtered, Join];
    pub(super) fn name(self) -> &'static str {
        match self {
            Provider => "javax/sql/rowset/RowSetProvider",
            Factory => FACTORY_IMPL,
            Cached => "com/sun/rowset/CachedRowSetImpl",
            Jdbc => "com/sun/rowset/JdbcRowSetImpl",
            Web => "com/sun/rowset/WebRowSetImpl",
            Filtered => "com/sun/rowset/FilteredRowSetImpl",
            Join => "com/sun/rowset/JoinRowSetImpl",
        }
    }
    pub(super) fn access(self) -> u16 {
        if self == Provider {
            PUBLIC
        } else {
            PUBLIC | FINAL
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            Provider | Factory => Builtin::Object,
            _ => BASE,
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            Provider => vec![],
            Factory => vec![api(FACTORY)],
            Jdbc => vec![api(Jdbc.interface()), Builtin::Serializable],
            _ => vec![
                api(self.interface()),
                api("javax/sql/RowSetInternal"),
                Builtin::Serializable,
                Builtin::Cloneable,
            ],
        }
    }
    pub(super) fn for_contract(name: &str) -> Option<Self> {
        match name {
            FACTORY => Some(Factory),
            _ => [Cached, Jdbc, Web, Filtered, Join]
                .into_iter()
                .find(|class| class.interface() == name),
        }
    }
    fn interface(self) -> &'static str {
        match self {
            Jdbc => "javax/sql/rowset/JdbcRowSet",
            Web => "javax/sql/rowset/WebRowSet",
            Filtered => "javax/sql/rowset/FilteredRowSet",
            Join => "javax/sql/rowset/JoinRowSet",
            _ => CACHE,
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Provider | Factory => &[],
            Join | Jdbc => &[
                PAYLOAD, PAYLOAD, I, PAYLOAD, I, I, I, I, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
                PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
            ],
            _ => &[
                PAYLOAD, PAYLOAD, I, PAYLOAD, I, I, I, I, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
                PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD,
            ],
        }
    }
}
fn api(name: &str) -> Builtin {
    Builtin::by_name(name).expect("JDBC contract")
}
fn contract(name: &str) -> sql::jdbc::Contract {
    let Builtin::Sql(sql::Class::Contract(kind)) = api(name) else {
        unreachable!()
    };
    kind
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str);
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::entries(owner).iter().copied()
    }
    fn entries(owner: Class) -> &'static [(&'static str, &'static str)] {
        type Entries = Vec<(&'static str, &'static str)>;
        static CACHE_BY_CLASS: [std::sync::OnceLock<Entries>; Class::ALL.len()] =
            [const { std::sync::OnceLock::new() }; Class::ALL.len()];
        CACHE_BY_CLASS[owner as usize].get_or_init(|| {
            let mut entries = vec![("<init>", "()V")];
            match owner {
            Provider => entries.extend([
                ("newFactory", "()Ljavax/sql/rowset/RowSetFactory;"),
                (
                    "newFactory",
                    "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljavax/sql/rowset/RowSetFactory;",
                ),
            ]),
            Factory => entries.extend(contract(FACTORY).signatures()),
            _ => {
                for interface in [
                    RESULT,
                    "java/sql/Wrapper",
                    "javax/sql/RowSet",
                    "javax/sql/RowSetInternal",
                    "javax/sql/rowset/Joinable",
                    owner.interface(),
                    CACHE,
                    Web.interface(),
                ] {
                    if owner == Jdbc && matches!(interface, CACHE | "javax/sql/RowSetInternal")
                        || matches!(owner, Jdbc | Cached) && interface == Web.interface()
                    {
                        continue;
                    }
                    entries.extend(contract(interface).signatures().filter(|&(n, d)| {
                        rowbase::Method::find(rowbase::Class::Base, n, d).is_none()
                    }));
                }

            }
        }
            entries.sort_unstable();
            entries.dedup();
            entries
        })
    }
    pub(super) fn find(owner: Class, name: &str, desc: &str) -> Option<Self> {
        let entries = Self::entries(owner);
        let index = entries.binary_search(&(name, desc)).ok()?;
        let (name, desc) = entries[index];
        Some(Self(owner, name, desc))
    }
    pub(super) fn access(self) -> u16 {
        match (self.0, self.1) {
            (Provider, "<init>") => PROTECTED,
            (Provider, _) => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let Self(owner, name, desc) = self;
        let mut locals = vec![];
        match (owner, name) {
            (Provider | Factory, "<init>") => {}
            (Provider, "newFactory") => {
                if !desc.starts_with("()") {
                    c.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
                    throw(SQL, l, c);
                    c.push(W::End);
                    c.extend([
                        W::LocalGet(0),
                        W::Call(concat::word("com.sun.rowset.RowSetFactoryImpl", l)),
                        W::Call(l.string_equals()),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    throw(SQL, l, c);
                    c.push(W::End);
                }
                c.push(W::StructNewDefault(
                    l.builtin_instance(Builtin::RowSet(Factory)),
                ));
            }
            (Factory, _) => {
                let ty = match name {
                    "createCachedRowSet" => Cached,
                    "createJdbcRowSet" => Jdbc,
                    "createWebRowSet" => Web,
                    "createJoinRowSet" => Join,
                    "createFilteredRowSet" => Filtered,
                    _ => unreachable!(),
                };
                create(Builtin::RowSet(ty), 1, l, c)?;
                locals.push(PAYLOAD);
            }
            (_, "<init>") => {
                c.extend([W::LocalGet(0), W::Call(init(BASE, l)?)]);
                let params = l
                    .virtual_call(
                        class,
                        &MethodRef {
                            class: BASE.name().into(),
                            name: "initParams".into(),
                            descriptor: "()V".into(),
                        },
                        false,
                    )?
                    .0;
                c.extend([W::LocalGet(0), W::Call(params)]);
                if owner != Jdbc {
                    threads::store(class, 0, rowbase::ISOLATION, W::I32Const(2), c);
                    threads::store(class, 0, rowbase::READ_ONLY, W::I32Const(1), c);
                }
                if owner == Join {
                    for index in [SOURCES, TABLES] {
                        c.extend([W::LocalGet(0), cast(class)]);
                        create(LIST, 1, l, c)?;
                        c.push(set(class, index));
                    }
                }
                if owner != Jdbc {
                    for index in [ROWS, ORIGINALS, FLAGS] {
                        c.extend([W::LocalGet(0), cast(class)]);
                        create(LIST, 1, l, c)?;
                        c.push(set(class, index))
                    }
                }
                locals.push(PAYLOAD)
            }
            (
                _,
                "getMatchColumnIndexes"
                | "getMatchColumnNames"
                | "setMatchColumn"
                | "unsetMatchColumn",
            ) => locals = match_columns::emit(self, class, l, c)?,
            (
                Join,
                "addRowSet" | "getRowSets" | "getRowSetNames" | "getWhereClause" | "setJoinType"
                | "toCachedRowSet",
            ) => locals = join::emit(self, class, l, c)?,
            (Jdbc, _) => locals = connection::live(self, class, l, c)?,
            (_, "writeXml" | "readXml") => locals = xml::emit(self, class, l, c)?,
            (Cached | Web | Filtered | Join, "execute" | "commit" | "rollback" | "acceptChanges") => {
                locals = connection::emit(self, class, l, c)?
            }
            (
                Cached | Web | Filtered | Join,
                "getOriginal" | "getOriginalRow" | "restoreOriginal",
            ) => locals = original::emit(name, class, l, c)?,
            (_, "populate") => locals = populate::emit(class, desc, l, c)?,
            (_, "getMetaData") => field(class, META, 0, c),
            (_, "setMetaData") => {
                nonnull(1, l, c);
                // A proxy may return the row set across Wasm images. Its
                // nested metadata does not pass through the return boundary.
                l.publish_shared_object(1, c);
                threads::store(class, 0, META, W::LocalGet(1), c)
            }
            (_, "getStatement" | "getWarnings" | "getRowSetWarnings" | "getCursorName") => {
                c.push(NIL)
            }
            (_, "clearWarnings") => {}
            (_, "getConnection") => field(class, CONNECTION, 0, c),
            (_, "getKeyColumns" | "setKeyColumns") => {
                locals = key_columns::emit(name == "getKeyColumns", class, l, c)?;
            }
            (_, "getPageSize" | "getTableName" | "getFilter" | "isClosed") => {
                field(
                    class,
                    match name {
                        "getPageSize" => PAGE,
                        "getTableName" => TABLE,
                        "getFilter" => FILTER,
                        _ => CLOSED,
                    },
                    0,
                    c,
                )
            }
            (_, "setPageSize" | "setTableName" | "setFilter") => {
                if name == "setPageSize" {
                    c.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
                    reject(l, c);
                    // A zero maxRows means that the row count is unlimited.
                    c.push(W::LocalGet(1));
                    field(class, rowbase::MAX_ROWS, 0, c);
                    c.push(W::I32GtS);
                    field(class, rowbase::MAX_ROWS, 0, c);
                    c.extend([W::I32Const(0), W::I32Ne, W::I32And]);
                    reject(l, c);
                } else if name == "setTableName" {
                    c.extend([W::LocalGet(1), W::RefIsNull]);
                    reject(l, c);
                }
                threads::store(
                    class,
                    0,
                    match name {
                        "setPageSize" => PAGE,
                        "setTableName" => TABLE,
                        _ => FILTER,
                    },
                    W::LocalGet(1),
                    c,
                )
            }
            (_, "isWrapperFor" | "unwrap") => {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::Class,
                        "isInstance",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                ]);
                if name == "unwrap" {
                    c.push(W::I32Eqz);
                    reject(l, c);
                    c.push(W::LocalGet(0))
                }
            }
            (_, "wasNull") => field(class, WAS_NULL, 0, c),
            (_, "findColumn") => locals = columns::lookup(class, l, c)?,
            (_, _)
                if (name == "columnUpdated"
                    || name.starts_with("get")
                    || name.starts_with("update"))
                    && (desc.starts_with("(I") || desc.starts_with("(Ljava/lang/String;")) =>
            {
                locals = columns::access(self, class, l, c)?
            }
            _ => locals = cursor::emit(self, class, l, c)?,
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn init<R: Read + Seek>(owner: Builtin, l: &mut Linker<R>) -> Result<u32> {
    let class = l.classes.load_builtin(owner);
    Ok(l.construct(
        class,
        &MethodRef {
            class: owner.name().into(),
            name: "<init>".into(),
            descriptor: "()V".into(),
        },
        class,
        class,
    )?
    .expect("rowset constructor"))
}
fn create<R: Read + Seek>(
    kind: Builtin,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::StructNewDefault(l.builtin_instance(kind)),
        W::LocalTee(tmp),
        W::Call(init(kind, l)?),
        W::LocalGet(tmp),
    ]);
    Ok(())
}
fn set(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
fn reject<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    throw(SQL, l, c);
    c.push(W::End)
}
fn count<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    field(class, META, 0, c);
    c.push(W::RefIsNull);
    reject(l, c);
    field(class, META, 0, c);
    c.push(W::Call(virtual_call(
        api(META_API),
        "getColumnCount",
        "()I",
        l,
    )?));
    Ok(())
}
fn size<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    field(class, ROWS, 0, c);
    c.push(W::Call(virtual_call(LIST, "size", "()I", l)?));
    Ok(())
}
fn current<R: Read + Seek>(
    class: u32,
    index: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, index, 0, c);
    field(class, POS, 0, c);
    c.extend([
        W::I32Const(1),
        W::I32Sub,
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
    ]);
    Ok(())
}

fn begin(index: u32, limit: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(limit),
        W::I32GeU,
        W::BrIf(1),
    ]);
}
fn end(index: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
