//! Factories for unbound MethodParameters entries.
use super::*;
use crate::wasm::bytecode::{Code, documents::throw};
use W::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Entry,
    Text,
    Flags,
}

impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Flags => STATIC | crate::java::classfile::VARARGS,
            _ => STATIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        nonnull(0, l, c);
        let mut locals = vec![];
        if matches!(self, Self::Flags) {
            flags(1, "METHOD_PARAMETER", id, l, c)?;
            locals.extend([ValType::I32, ValType::I32, PAYLOAD]);
        } else {
            c.push(LocalGet(1));
        }
        if matches!(self, Self::Entry) {
            c.push(LocalGet(0));
        } else {
            let opt = Builtin::Http(http::Class::Optional);
            c.extend([
                LocalGet(0),
                Call(virtual_call(opt, "isPresent", "()Z", l)?),
                If(BlockType::Result(PAYLOAD)),
                LocalGet(0),
                Call(virtual_call(opt, "get", "()Ljava/lang/Object;", l)?),
            ]);
            c.extend(unbound_utf8(l));
            c.extend([
                Else,
                RefNull(NULL_REF),
                End,
            ]);
            optional(id, l, c)?;
        }
        c.push(StructNew(l.builtin_instance(ParsedParameter.builtin())));
        Ok(locals)
    }
}

// The three locals following the array parameter hold mask, index and flag.
pub(super) fn flags<R: Read + Seek>(
    slot: u32,
    location: &'static str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    nonnull(slot, l, c);
    let flag = access_flag(access_flags::Class::Flag);
    let array = l.classes.load("[Ljava/lang/reflect/AccessFlag;")?;
    let mask_local = slot + 1;
    let index = slot + 2;
    let flag_local = slot + 3;

    c.extend([
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(index),
        LocalGet(slot),
        cast(array),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(slot),
        cast(array),
        LocalGet(index),
        ArrayGet(array),
        LocalSet(flag_local),
    ]);
    nonnull(flag_local, l, c);
    c.extend([
        LocalGet(flag_local),
        Call(virtual_call(flag, "locations", SET, l)?),
    ]);
    elements::flag_location(location, id, l, c)?;
    c.extend([
        Call(virtual_call(
            Builtin::Collections(Collection::Set),
            "contains",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        I32Eqz,
        If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([
        End,
        LocalGet(mask_local),
        LocalGet(flag_local),
        Call(virtual_call(flag, "mask", "()I", l)?),
        I32Or,
        LocalSet(mask_local),
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
        Br(0),
        End,
        End,
        LocalGet(mask_local),
    ]);
    Ok(())
}
