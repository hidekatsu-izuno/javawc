//! Resolve EL names through the application context loader, without running
//! class initializers or embedding a second index of application classes.
use super::*;
use crate::wasm::bytecode::concat::word;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode::servlet) enum Action {
    Handler,
    Init,
    Package,
    Register(bool),
    Resolve(bool),
}

const PACKAGES: u32 = 2;
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const STR: Builtin = Builtin::String;

impl Action {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Handler => lazy_field(class, 5, Builtin::Servlet(ElImportHandler), l, c)?,
            Self::Init | Self::Package => {
                collection(class, PACKAGES, C::ArrayList, l, c)?;
                c.push(if self == Self::Init {
                    W::Call(word("java.lang", l))
                } else {
                    W::LocalGet(1)
                });
                c.extend([
                    W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
                    W::Drop,
                ]);
            }
            Self::Register(member) => {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::I32Const(46),
                    W::Call(virtual_call(STR, "lastIndexOf", "(I)I", l)?),
                    W::LocalTee(2),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::Servlet(ElException)),
                ));
                c.push(W::End);
                collection(class, member as u32, C::HashMap, l, c)?;
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::Call(virtual_call(STR, "substring", "(I)Ljava/lang/String;", l)?),
                    W::LocalGet(1),
                ]);
                if member {
                    c.extend([
                        W::I32Const(0),
                        W::LocalGet(2),
                        W::Call(virtual_call(STR, "substring", "(II)Ljava/lang/String;", l)?),
                    ]);
                }
                c.extend([W::Call(virtual_call(MAP, "put", PUT, l)?), W::Drop]);
                return Ok(vec![ValType::I32]);
            }
            Self::Resolve(member) => return resolve(class, member, l, c),
        }
        Ok(vec![])
    }
}

// Local 2 holds a binary name, 3 the package iterator, 4 a mirror or
// exception, 5 the candidate's modifiers. Only ClassNotFoundException is
// a miss. Linkage errors and loader exceptions must reach the caller.
fn resolve<R: Read + Seek>(
    class: u32,
    member: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let slot = member as u32;
    c.extend(get(class, slot, 0));
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    c.extend(get(class, slot, 0));
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            MAP,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(2),
        W::End,
    ]);
    if !member {
        c.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
        c.extend(get(class, PACKAGES, 0));
        c.extend([
            W::Call(virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", l)?),
            W::LocalSet(3),
            W::End,
        ]);
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
    ]);
    if member {
        c.push(W::BrIf(1));
    } else {
        let concat = virtual_call(STR, "concat", "(Ljava/lang/String;)Ljava/lang/String;", l)?;
        c.extend([
            W::If(BlockType::Empty),
            W::LocalGet(3),
            W::RefIsNull,
            W::BrIf(2),
            W::LocalGet(3),
            W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
            W::I32Eqz,
            W::BrIf(2),
            W::LocalGet(3),
            W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
            W::Call(word(".", l)),
            W::Call(concat),
            W::LocalGet(1),
            W::Call(concat),
            W::LocalSet(2),
            W::End,
        ]);
    }
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(2),
        W::I32Const(0),
        W::Call(static_call(
            class,
            Builtin::Thread,
            "currentThread",
            "()Ljava/lang/Thread;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Thread,
            "getContextClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        W::Call(l.for_name_lookup()),
        W::LocalSet(4),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(4),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::ClassNotFoundException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Throw(exceptions::TAG),
        W::End,
        W::RefNull(NULL_REF),
        W::LocalSet(2),
        W::Br(1),
        W::End,
        W::LocalGet(4),
        W::Call(virtual_call(Builtin::Class, "getModifiers", "()I", l)?),
        W::LocalSet(5),
        W::LocalGet(5),
        W::I32Const(0x601),
        W::I32And,
        W::I32Const(1),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_detail(
        l.exception(Builtin::Servlet(ElException)),
        [W::Call(word(
            "Imported class must be public, and cannot be abstract or an interface",
            l,
        ))],
        c,
    );
    c.push(W::End);
    if !member {
        c.extend([
            W::LocalGet(3),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        collection(class, 0, C::HashMap, l, c)?;
        c.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_call(MAP, "put", PUT, l)?),
            W::Drop,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(4),
        W::Return,
        W::End,
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
