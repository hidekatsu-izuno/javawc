//! Custom attributes are application objects. Decode on the first attributes()
//! traversal, inside the same cache as standard and unknown attributes.
use super::*;
use crate::wasm::bytecode::{Code, documents::throw};
use W::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Init,
    Mapper,
    Name,
    Text,
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => c.extend([
                LocalGet(0),
                cast(id),
                LocalGet(1),
                StructSet {
                    struct_type_index: id,
                    field_index: 0,
                },
            ]),
            Self::Mapper => field(id, 0, 0, c),
            Self::Name | Self::Text => {
                field(id, 0, 0, c);
                exceptions::check_nonnull(c, 1, l.exception(Builtin::NullPointerException));
                c.push(Call(virtual_call(
                    AttributeMapper.builtin(),
                    "name",
                    TEXT,
                    l,
                )?));
                if matches!(self, Self::Name) {
                    c.extend(unbound_utf8(l));
                } else {
                    c.extend([
                        LocalSet(1),
                        Call(word("CustomAttribute[name=", l)),
                        LocalGet(1),
                        Call(word("]", l)),
                        Call(l.concatenate_strings(3)),
                    ]);
                }
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}

// Branch out of the caller's attribute selection block when a mapper
// claims this name. A null mapping leaves the raw unknown attribute intact.
pub(super) fn decode<R: Read + Seek>(
    owner: W<'static>,
    pool: u32,
    name: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Code,
    offset: impl FnOnce(&mut Code),
) -> Result<()> {
    let function = Builtin::by_name("java/util/function/Function").expect("Function");
    c.extend([
        LocalGet(pool),
        Call(virtual_call(
            ParsedPool.builtin(),
            "customAttributes",
            "()Ljava/util/function/Function;",
            l,
        )?),
        LocalGet(name),
        Call(virtual_call(
            function,
            "apply",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        LocalTee(tmp),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(tmp),
    ]);
    let mapper = l.classes.load_builtin(AttributeMapper.builtin());
    l.type_test(mapper, c);
    c.extend([I32Eqz, If(BlockType::Empty)]);
    throw(Builtin::ClassCastException, l, c);
    c.extend([End, LocalGet(tmp), owner, LocalGet(pool)]);
    offset(c);
    let read = virtual_call(
        AttributeMapper.builtin(),
        "readAttribute",
        "(Ljava/lang/classfile/AttributedElement;Ljava/lang/classfile/ClassReader;I)Ljava/lang/classfile/Attribute;",
        l,
    )?;
    c.extend([Call(l.import(Import::ClassFileNumber)), Call(read)]);
    exceptions::check_nonnull(c, tmp, l.exception(Builtin::NullPointerException));
    c.extend([Br(1), End]);
    Ok(())
}
