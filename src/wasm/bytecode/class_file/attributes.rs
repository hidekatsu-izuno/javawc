//! Class-name, exception and source attributes. Bound views populate their
//! cache on first access. Factories populate it directly with an immutable value.
use super::*;
use crate::wasm::bytecode::Code;
use crate::wasm::bytecode::memberentry;
use W::*;
// The declaring class owns the lazy constant pool. A Record passes it on
// to component annotations and type annotations also keep the Code owner.
pub(super) fn has_class_model(k: Kind) -> bool {
    matches!(
        k,
        Kind::Record
            | Kind::ConstantValue
            | Kind::AnnotationDefault
            | Kind::RuntimeVisibleAnnotations
            | Kind::RuntimeInvisibleAnnotations
            | Kind::RuntimeVisibleParameterAnnotations
            | Kind::RuntimeInvisibleParameterAnnotations
            | Kind::RuntimeVisibleTypeAnnotations
            | Kind::RuntimeInvisibleTypeAnnotations
    )
}
pub(super) fn cached_kind(k: Kind) -> bool {
    matches!(
        k,
        Kind::SourceDebugExtension
            | Kind::RuntimeVisibleAnnotations
            | Kind::RuntimeInvisibleAnnotations
            | Kind::RuntimeVisibleParameterAnnotations
            | Kind::RuntimeInvisibleParameterAnnotations
            | Kind::AnnotationDefault
            | Kind::MethodParameters
            | Kind::CharacterRangeTable
            | Kind::LineNumberTable
            | Kind::LocalVariableTable
            | Kind::LocalVariableTypeTable
            | Kind::InnerClasses
            | Kind::Record
            | Kind::Unknown
            | Kind::ConstantValue
            | Kind::NestHost
            | Kind::NestMembers
            | Kind::PermittedSubclasses
            | Kind::Exceptions
            | Kind::ModuleTarget
            | Kind::ModulePackages
            | Kind::ModuleMainClass
            | Kind::Signature
            | Kind::SourceID
            | Kind::CompilationID
            | Kind::SourceFile
    )
}
#[derive(Clone, Copy)]
pub(crate) enum Op {
    Table(bool),
    Contents,
    ParameterLists,
    Component(bool, bool),
    Resolution,
    Hashes(bool, bool),
    Marker,
    Text,
    Signature,
    TypeSignature,
    Declaration(bool, bool),
    Entry,
    Class,
    List(bool, bool),
    Read(i32),
}
impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Contents | Self::Read(_) | Self::TypeSignature | Self::Declaration(_, false) => 0,
            Self::Hashes(_, true)
            | Self::Table(true)
            | Self::Component(_, true)
            | Self::List(_, true) => STATIC | crate::java::classfile::VARARGS,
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
        let (signature, parse) = match self {
            Self::Declaration(true, _) => (
                memberentry::Class::MethodSignature,
                "(Ljava/lang/String;)Ljava/lang/classfile/MethodSignature;",
            ),
            Self::Declaration(false, _) => (
                memberentry::Class::ClassSignature,
                "(Ljava/lang/String;)Ljava/lang/classfile/ClassSignature;",
            ),
            _ => (
                memberentry::Class::Signature,
                "(Ljava/lang/String;)Ljava/lang/classfile/Signature;",
            ),
        };
        let signature = Builtin::MemberEntry(signature);
        if matches!(self, Self::TypeSignature | Self::Declaration(_, false)) {
            c.extend([
                LocalGet(0),
                Call(virtual_call(owner.builtin(), "signature", UTF8, l)?),
                Call(virtual_call(Utf8Entry.builtin(), "stringValue", TEXT, l)?),
                Call(static_call(id, signature, "parseFrom", parse, l)?),
            ]);
            return Ok(vec![]);
        }
        if matches!(self, Self::Contents) {
            // The factory retains its byte array. Parsed attributes return fresh bytes.
            field(id, 1, 0, c);
            c.extend([RefIsNull, If(BlockType::Result(PAYLOAD))]);
            field(id, 4, 0, c);
            c.push(Else);
            field(id, 1, 0, c);
            c.extend([RefAsNonNull, I32Const(abi::ATTRIBUTE_BYTES)]);
            field(id, 2, 0, c);
            field(id, 3, 0, c);
            c.extend([I32Const(16), I32Shl]);
            field(id, 5, 0, c);
            c.extend([
                I32Or,
                I32Const(0),
                ArrayNewDefault(l.classes.load("[B")?),
                Call(l.import(Import::ClassFileText)),
                RefAsNonNull,
                End,
            ]);
            return Ok(vec![]);
        }
        if let Self::Read(tag) = self {
            cached(id, 4, c, |c| class_list(Some(tag), false, false, id, l, c))?;
            return Ok(list_locals());
        }
        if let Self::Component(symbol, array) = self {
            for slot in 0..3 {
                nonnull(slot, l, c);
            }
            for slot in 0..2 {
                c.push(LocalGet(slot));
                if symbol {
                    if slot == 1 {
                        c.push(Call(virtual_call(
                            ClassDesc.builtin(),
                            "descriptorString",
                            TEXT,
                            l,
                        )?));
                    }
                    c.extend(unbound_utf8(l));
                }
            }
            immutable_list(id, 2, array, l, c)?;
            c.push(StructNew(l.builtin_instance(UnboundComponent.builtin())));
            return Ok(vec![]);
        }
        let AttributeType(kind) = owner else {
            unreachable!()
        };
        if !matches!(self, Self::Marker | Self::Resolution) {
            nonnull(0, l, c);
        }
        c.push(Call(word(kind.name(), l)));
        c.extend(unbound_utf8(l));
        c.extend([
            RefNull(HeapType::EXTERN),
            I32Const(0),
            I32Const(0),
        ]);
        let mut locals = vec![];
        match self {
            Self::Component(_, _) => unreachable!(),
            Self::ParameterLists => {
                // Snapshot both the parameter order and each annotation list.
                let list = Builtin::Collections(Collection::List);
                let objects = l.classes.load("[Ljava/lang/Object;")?;
                locals.extend([PAYLOAD, ValType::I32, ValType::I32, PAYLOAD]);
                collections::snapshot_list(l, c, |l, c| {
                    c.extend([
                        LocalGet(0),
                        Call(virtual_call(list, "size", "()I", l)?),
                        LocalTee(2),
                        ArrayNewDefault(objects),
                        LocalSet(1),
                    ]);
                    code::start(3, 2, c);
                    c.extend([
                        LocalGet(1),
                        cast(objects),
                        LocalGet(3),
                        LocalGet(0),
                        LocalGet(3),
                        Call(virtual_call(list, "get", "(I)Ljava/lang/Object;", l)?),
                        LocalSet(4),
                    ]);
                    nonnull(4, l, c);
                    immutable_list(id, 4, false, l, c)?;
                    c.push(ArraySet(objects));
                    code::end(3, c);
                    c.extend([LocalGet(1), cast(objects)]);
                    Ok(())
                })?;
            }
            Self::Table(array) => immutable_list(id, 0, array, l, c)?,
            Self::Resolution => c.push(LocalGet(0)),
            Self::Hashes(text, array) => {
                nonnull(1, l, c);
                c.push(LocalGet(0));
                if text {
                    c.extend(unbound_utf8(l));
                }
                immutable_list(id, 1, array, l, c)?;
            }
            Self::Marker => {}
            Self::TypeSignature => unreachable!(),
            Self::Signature | Self::Declaration(_, _) => {
                c.push(LocalGet(0));
                c.push(Call(virtual_call(signature, "signatureString", TEXT, l)?));
                c.extend(unbound_utf8(l));
            }
            Self::Text => {
                c.push(LocalGet(0));
                c.extend(unbound_utf8(l));
            }
            Self::Entry => c.push(LocalGet(0)),
            Self::Class => memberentry::class_entry(0, l, c)?,
            Self::List(symbols, array) => {
                class_list(None, symbols, array, id, l, c)?;
                locals = list_locals();
            }
            Self::Read(_) | Self::Contents => unreachable!(),
        }
        if matches!(
            kind,
            Kind::RuntimeVisibleTypeAnnotations | Kind::RuntimeInvisibleTypeAnnotations
        ) {
            c.push(RefNull(NULL_REF));
        }
        if has_class_model(kind) {
            c.push(RefNull(NULL_REF));
        }
        if matches!(kind, Kind::SourceDebugExtension | Kind::RuntimeVisibleTypeAnnotations | Kind::RuntimeInvisibleTypeAnnotations) {
            c.push(I32Const(0));
        }
        c.push(StructNew(l.builtin_instance(Bound(kind).builtin())));
        Ok(locals)
    }
}
// Bound attribute names are entries in the declaring class's pool.
// Factory attributes already hold their data in the value cache.
pub(super) fn bound_pool<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    field(id, 0, 0, c);
    c.push(Call(virtual_call(
        PoolEntry.builtin(),
        "constantPool",
        "()Ljava/lang/classfile/constantpool/ConstantPool;",
        l,
    )?));
    Ok(())
}

// Consume a classfile index, with zero representing an absent optional entry.
pub(super) fn optional_entry<R: Read + Seek>(
    id: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([LocalTee(temp), If(BlockType::Result(PAYLOAD))]);
    bound_pool(id, l, c)?;
    c.extend([
        LocalGet(temp),
        Call(virtual_call(
            ParsedPool.builtin(),
            "entryByIndex",
            "(I)Ljava/lang/classfile/constantpool/PoolEntry;",
            l,
        )?),
        Else,
        RefNull(NULL_REF),
        End,
    ]);
    optional(id, l, c)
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
            bound_pool(id, l, c)?;
            c.push(LocalSet(5));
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
            c.push(LocalGet(5));
            field(id, 1, 0, c);
            c.extend([RefAsNonNull, I32Const(abi::CLASS_LIST_ENTRY), I32Const(t)]);
            field(id, 3, 0, c);
            c.extend([
                I32Const(16), I32Shl, LocalGet(3), I32Or,
                Call(l.import(Import::ClassFileNumber)),
                Call(virtual_call(
                    ParsedPool.builtin(),
                    "entryByIndex",
                    "(I)Ljava/lang/classfile/constantpool/PoolEntry;",
                    l,
                )?),
            ]);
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

// Both overloads take snapshots and reject null elements.
pub(super) fn immutable_list<R: Read + Seek>(
    id: u32,
    slot: u32,
    array: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let (name, descriptor) = if array {
        ("of", "([Ljava/lang/Object;)Ljava/util/List;")
    } else {
        ("copyOf", "(Ljava/util/Collection;)Ljava/util/List;")
    };
    c.extend([
        LocalGet(slot),
        Call(static_call(
            id,
            Builtin::Collections(Collection::List),
            name,
            descriptor,
            l,
        )?),
    ]);
    Ok(())
}
