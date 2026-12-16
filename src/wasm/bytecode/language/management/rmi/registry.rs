//! Per-runtime loopback registries. A lookup handle resolves the port on each
//! operation so it can be obtained before createRegistry and reused after unexport.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    collections::{self, Class as Collection},
    instant::static_call,
    link::NULL_REF,
    standard,
};
const MAP: Builtin = Builtin::Collections(Collection::HashMap);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const PORT: u32 = 0;
const BINDINGS: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Create(u32),
    Get(u32, bool),
    Action(bool, Action),
}
#[derive(Clone, Copy, PartialEq)]
pub(in crate::wasm::bytecode) enum Action {
    Bind,
    Rebind,
    Lookup,
    Unbind,
    List,
}

fn global<R: Read + Seek>(l: &mut Linker<R>) -> u32 {
    l.object_constant(MAP, "javawcLocalRmiRegistries").index
}

fn map<R: Read + Seek>(
    class: u32,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, MAP, EMPTY, l)?;
    c.extend([W::StructNewDefault(ty), W::LocalTee(local), W::Call(init)]);
    Ok(())
}

fn box_port<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<u32> {
    static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "valueOf",
        "(I)Ljava/lang/Integer;",
        l,
    )
}

fn reject<R: Read + Seek>(ex: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    documents::throw(ex, l, c);
    c.push(W::End);
}

impl Op {
    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Action(false, _)) {
            PUBLIC
        } else {
            PUBLIC | STATIC
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let ty = l.builtin_instance(builtin(LocalRegistry));
        match self {
            Self::Create(n) => {
                let slot = global(l);
                let boxed = box_port(class, l)?;
                let get = virtual_call(MAP, "get", GET, l)?;
                let put = virtual_call(MAP, "put", PUT, l)?;
                c.extend([W::LocalGet(0), W::I32Const(65535), W::I32GtU]);
                reject(Builtin::IllegalArgumentException, l, c);
                if n == 3 {
                    for i in [1, 2] {
                        c.extend([W::LocalGet(i), W::RefIsNull, W::I32Eqz]);
                        reject(builtin(ExportException), l, c);
                    }
                }
                c.extend([W::GlobalGet(slot), W::RefIsNull, W::If(BlockType::Empty)]);
                map(class, n, l, c)?;
                c.extend([
                    W::LocalGet(n),
                    W::GlobalSet(slot),
                    W::End,
                    W::LocalGet(0),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(49152),
                    W::LocalSet(0),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::GlobalGet(slot),
                    W::LocalGet(0),
                    W::Call(boxed),
                    W::Call(get),
                    W::RefIsNull,
                    W::BrIf(1),
                    W::LocalGet(0),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalTee(0),
                    W::I32Const(65535),
                    W::I32GtU,
                ]);
                reject(builtin(ExportException), l, c);
                c.extend([
                    W::Br(0),
                    W::End,
                    W::End,
                    W::End,
                    W::GlobalGet(slot),
                    W::LocalGet(0),
                    W::Call(boxed),
                    W::Call(get),
                    W::RefIsNull,
                    W::I32Eqz,
                ]);
                reject(builtin(ExportException), l, c);
                map(class, n, l, c)?;
                c.extend([
                    W::GlobalGet(slot),
                    W::LocalGet(0),
                    W::Call(boxed),
                    W::LocalGet(0),
                    W::LocalGet(n),
                    W::StructNew(ty),
                    W::LocalTee(n),
                    W::Call(put),
                    W::Drop,
                    W::LocalGet(n),
                ]);
                Ok(vec![PAYLOAD])
            }
            Self::Get(n, host) => {
                if n > u32::from(host) {
                    let i = u32::from(host);
                    c.extend([
                        W::LocalGet(i),
                        W::I32Const(0),
                        W::I32LeS,
                        W::If(BlockType::Result(I32)),
                        W::I32Const(1099),
                        W::Else,
                        W::LocalGet(i),
                        W::End,
                    ]);
                } else {
                    c.push(W::I32Const(1099));
                }
                c.push(W::LocalSet(n));
                if host {
                    let equal = virtual_call(
                        Builtin::String,
                        "equalsIgnoreCase",
                        "(Ljava/lang/String;)Z",
                        l,
                    )?;
                    c.extend([
                        W::LocalGet(0),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                    ]);
                    for name in ["", "localhost", "127.0.0.1", "::1", "[::1]"] {
                        c.extend([
                            W::LocalGet(0),
                            W::Call(word(name, l)),
                            W::Call(equal),
                            W::I32Or,
                        ]);
                    }
                    c.extend([
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(-2),
                        W::LocalSet(n),
                        W::End,
                        W::End,
                    ]);
                }
                if n == 3 {
                    c.extend([
                        W::LocalGet(2),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(-2),
                        W::LocalSet(n),
                        W::End,
                    ]);
                }
                c.extend([W::LocalGet(n), W::RefNull(NULL_REF), W::StructNew(ty)]);
                Ok(vec![I32])
            }
            Self::Action(naming, action) => action.emit(naming, class, ty, l, c),
        }
    }
}

impl Action {
    fn emit<R: Read + Seek>(
        self,
        naming: bool,
        class: u32,
        ty: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let set = matches!(self, Self::Bind | Self::Rebind);
        let list = self == Self::List;
        let name = u32::from(!naming);
        let count = if list { 1 } else { name + 1 + u32::from(set) };
        let port = count;
        let prefix = count + 1;
        let registry = count + 2;
        let bindings = count + 3;
        let tmp = count + 4;
        let index = count + 5;
        let locals = vec![I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I32];
        let slot = global(l);
        let get = virtual_call(MAP, "get", GET, l)?;
        let boxed = box_port(class, l)?;
        let string = l.runtime_string();
        if naming {
            nonnull(0, l, c);
            let chars = l.classes.load("[C")?;
            c.extend(standard::text(0, string, chars));
            c.extend([
                W::Call(l.import(Import::RmiName)),
                W::LocalSet(name),
                W::LocalSet(prefix),
                W::LocalTee(port),
                W::I32Const(-1),
                W::I32Eq,
            ]);
            reject(Builtin::MalformedURLException, l, c);
            c.extend([
                W::LocalGet(name),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(name),
                cast(chars),
                W::StructNew(string),
                W::LocalSet(name),
                W::End,
            ]);
            if list {
                c.extend([
                    W::LocalGet(prefix),
                    cast(chars),
                    W::StructNew(string),
                    W::LocalSet(prefix),
                ]);
            }
        } else {
            field(ty, PORT, 0, c);
            c.push(W::LocalSet(port));
        }
        if naming && self == Self::Lookup {
            c.extend([
                W::LocalGet(name),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(port),
                W::RefNull(NULL_REF),
                W::StructNew(ty),
                W::Return,
                W::End,
            ]);
        }
        if !list {
            nonnull(name, l, c);
        }
        if set {
            nonnull(name + 1, l, c);
        }
        if !naming {
            field(ty, BINDINGS, 0, c);
            c.extend([W::LocalTee(bindings), W::RefIsNull, W::If(BlockType::Empty)]);
        }
        c.extend([W::GlobalGet(slot), W::RefIsNull]);
        reject(builtin(ConnectException), l, c);
        c.extend([
            W::GlobalGet(slot),
            W::LocalGet(port),
            W::Call(boxed),
            W::Call(get),
            W::LocalTee(registry),
            W::RefIsNull,
        ]);
        reject(builtin(ConnectException), l, c);
        field(ty, BINDINGS, registry, c);
        c.push(W::LocalSet(bindings));
        if !naming {
            c.push(W::End);
        }
        c.push(W::LocalGet(bindings));
        match self {
            Self::List => {
                let strings = l.classes.load("[Ljava/lang/String;")?;
                let set = Builtin::Collections(Collection::Set);
                c.extend([
                    W::Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
                    W::I32Const(0),
                    W::ArrayNewDefault(strings),
                    W::Call(virtual_call(
                        set,
                        "toArray",
                        "([Ljava/lang/Object;)[Ljava/lang/Object;",
                        l,
                    )?),
                ]);
                if naming {
                    c.extend([
                        W::LocalSet(tmp),
                        W::Block(BlockType::Empty),
                        W::Loop(BlockType::Empty),
                        W::LocalGet(index),
                        W::LocalGet(tmp),
                        cast(strings),
                        W::ArrayLen,
                        W::I32GeU,
                        W::BrIf(1),
                        W::LocalGet(tmp),
                        cast(strings),
                        W::LocalGet(index),
                        W::LocalGet(prefix),
                        W::LocalGet(tmp),
                        cast(strings),
                        W::LocalGet(index),
                        W::ArrayGet(strings),
                        W::Call(l.concatenate_strings(2)),
                        W::ArraySet(strings),
                        W::LocalGet(index),
                        W::I32Const(1),
                        W::I32Add,
                        W::LocalSet(index),
                        W::Br(0),
                        W::End,
                        W::End,
                        W::LocalGet(tmp),
                    ]);
                }
            }
            Self::Bind | Self::Rebind => {
                if self == Self::Bind {
                    c.extend([W::LocalGet(name), W::Call(get), W::RefIsNull, W::I32Eqz]);
                    reject(builtin(AlreadyBoundException), l, c);
                    c.push(W::LocalGet(bindings));
                }
                c.extend([
                    W::LocalGet(name),
                    W::LocalGet(name + 1),
                    W::Call(virtual_call(MAP, "put", PUT, l)?),
                    W::Drop,
                ]);
            }
            Self::Lookup | Self::Unbind => {
                let op = if self == Self::Lookup {
                    get
                } else {
                    virtual_call(MAP, "remove", GET, l)?
                };
                c.extend([
                    W::LocalGet(name),
                    W::Call(op),
                    W::LocalTee(tmp),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(builtin(NotBoundException)),
                    W::LocalGet(name),
                    c,
                );
                c.push(W::End);
                if self == Self::Lookup {
                    c.push(W::LocalGet(tmp));
                }
            }
        }
        Ok(locals)
    }
}

pub(super) fn unexport_registry<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    exported(l, c, true)
}
pub(super) fn return_stub<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    exported(l, c, false)
}
fn exported<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
    remove: bool,
) -> Result<()> {
    let ty = l.classes.load_builtin(builtin(LocalRegistry));
    let slot = global(l);
    let boxed = box_port(ty, l)?;
    let get = virtual_call(MAP, "get", GET, l)?;

    c.extend([
        W::LocalGet(0),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(ty)),
        W::If(BlockType::Empty),
        W::GlobalGet(slot),
        W::RefIsNull,
    ]);
    reject(builtin(NoSuchObjectException), l, c);
    c.push(W::GlobalGet(slot));
    field(ty, PORT, 0, c);
    c.extend([
        W::Call(boxed),
        W::Call(get),
        W::LocalGet(0),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(builtin(NoSuchObjectException), l, c);
    if remove {
        c.push(W::GlobalGet(slot));
        field(ty, PORT, 0, c);
        c.extend([
            W::Call(boxed),
            W::Call(virtual_call(MAP, "remove", GET, l)?),
            W::Drop,
            W::I32Const(1),
        ]);
    } else {
        field(ty, PORT, 0, c);
        c.extend([
            W::RefNull(NULL_REF),
            W::StructNew(l.builtin_instance(builtin(LocalRegistry))),
        ]);
    }
    c.extend([W::Return, W::End]);
    Ok(())
}
