//! InnerClasses and EnclosingMethod factories and lazy method references.
use super::*;
use crate::wasm::bytecode::{Code, memberentry};
use W::*;
const OPT: Builtin = Builtin::Http(http::Class::Optional);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Method,
    Name,
    Type,
    Symbol,
    Enclosing(bool),
    Inner,
    InnerSymbol,
    Flags,
}

fn present<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(slot),
        Call(virtual_call(OPT, "isPresent", "()Z", l)?),
    ]);
    Ok(())
}
fn get<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(slot),
        Call(virtual_call(OPT, "get", "()Ljava/lang/Object;", l)?),
    ]);
    Ok(())
}

fn pair<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) {
    c.extend(memberentry::detached(memberentry::Class::ParsedNameAndTypeEntry, l));
}

impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Flags => STATIC | crate::java::classfile::VARARGS,
            Self::Inner | Self::InnerSymbol | Self::Enclosing(_) => STATIC,
            _ => 0,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let owner = Bound(Kind::EnclosingMethod).builtin();
        match self {
            Self::Method => {
                cached(id, 5, c, |c| {
                    field(id, 1, 0, c);
                    c.extend([
                        RefAsNonNull,
                        I32Const(abi::ENCLOSING),
                        I32Const(abi::POOL_INDEX),
                        I32Const(0),
                        Call(l.import(Import::ClassFileNumber)),
                    ]);
                    attributes::optional_entry(id, 2, l, c)
                })?;
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::Name | Self::Type | Self::Symbol => {
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(owner, "enclosingMethod", OPTIONAL, l)?),
                    LocalSet(1),
                ]);
                present(1, l, c)?;
                c.push(If(BlockType::Result(PAYLOAD)));
                get(1, l, c)?;
                let method = if matches!(self, Self::Name) {
                    "name"
                } else {
                    "type"
                };
                c.push(Call(virtual_call(
                    Builtin::MemberEntry(memberentry::Class::NameAndTypeEntry),
                    method,
                    UTF8,
                    l,
                )?));
                if matches!(self, Self::Symbol) {
                    c.extend([
                        Call(virtual_call(Utf8Entry.builtin(), "stringValue", TEXT, l)?),
                        Call(static_call(
                            id,
                            MethodTypeDesc.builtin(),
                            "ofDescriptor",
                            "(Ljava/lang/String;)Ljava/lang/constant/MethodTypeDesc;",
                            l,
                        )?),
                    ]);
                }
                c.extend([Else, RefNull(NULL_REF), End]);
                optional(id, l, c)?;
                return Ok(vec![PAYLOAD]);
            }
            Self::Enclosing(symbol) => {
                nonnull(0, l, c);
                nonnull(1, l, c);
                c.push(Call(word("EnclosingMethod", l)));
                c.extend(unbound_utf8(l));
                c.extend([
                    RefNull(HeapType::EXTERN),
                    I32Const(0),
                    I32Const(0),
                ]);
                if symbol {
                    memberentry::class_entry(0, l, c)?;
                    present(1, l, c)?;
                    c.push(If(BlockType::Result(ValType::I32)));
                    nonnull(2, l, c);
                    present(2, l, c)?;
                    c.extend([Else, I32Const(0), End, If(BlockType::Result(PAYLOAD))]);
                    get(1, l, c)?;
                    c.extend(unbound_utf8(l));
                    get(2, l, c)?;
                    c.extend([
                        Call(virtual_call(
                            MethodTypeDesc.builtin(),
                            "descriptorString",
                            TEXT,
                            l,
                        )?),
                    ]);
                    c.extend(unbound_utf8(l));
                    pair(l, c);
                    c.extend([Else, RefNull(NULL_REF), End]);
                    optional(id, l, c)?;
                } else {
                    c.extend([LocalGet(0), LocalGet(1)]);
                }
                c.push(StructNew(l.builtin_instance(owner)));
            }
            Self::Inner | Self::InnerSymbol | Self::Flags => {
                let mut locals = vec![];
                if matches!(self, Self::Flags) {
                    parameters::flags(3, "INNER_CLASS", id, l, c)?;
                    locals.extend([ValType::I32, ValType::I32, PAYLOAD]);
                } else {
                    c.push(LocalGet(3));
                }
                for slot in 0..3 {
                    nonnull(slot, l, c);
                }
                if matches!(self, Self::Inner) {
                    c.extend([LocalGet(0), LocalGet(1), LocalGet(2)]);
                } else {
                    memberentry::class_entry(0, l, c)?;
                    let tmp = 4 + locals.len() as u32;
                    locals.push(PAYLOAD);
                    for slot in [1, 2] {
                        present(slot, l, c)?;
                        c.push(If(BlockType::Result(PAYLOAD)));
                        get(slot, l, c)?;
                        if slot == 1 {
                            c.push(LocalSet(tmp));
                            memberentry::class_entry(tmp, l, c)?;
                        } else {
                            c.extend(unbound_utf8(l));
                        }
                        c.extend([Else, RefNull(NULL_REF), End]);
                        optional(id, l, c)?;
                    }
                }
                c.push(StructNew(l.builtin_instance(ParsedInner.builtin())));
                return Ok(locals);
            }
        }
        Ok(vec![])
    }
}
