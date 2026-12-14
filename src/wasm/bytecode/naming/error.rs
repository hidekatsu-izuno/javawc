//! NamingException message, cause and partial-resolution fields.

use wasm_encoder::BlockType;

use crate::wasm::bytecode::{
    concat::word,
    exceptions::{self, TAG},
    link::NULL_REF,
};

use super::*;

const EXCEPTION: Builtin = Builtin::Naming(NamingException);
const NAMING_NAME: Builtin = Builtin::Naming(Name);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Construct(bool),
    SetName(u32),
    SetObject,
    AppendName(bool),
    SetRootCause,
    Cause,
    InitCause,
    Explanation,
    Text(bool),
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Construct(explanation) => {
                let parent = owner.parent();
                let parent_class = linker.classes.load_builtin(parent);
                let descriptor = if explanation {
                    "(Ljava/lang/String;)V"
                } else {
                    "()V"
                };
                let constructor = linker
                    .construct(
                        class,
                        &method(parent, "<init>", descriptor),
                        parent_class,
                        class,
                    )?
                    .expect("naming exception superclass constructor");
                code.push(W::LocalGet(0));
                if explanation {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(constructor));
                Ok(Vec::new())
            }
            Self::SetName(field) => {
                store_name(class, field, linker, code)?;
                Ok(Vec::new())
            }
            Self::SetObject => {
                code.extend(set(class, RESOLVED_OBJECT, W::LocalGet(1)));
                Ok(Vec::new())
            }
            Self::AppendName(component) => append_name(class, component, linker, code),
            Self::SetRootCause => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(set(class, ROOT_CAUSE, W::LocalGet(1)));
                code.push(W::End);
                Ok(Vec::new())
            }
            Self::Cause => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(call(EXCEPTION, "getRootCause", GET_CAUSE, linker)?),
                ]);
                Ok(Vec::new())
            }
            Self::InitCause => {
                let (init, _) = linker.special_call(
                    class,
                    &method(
                        Builtin::Exception,
                        "initCause",
                        "(Ljava/lang/Throwable;)Ljava/lang/Throwable;",
                    ),
                    false,
                )?;
                let root = call(EXCEPTION, "setRootCause", SET_CAUSE, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(init),
                    W::Drop,
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(root),
                    W::LocalGet(0),
                ]);
                Ok(Vec::new())
            }
            Self::Explanation => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(call(Builtin::Throwable, "getMessage", GET_STRING, linker)?),
                ]);
                Ok(Vec::new())
            }
            Self::Text(false) if owner != NamingException => {
                extended_text(owner, class, linker, code)
            }
            Self::Text(false) => text(class, linker, code),
            Self::Text(true) => detailed(owner, class, linker, code),
        }
    }
}

fn store_name<R: Read + Seek>(
    class: u32,
    field: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let clone = call(NAMING_NAME, "clone", GET_OBJECT, linker)?;
    let name = linker.classes.load_builtin(NAMING_NAME);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(1),
        W::Call(clone),
    ]);
    linker.checked_cast(name, 1, code);
    code.extend([
        W::End,
        W::StructSet {
            struct_type_index: class,
            field_index: field,
        },
    ]);
    Ok(())
}

fn append_name<R: Read + Seek>(
    class: u32,
    component: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, REMAINING_NAME, 0));
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    if component {
        let ty = Builtin::JndiName(crate::wasm::bytecode::jndiname::Class::CompositeName);
        let id = linker.builtin_instance(ty);
        let ctor = linker
            .construct(class, &method(ty, "<init>", "()V"), id, id)?
            .expect("CompositeName constructor");
        code.extend(set(class, REMAINING_NAME, W::StructNewDefault(id)));
        code.extend(get(class, REMAINING_NAME, 0));
        code.push(W::Call(ctor));
    } else {
        store_name(class, REMAINING_NAME, linker, code)?;
        code.push(W::Return);
    }
    code.push(W::End);
    let add = if component {
        call(
            NAMING_NAME,
            "add",
            "(Ljava/lang/String;)Ljavax/naming/Name;",
            linker,
        )?
    } else {
        call(
            NAMING_NAME,
            "addAll",
            "(Ljavax/naming/Name;)Ljavax/naming/Name;",
            linker,
        )?
    };
    exceptions::open_catch(code);
    code.extend(get(class, REMAINING_NAME, 0));
    code.extend([W::LocalGet(1), W::Call(add), W::Drop, W::Return]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(2),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(call(EXCEPTION, "toString", GET_STRING, linker)?),
        W::LocalSet(2),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(2),
        code,
    );
    code.extend([W::End, W::LocalGet(2), W::Throw(TAG)]);
    Ok(vec![PAYLOAD])
}

fn text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (parent, _) = linker.special_call(
        class,
        &method(Builtin::Exception, "toString", GET_STRING),
        false,
    )?;
    let stringify = static_call(
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([W::LocalGet(0), W::Call(parent), W::LocalSet(1)]);
    code.extend(get(class, ROOT_CAUSE, 0));
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend([
        W::LocalGet(1),
        W::Call(word(" [Root exception is ", linker)),
    ]);
    code.extend(get(class, ROOT_CAUSE, 0));
    code.extend([
        W::Call(stringify),
        W::Call(word("]", linker)),
        W::Call(linker.concatenate_strings(4)),
        W::LocalSet(1),
        W::End,
    ]);
    code.extend(get(class, REMAINING_NAME, 0));
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend([W::LocalGet(1), W::Call(word("; remaining name '", linker))]);
    code.extend(get(class, REMAINING_NAME, 0));
    code.extend([
        W::Call(stringify),
        W::Call(word("'", linker)),
        W::Call(linker.concatenate_strings(4)),
        W::LocalSet(1),
        W::End,
    ]);
    code.push(W::LocalGet(1));
    Ok(vec![PAYLOAD])
}

fn extended_text<R: Read + Seek>(
    owner: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (parent, _) = l.special_call(class, &method(EXCEPTION, "toString", GET_STRING), false)?;
    c.extend([W::LocalGet(0), W::Call(parent)]);
    if owner == LinkException {
        c.push(W::Call(word("; Link Remaining Name: '", l)));
        c.extend(get(class, ROOT_CAUSE + 3, 0));
        c.extend([
            W::Call(static_call(
                Builtin::String,
                "valueOf",
                "(Ljava/lang/Object;)Ljava/lang/String;",
                l,
            )?),
            W::Call(word("'", l)),
            W::Call(l.concatenate_strings(4)),
        ]);
        return Ok(Vec::new());
    }
    let items = l
        .classes
        .load("[Ljavax/naming/directory/ModificationItem;")?;
    c.push(W::LocalSet(1));
    c.extend(get(class, ROOT_CAUSE + 1, 0));
    c.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Return,
        W::End,
        W::LocalGet(2),
        cast(items),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::ArrayIndexOutOfBoundsException),
    ));
    c.extend([
        W::End,
        W::LocalGet(2),
        cast(items),
        W::I32Const(0),
        W::ArrayGet(items),
        W::LocalSet(2),
    ]);
    crate::wasm::bytecode::documents::nonnull(2, l, c);
    c.extend([
        W::LocalGet(1),
        W::Call(word("First unexecuted modification: ", l)),
        W::LocalGet(2),
        W::Call(call(Builtin::Object, "toString", GET_STRING, l)?),
        W::Call(l.concatenate_strings(3)),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn detailed<R: Read + Seek>(
    owner: Class,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (resolved, prefix) = if owner == LinkException {
        (ROOT_CAUSE + 2, "; Link Resolved Object: ")
    } else {
        (RESOLVED_OBJECT, "; resolved object ")
    };
    let text = call(EXCEPTION, "toString", GET_STRING, linker)?;
    let stringify = static_call(
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([W::LocalGet(1), W::I32Eqz]);
    code.extend(get(class, resolved, 0));
    code.extend([
        W::RefIsNull,
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(text),
        W::Return,
        W::End,
    ]);
    code.extend([W::LocalGet(0), W::Call(text), W::Call(word(prefix, linker))]);
    code.extend(get(class, resolved, 0));
    code.extend([W::Call(stringify), W::Call(linker.concatenate_strings(3))]);
    Ok(Vec::new())
}
