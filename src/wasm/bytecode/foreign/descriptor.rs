//! Immutable foreign signatures. The descriptor describes Java carriers;
//! creating one does not bind a native symbol.
use super::*;
use crate::java::classfile::VARARGS;
use crate::wasm::bytecode::{concat::word, exceptions::throw_new_with_message};
use wasm_encoder::HeapType;
const RETURN: u32 = 0;
const ARGUMENTS: u32 = 1;
const LIST: Builtin = Builtin::Collections(super::super::collections::Class::List);
const INSERT: &str = "(I[Ljava/lang/foreign/MemoryLayout;)Ljava/lang/foreign/FunctionDescriptor;";
const APPEND: &str = "([Ljava/lang/foreign/MemoryLayout;)Ljava/lang/foreign/FunctionDescriptor;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract(bool),
    Factory(bool),
    Return,
    Arguments,
    Append,
    Insert,
    Change(bool),
    MethodType,
    Object(&'static str),
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Descriptor, "of", "(Ljava/lang/foreign/MemoryLayout;[Ljava/lang/foreign/MemoryLayout;)Ljava/lang/foreign/FunctionDescriptor;") => Self::Factory(true),
        (Descriptor, "ofVoid", APPEND) => Self::Factory(false),
        (Descriptor | DescriptorImpl, "returnLayout", "()Ljava/util/Optional;") => Self::declared(class, Self::Return),
        (Descriptor | DescriptorImpl, "argumentLayouts", "()Ljava/util/List;") => Self::declared(class, Self::Arguments),
        (Descriptor | DescriptorImpl, "appendArgumentLayouts", APPEND) => Self::declared(class, Self::Append),
        (Descriptor | DescriptorImpl, "insertArgumentLayouts", INSERT) => Self::declared(class, Self::Insert),
        (Descriptor | DescriptorImpl, "changeReturnLayout", "(Ljava/lang/foreign/MemoryLayout;)Ljava/lang/foreign/FunctionDescriptor;") => Self::declared(class, Self::Change(true)),
        (Descriptor | DescriptorImpl, "dropReturnLayout", "()Ljava/lang/foreign/FunctionDescriptor;") => Self::declared(class, Self::Change(false)),
        (Descriptor | DescriptorImpl, "toMethodType", "()Ljava/lang/invoke/MethodType;") => Self::declared(class, Self::MethodType),
        (DescriptorImpl, "equals", "(Ljava/lang/Object;)Z") => Self::Object("equals"),
        (DescriptorImpl, "hashCode", "()I") => Self::Object("hashCode"),
        (DescriptorImpl, "toString", "()Ljava/lang/String;") => Self::Object("toString"),
    }
    fn declared(class: Class, op: Self) -> Self {
        if class == Descriptor {
            Self::Abstract(matches!(op, Self::Append | Self::Insert))
        } else {
            op
        }
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract(varargs) => ABSTRACT | if varargs { VARARGS } else { 0 },
                Self::Factory(_) => STATIC | VARARGS,
                Self::Append | Self::Insert => VARARGS,
                _ => 0,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![];
        match self {
            Self::Abstract(_) => c.push(W::Unreachable),
            Self::Return => {
                field(class, RETURN, 0, c);
                c.push(W::Call(static_call(
                    class,
                    Builtin::Http(super::super::http::Class::Optional),
                    "ofNullable",
                    "(Ljava/lang/Object;)Ljava/util/Optional;",
                    l,
                )?));
            }
            Self::Arguments => field(class, ARGUMENTS, 0, c),
            Self::MethodType => return super::descriptor_type::emit(class, l, c),
            Self::Object(method) => return super::descriptor_text::emit(class, method, l, c),
            Self::Change(has_result) => {
                if has_result {
                    nonnull(1, l, c);
                    locals.push(PAYLOAD);
                    check_layout(1, 2, true, l, c)?;
                    c.push(W::LocalGet(1));
                } else {
                    c.push(W::RefNull(NULL_REF));
                }
                field(class, ARGUMENTS, 0, c);
                c.push(W::StructNew(class));
            }
            Self::Append => {
                c.push(W::LocalGet(0));
                field(class, ARGUMENTS, 0, c);
                c.extend([
                    W::Call(virtual_call(LIST, "size", "()I", l)?),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Foreign(Descriptor),
                        "insertArgumentLayouts",
                        INSERT,
                        l,
                    )?),
                ]);
            }
            Self::Factory(has_result) => {
                let args = u32::from(has_result);
                if has_result {
                    nonnull(0, l, c);
                }
                c.push(W::LocalGet(args));
                return finish(class, has_result.then_some(0), args + 1, l, c);
            }
            Self::Insert => return insert(class, l, c),
        }
        Ok(locals)
    }
}

// The source array is on the stack. List.of takes a snapshot and checks all
// nulls before the first padding error, including padding in the result.
fn finish<R: Read + Seek>(
    class: u32,
    result: Option<u32>,
    base: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let list = base;
    let cursor = base + 1;
    let layout = base + 2;
    let message = base + 3;
    c.extend([
        W::Call(static_call(
            class,
            LIST,
            "of",
            "([Ljava/lang/Object;)Ljava/util/List;",
            l,
        )?),
        W::LocalSet(list),
    ]);
    if let Some(local) = result {
        check_layout(local, message, true, l, c)?;
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::LocalGet(list),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(list),
        W::LocalGet(cursor),
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        W::LocalSet(layout),
    ]);
    check_layout(layout, message, false, l, c)?;
    c.extend([
        W::LocalGet(cursor),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(cursor),
        W::Br(0),
        W::End,
        W::End,
        result.map_or(W::RefNull(NULL_REF), W::LocalGet),
        W::LocalGet(list),
        W::StructNew(l.builtin_instance(Builtin::Foreign(DescriptorImpl))),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}

fn check_layout<R: Read + Seek>(
    local: u32,
    message: u32,
    result: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let prefix = if result {
        "Unsupported padding layout return in function descriptor: "
    } else {
        "Unsupported padding layout argument in function descriptor: "
    };
    c.extend([
        W::LocalGet(local),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::Foreign(PaddingImpl)),
        )),
        W::If(BlockType::Empty),
        W::Call(word(prefix, l)),
        W::LocalGet(local),
        W::Call(virtual_call(
            Builtin::Foreign(Layout),
            "toString",
            "()Ljava/lang/String;",
            l,
        )?),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(message),
    ]);
    throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::LocalGet(message),
        c,
    );
    c.push(W::End);
    Ok(())
}

fn insert<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PREVIOUS: u32 = 3;
    const LENGTH: u32 = 4;
    const ADDED: u32 = 5;
    const MERGED: u32 = 6;
    const RESULT: u32 = 7;
    let object_array = l.classes.load("[Ljava/lang/Object;")?;
    let array = l
        .classes
        .reference_array()
        .expect("reference array storage");
    field(class, ARGUMENTS, 0, c);
    c.extend([
        W::LocalTee(PREVIOUS),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::LocalTee(LENGTH),
        W::LocalGet(1),
        W::I32LtU,
    ]);
    c.extend([
        W::If(BlockType::Empty),
        W::Call(word("Index out of bounds: ", l)),
        W::LocalGet(1),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(MERGED),
    ]);
    throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::LocalGet(MERGED),
        c,
    );
    c.push(W::End);
    nonnull(2, l, c);
    c.extend([
        W::LocalGet(PREVIOUS),
        W::Call(virtual_call(LIST, "toArray", "()[Ljava/lang/Object;", l)?),
        W::LocalSet(PREVIOUS),
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::LocalTee(ADDED),
        W::LocalGet(LENGTH),
        W::I32Add,
        W::ArrayNewDefault(object_array),
        W::LocalSet(MERGED),
    ]);
    // Prefix, inserted layouts, then suffix. The caller's varargs may be
    // a covariant subtype array and must never be used as the destination.
    let copy = || W::ArrayCopy {
        array_type_index_dst: array,
        array_type_index_src: array,
    };
    c.extend([
        W::LocalGet(MERGED),
        cast(array),
        W::I32Const(0),
        W::LocalGet(PREVIOUS),
        cast(array),
        W::I32Const(0),
        W::LocalGet(1),
        copy(),
        W::LocalGet(MERGED),
        cast(array),
        W::LocalGet(1),
        W::LocalGet(2),
        cast(array),
        W::I32Const(0),
        W::LocalGet(ADDED),
        copy(),
        W::LocalGet(MERGED),
        cast(array),
        W::LocalGet(1),
        W::LocalGet(ADDED),
        W::I32Add,
        W::LocalGet(PREVIOUS),
        cast(array),
        W::LocalGet(1),
        W::LocalGet(LENGTH),
        W::LocalGet(1),
        W::I32Sub,
        copy(),
    ]);
    field(class, RETURN, 0, c);
    c.extend([W::LocalSet(RESULT), W::LocalGet(MERGED)]);
    let mut locals = vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD, PAYLOAD];
    locals.extend(finish(class, Some(RESULT), RESULT + 1, l, c)?);
    Ok(locals)
}
