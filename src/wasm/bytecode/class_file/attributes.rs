//! Class-name, exception and source attributes. Bound views populate their
//! cache on first access. Factories populate it directly with an immutable value.
use super::*;
use crate::wasm::bytecode::memberentry;
use W::*;
use crate::wasm::bytecode::Code;
pub(super) fn cached_kind(k: Kind) -> bool {
    matches!(
        k,
        Kind::InnerClasses
            | Kind::Unknown
            | Kind::ConstantValue
            | Kind::NestHost
            | Kind::NestMembers
            | Kind::PermittedSubclasses
            | Kind::Exceptions
            | Kind::ModuleMainClass
            | Kind::Signature
            | Kind::SourceFile
    )
}
#[derive(Clone, Copy)]
pub(crate) enum Op {
    Marker,
    Text,
    Signature,
    TypeSignature,
    Entry,
    Class,
    List(bool, bool),
    Read(i32),
}
impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Read(_) | Self::TypeSignature => 0,
            Self::List(_, true) => STATIC | crate::java::classfile::VARARGS,
            _ => STATIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let signature = Builtin::MemberEntry(memberentry::Class::Signature);
        if matches!(self, Self::TypeSignature) {
            c.extend([
                LocalGet(0),
                Call(virtual_call(owner.builtin(), "signature", UTF8, l)?),
                Call(virtual_call(Utf8Entry.builtin(), "stringValue", TEXT, l)?),
                Call(static_call(
                    id,
                    signature,
                    "parseFrom",
                    "(Ljava/lang/String;)Ljava/lang/classfile/Signature;",
                    l,
                )?),
            ]);
            return Ok(vec![]);
        }
        if let Self::Read(tag) = self {
            let Bound(k) = owner else { unreachable!() };
            let list = matches!(
                k,
                Kind::NestMembers | Kind::PermittedSubclasses | Kind::Exceptions
            );
            cached(id, 4, c, |c| {
                if list {
                    return class_list(Some(tag), false, false, id, l, c);
                }
                field(id, 1, 0, c);
                c.push(RefAsNonNull);
                if matches!(k, Kind::SourceFile | Kind::Signature) {
                    field(id, 2, 0, c);
                    c.push(I32Const(tag));
                    field(id, 3, 0, c);
                } else {
                    c.extend([I32Const(tag), I32Const(abi::NAME), I32Const(0)]);
                }
                chars(l, c)?;
                c.push(Call(l.import(Import::ClassFileText)));
                if matches!(k, Kind::SourceFile | Kind::Signature) {
                    utf8_entry(l, c);
                } else {
                    class_entry(l, c);
                }
                Ok(())
            })?;
            return Ok(if list { list_locals() } else { vec![PAYLOAD] });
        }
        let AttributeType(kind) = owner else {
            unreachable!()
        };
        if !matches!(self, Self::Marker) {
            nonnull(0, l, c);
        }
        c.extend([
            Call(word(kind.name(), l)),
            StructNew(l.builtin_instance(ParsedUtf8.builtin())),
            RefNull(HeapType::EXTERN),
            I32Const(0),
            I32Const(0),
        ]);
        let mut locals = vec![];
        match self {
            Self::Marker => {}
            Self::TypeSignature => unreachable!(),
            Self::Signature => c.extend([
                LocalGet(0),
                Call(virtual_call(signature, "signatureString", TEXT, l)?),
                StructNew(l.builtin_instance(ParsedUtf8.builtin())),
            ]),
            Self::Text => c.extend([
                LocalGet(0),
                StructNew(l.builtin_instance(ParsedUtf8.builtin())),
            ]),
            Self::Entry => c.push(LocalGet(0)),
            Self::Class => memberentry::class_entry(0, l, c)?,
            Self::List(symbols, array) => {
                class_list(None, symbols, array, id, l, c)?;
                locals = list_locals();
            }
            Self::Read(_) => unreachable!(),
        }
        c.push(StructNew(l.builtin_instance(Bound(kind).builtin())));
        Ok(locals)
    }
}
// Local 1 belongs to the bound-value cache or the factory's source array.
pub(super) fn list_locals() -> Vec<ValType> {
    vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, PAYLOAD]
}
pub(super) fn class_list<R: Read + Seek>(
    tag: Option<i32>,
    symbols: bool,
    array: bool,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    let list = Builtin::Collections(Collection::List);
    let source = if array {
        Some(l.classes.load(if symbols {
            "[Ljava/lang/constant/ClassDesc;"
        } else {
            "[Ljava/lang/classfile/constantpool/ClassEntry;"
        })?)
    } else {
        None
    };
    collections::snapshot_list(l, c, |l, c| {
        if let Some(t) = tag {
            field(id, 1, 0, c);
            c.extend([RefAsNonNull, I32Const(t), I32Const(abi::COUNT)]);
            field(id, 3, 0, c);
            c.push(Call(l.import(Import::ClassFileNumber)));
        } else if let Some(src) = source {
            c.extend([LocalGet(0), cast(src), ArrayLen]);
        } else {
            c.extend([LocalGet(0), Call(virtual_call(list, "size", "()I", l)?)]);
        }
        c.extend([
            LocalTee(4),
            ArrayNewDefault(objects),
            LocalSet(2),
            Block(BlockType::Empty),
            Loop(BlockType::Empty),
            LocalGet(3),
            LocalGet(4),
            I32GeU,
            BrIf(1),
            LocalGet(2),
            cast(objects),
            LocalGet(3),
        ]);
        if let Some(t) = tag {
            field(id, 1, 0, c);
            c.extend([RefAsNonNull, I32Const(t)]);
            field(id, 3, 0, c);
            c.push(LocalGet(3));
            chars(l, c)?;
            c.push(Call(l.import(Import::ClassFileText)));
            class_entry(l, c);
        } else {
            if let Some(src) = source {
                c.extend([LocalGet(0), cast(src), LocalGet(3), ArrayGet(src)]);
            } else {
                c.extend([
                    LocalGet(0),
                    LocalGet(3),
                    Call(virtual_call(list, "get", "(I)Ljava/lang/Object;", l)?),
                ]);
            }
            c.push(LocalSet(5));
            if symbols {
                memberentry::class_entry(5, l, c)?;
            } else {
                nonnull(5, l, c);
                c.push(LocalGet(5));
            }
        }
        c.extend([
            ArraySet(objects),
            LocalGet(3),
            I32Const(1),
            I32Add,
            LocalSet(3),
            Br(0),
            End,
            End,
            LocalGet(2),
            cast(objects),
        ]);
        Ok(())
    })
}
