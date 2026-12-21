//! Resolve EL names through the application context loader, without running
//! class initializers or embedding a second index of application classes.
mod statics;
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
const RESOLVED: u32 = 3;
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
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
                if self == Self::Package {
                    nonnull(1, l, c);
                    collection(class, PACKAGES, C::ArrayList, l, c)?;
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(LIST, "contains", "(Ljava/lang/Object;)Z", l)?),
                        W::If(BlockType::Empty),
                        W::Return,
                        W::End,
                    ]);
                }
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
                let separator = if member { 5 } else { 2 };
                c.extend([
                    W::LocalGet(1),
                    W::I32Const(46),
                    W::Call(virtual_call(STR, "lastIndexOf", "(I)I", l)?),
                    W::LocalTee(separator),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::Servlet(ElException)),
                ));
                c.push(W::End);
                if member {
                    return statics::register(class, l, c);
                }
                collection(class, 0, C::HashMap, l, c)?;
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::Call(virtual_call(STR, "substring", "(I)Ljava/lang/String;", l)?),
                    W::LocalGet(1),
                ]);
                c.extend([
                    W::Call(virtual_call(MAP, "putIfAbsent", PUT, l)?),
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                c.extend([
                    W::LocalGet(3),
                    W::LocalGet(1),
                    W::Call(l.string_equals()),
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::Servlet(ElException)),
                ));
                return Ok(vec![ValType::I32, PAYLOAD]);
            }
            Self::Resolve(member) => return resolve(class, member, l, c),
        }
        Ok(vec![])
    }
}

// 2 binary name, 3 package iterator (null for explicit imports),
// 4 candidate or exception, 5 last separator, 6 resolved class.
fn resolve<R: Read + Seek>(
    class: u32,
    member: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let get_key = virtual_call(MAP, "get", GET, l)?;
    let locals = vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD];
    if member {
        nonnull(1, l, c);
    } else {
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(1),
            W::I32Const(46),
            W::Call(virtual_call(STR, "indexOf", "(I)I", l)?),
            W::I32Const(0),
            W::I32GeS,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
        // The handler itself is a private negative-cache marker. No Class
        // mirror can alias it. Do not mix resolutions with explicit imports.
        collection(class, RESOLVED, C::HashMap, l, c)?;
        c.extend([
            W::LocalGet(1),
            W::Call(get_key),
            W::LocalTee(6),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(6),
            W::LocalGet(0),
            W::RefEq,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(6),
            W::Return,
            W::End,
        ]);
    }
    c.extend(get(class, member as u32, 0));
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    c.extend(get(class, member as u32, 0));
    c.extend([W::LocalGet(1), W::Call(get_key), W::LocalSet(2), W::End]);
    if member {
        c.push(W::LocalGet(2));
        return Ok(locals);
    }

    // Start with the explicitly imported canonical name. After a miss,
    // replace separators from the right to try nested binary names.
    let suffix = virtual_call(STR, "substring", "(I)Ljava/lang/String;", l)?;
    let prefix = virtual_call(STR, "substring", "(II)Ljava/lang/String;", l)?;
    let join = l.concatenate_strings(3);
    c.extend([
        W::Block(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    candidate(class, l, c)?;
    c.extend([
        W::LocalGet(4),
        W::LocalTee(6),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(2),
        W::LocalGet(2),
        W::I32Const(46),
        W::Call(virtual_call(STR, "lastIndexOf", "(I)I", l)?),
        W::LocalTee(5),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(2),
        W::I32Const(0),
        W::LocalGet(5),
        W::Call(prefix),
        W::Call(word("$", l)),
        W::LocalGet(2),
        W::LocalGet(5),
        W::I32Const(1),
        W::I32Add,
        W::Call(suffix),
        W::Call(join),
        W::LocalSet(2),
        W::Br(0),
        W::End,
        W::End,
    ]);

    c.extend(get(class, PACKAGES, 0));
    c.extend([
        W::Call(virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", l)?),
        W::LocalSet(3),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(3),
        W::Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        W::Call(word(".", l)),
        W::LocalGet(1),
        W::Call(join),
        W::LocalSet(2),
    ]);
    candidate(class, l, c)?;
    c.extend([
        W::LocalGet(4),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(6),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::Servlet(ElException)),
    ));
    c.extend([
        W::End,
        W::LocalGet(4),
        W::LocalSet(6),
        W::Br(0),
        W::End,
        W::End,
    ]);
    c.extend(get(class, RESOLVED, 0));
    c.extend([
        W::LocalGet(1),
        W::LocalGet(6),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::Else,
        W::LocalGet(6),
        W::End,
        W::Call(virtual_call(MAP, "put", PUT, l)?),
        W::Drop,
        W::LocalGet(6),
    ]);
    Ok(locals)
}

// Only ClassNotFoundException is a miss. Invalid wildcard candidates are
// skipped, whereas an invalid explicit import is an ELException.
fn candidate<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([W::LocalGet(2), W::I32Const(0)]);
    processor::emit_context_loader(class, l, c)?;
    c.extend([
        W::Call(l.for_name_without_initialization()),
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
        W::LocalSet(4),
        W::End,
        W::LocalGet(4),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Call(virtual_call(Builtin::Class, "getModifiers", "()I", l)?),
        W::I32Const(0x601),
        W::I32And,
        W::I32Const(1),
        W::I32Ne,
    ]);
    if l.classes.target_release() >= 9 {
        let module = Builtin::Language(crate::wasm::bytecode::language::Class::Module);
        c.extend([
            W::LocalGet(4),
            W::Call(virtual_call(
                Builtin::Class,
                "getModule",
                "()Ljava/lang/Module;",
                l,
            )?),
            W::LocalGet(4),
            W::Call(virtual_call(
                Builtin::Class,
                "getPackageName",
                "()Ljava/lang/String;",
                l,
            )?),
            W::Call(virtual_call(
                module,
                "isExported",
                "(Ljava/lang/String;)Z",
                l,
            )?),
            W::I32Eqz,
            W::I32Or,
        ]);
    }
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::RefIsNull,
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
    c.extend([W::End, W::RefNull(NULL_REF), W::LocalSet(4), W::End, W::End]);
    Ok(())
}
