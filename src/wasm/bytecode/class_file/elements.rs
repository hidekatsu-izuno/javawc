//! Ordered class-file elements and attribute views.
use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::streams;

const LIST_TYPE: Builtin = Builtin::Collections(Collection::List);
const ARRAY_LIST: Builtin = Builtin::Collections(Collection::ArrayList);

pub(super) fn interfaces(kind: Kind) -> Vec<Builtin> {
    let mut types = vec![Attribute.builtin()];
    if matches!(kind, Kind::RuntimeVisibleTypeAnnotations | Kind::RuntimeInvisibleTypeAnnotations) {
        types.push(Builtin::by_name("java/lang/classfile/CodeElement").unwrap());
    }
    let elements: &[Class] = match kind {
        Kind::Code => &[CodeModel],
        Kind::StackMapTable => {
            types.push(Builtin::by_name("java/lang/classfile/CodeElement").unwrap());
            &[]
        }
        Kind::Exceptions
        | Kind::MethodParameters
        | Kind::AnnotationDefault
        | Kind::RuntimeVisibleParameterAnnotations
        | Kind::RuntimeInvisibleParameterAnnotations => &[MethodElement],
        Kind::ConstantValue => &[FieldElement],
        Kind::BootstrapMethods | Kind::CharacterRangeTable | Kind::LineNumberTable | Kind::LocalVariableTable | Kind::LocalVariableTypeTable => &[],
        Kind::Signature
        | Kind::Deprecated
        | Kind::Synthetic
        | Kind::RuntimeVisibleAnnotations
        | Kind::RuntimeInvisibleAnnotations
        | Kind::RuntimeVisibleTypeAnnotations
        | Kind::RuntimeInvisibleTypeAnnotations
        | Kind::Unknown => &[ClassElement, MethodElement, FieldElement],
        _ => &[ClassElement],
    };
    types.extend(elements.iter().map(|c| c.builtin()));
    types
}

pub(super) fn attributes<R: Read + Seek>(
    model: Class,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let nested = model == Bound(Kind::Code);
    let state = if nested { 1 } else { STATE };
    let member_index = if nested { 3 } else { MEMBER_INDEX };
    let (slot, index) = if nested {
        (7, Index::Member)
    } else if model == ParsedClass {
        (6, Index::Zero)
    } else {
        (5, Index::Member)
    };
    let (array, pos, count, kind, name) = (2, 3, 4, 5, 6);
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let pool = 7;
    let declaring_class = |linker: &mut Linker<R>, code: &mut Vec<W<'static>>| {
        match model {
            ParsedClass => code.push(W::LocalGet(0)),
            ParsedComponent | Bound(Kind::Code) => {
                let (parent, slot, owner) = if nested {
                    (ParsedMethod, 4, MEMBER_PARENT)
                } else {
                    (Bound(Kind::Record), MEMBER_PARENT, 5)
                };
                field(class, slot, 0, code);
                let ty = linker.builtin_instance(parent.builtin());
                code.extend([cast(ty), W::StructGet { struct_type_index: ty, field_index: owner }]);
            }
            _ => field(class, MEMBER_PARENT, 0, code),
        }
    };
    let category = model.category();
    cached(class, slot, code, |code| {
        collections::snapshot_list(linker, code, |linker, code| {
            if nested {
                field(class, state, 0, code);
                code.extend([
                    W::RefAsNonNull,
                    W::I32Const(category),
                    W::I32Const(abi::ATTRIBUTE_COUNT),
                ]);
                field(class, member_index, 0, code);
                code.push(W::Call(linker.import(Import::ClassFileNumber)));
            } else {
                number(class, category, abi::ATTRIBUTE_COUNT, index, linker, code);
            }
            code.extend([
                W::LocalTee(count),
                W::ArrayNewDefault(objects),
                W::LocalSet(array),
                W::LocalGet(count),
                W::If(BlockType::Empty),
            ]);
            declaring_class(linker, code);
            code.extend([
                W::Call(virtual_call(
                    ParsedClass.builtin(),
                    "constantPool",
                    "()Ljava/lang/classfile/constantpool/ConstantPool;",
                    linker,
                )?),
                W::LocalSet(pool),
                W::End,
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(pos),
                W::LocalGet(count),
                W::I32GeU,
                W::BrIf(1),
            ]);
            let member = |code: &mut Vec<W<'static>>| {
                if model == ParsedClass {
                    code.push(W::I32Const(0))
                } else {
                    field(class, member_index, 0, code)
                }
            };
            let query = |base, code: &mut Vec<W<'static>>| {
                field(class, state, 0, code);
                code.extend([
                    W::RefAsNonNull,
                    W::I32Const(category),
                    W::I32Const(base),
                    W::LocalGet(pos),
                    W::I32Add,
                ]);
                member(code);
            };
            query(abi::ATTRIBUTE_BASE, code);
            code.extend([
                W::Call(linker.import(Import::ClassFileNumber)),
                W::LocalSet(kind),
            ]);
            let entry = virtual_call(
                ParsedPool.builtin(),
                "entryByIndex",
                "(I)Ljava/lang/classfile/constantpool/PoolEntry;",
                linker,
            )?;
            let number = linker.import(Import::ClassFileNumber);
            let reference = |base, code: &mut Vec<W<'static>>| {
                code.push(W::LocalGet(pool));
                query(base, code);
                code.extend([W::Call(number), W::Call(entry)]);
            };
            reference(abi::ATTRIBUTE_NAME_BASE, code);
            code.extend([
                W::LocalSet(name),
                W::LocalGet(array),
                cast(objects),
                W::LocalGet(pos),
                W::Block(BlockType::Result(PAYLOAD)),
            ]);
            // New host tags also remain readable by name in an older guest.
            let construct = |attr: Kind, linker: &mut Linker<R>, code: &mut Vec<W<'static>>| {
                code.push(W::LocalGet(name));
                field(class, state, 0, code);
                // Repeated debug attributes need the table position as well as
                // the enclosing method index to resolve individual rows.
                if matches!(attr, Kind::CharacterRangeTable | Kind::LineNumberTable | Kind::LocalVariableTable | Kind::LocalVariableTypeTable) {
                    code.push(W::LocalGet(pos));
                } else {
                    code.push(W::I32Const(category));
                }
                member(code);
                if attr == Kind::Code {
                    code.extend([
                        W::LocalGet(0),
                        W::RefNull(NULL_REF),
                        W::RefNull(NULL_REF),
                        W::RefNull(NULL_REF),
                        W::RefNull(NULL_REF),
                    ]);
                }
                if attr == Kind::Code {
                    query(abi::ATTRIBUTE_OFFSET_BASE, code);
                    code.push(W::Call(number));
                }
                if matches!(attr, Kind::RuntimeVisibleTypeAnnotations | Kind::RuntimeInvisibleTypeAnnotations) {
                    code.push(W::RefNull(NULL_REF));
                    code.push(if nested { W::LocalGet(0) } else { W::RefNull(NULL_REF) });
                }
                if matches!(attr, Kind::StackMapTable | Kind::BootstrapMethods) {
                    code.extend([W::RefNull(NULL_REF), W::LocalGet(0)]);
                }
                // These attributes start with a nonzero u2 constant pool index.
                // Slot 4 also holds the entry supplied by an unbound factory.
                if matches!(attr, Kind::ModuleHashes | Kind::EnclosingMethod) {
                    reference(abi::ATTRIBUTE_VALUE_BASE, code);
                    code.push(W::RefNull(NULL_REF));
                }
                if attr == Kind::ModuleResolution {
                    field(class, state, 0, code);
                    code.extend([
                        W::RefAsNonNull, W::I32Const(abi::MODULE_RESOLUTION),
                        W::I32Const(abi::FLAGS), W::I32Const(0),
                        W::Call(linker.import(Import::ClassFileNumber)),
                    ]);
                }
                if attr == Kind::Module {
                    code.extend((0..7).map(|_| W::RefNull(NULL_REF)));
                    field(class, state, 0, code);
                    code.extend([
                        W::RefAsNonNull, W::I32Const(abi::MODULE_INFO), W::I32Const(abi::FLAGS),
                        W::I32Const(0), W::Call(linker.import(Import::ClassFileNumber)),
                    ]);
                }
                if matches!(
                    attr,
                    Kind::ModuleTarget | Kind::SourceID | Kind::CompilationID
                        | Kind::NestHost | Kind::ModuleMainClass | Kind::SourceFile | Kind::Signature
                ) {
                    reference(abi::ATTRIBUTE_VALUE_BASE, code);
                } else if super::attributes::cached_kind(attr) {
                    code.push(W::RefNull(NULL_REF));
                }
                if super::attributes::has_class_model(attr) {
                    declaring_class(linker, code);
                }
                if matches!(attr, Kind::RuntimeVisibleTypeAnnotations | Kind::RuntimeInvisibleTypeAnnotations) {
                    query(abi::ATTRIBUTE_OFFSET_BASE, code);
                    code.push(W::Call(number));
                }
                if matches!(attr, Kind::Unknown | Kind::SourceDebugExtension) {
                    code.push(W::LocalGet(pos));
                }
                code.push(W::StructNew(linker.builtin_instance(Bound(attr).builtin())));
            };
            for &attr in Kind::ALL {
                if attr == Kind::Unknown {
                    continue;
                }
                code.extend([
                    W::LocalGet(kind),
                    W::I32Const(attr as i32),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                construct(attr, linker, code);
                code.extend([W::Br(1), W::End]);
            }
            // Only names not claimed by standard mappers reach the application.
            // OpenJDK 25 passes no enclosing element for record components.
            let owner = if model == ParsedComponent { W::RefNull(NULL_REF) } else { W::LocalGet(0) };
            custom::decode(owner, pool, name, 8, linker, code, |c| query(abi::ATTRIBUTE_OFFSET_BASE, c))?;
            construct(Kind::Unknown, linker, code);
            code.extend([
                W::End,
                W::ArraySet(objects),
                W::LocalGet(pos),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(pos),
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(array),
                cast(objects),
            ]);
            Ok(())
        })
    })?;
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

pub(super) fn list<R: Read + Seek>(
    model: Class,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if model == CompoundElement {
        // All supported implementations override elementList.
        code.push(W::Unreachable);
        return Ok(Vec::new());
    }
    let (list, tmp, pos) = (1, 2, 3);
    let concrete = linker.builtin_instance(ARRAY_LIST);
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: ARRAY_LIST.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            concrete,
            concrete,
        )?
        .expect("ArrayList constructor");
    let add = virtual_call(ARRAY_LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
    let call = |name, descriptor, linker: &mut Linker<R>| {
        virtual_call(model.builtin(), name, descriptor, linker)
    };
    code.extend([
        W::StructNewDefault(concrete),
        W::LocalTee(list),
        W::Call(init),
        W::LocalGet(list),
        W::LocalGet(0),
        W::Call(call("flags", FLAG, linker)?),
        W::Call(add),
        W::Drop,
    ]);
    let element = match model {
        ParsedClass => {
            let optional = Builtin::Http(http::Class::Optional);
            code.extend([
                W::LocalGet(list),
                W::LocalGet(0),
                W::Call(call("majorVersion", "()I", linker)?),
                W::LocalGet(0),
                W::Call(call("minorVersion", "()I", linker)?),
                W::StructNew(linker.builtin_instance(ParsedVersion.builtin())),
                W::Call(add),
                W::Drop,
                W::LocalGet(0),
                W::Call(call("superclass", OPTIONAL, linker)?),
                W::LocalTee(tmp),
                W::Call(virtual_call(optional, "isPresent", "()Z", linker)?),
                W::If(BlockType::Empty),
                W::LocalGet(list),
                W::LocalGet(tmp),
                W::Call(virtual_call(
                    optional,
                    "get",
                    "()Ljava/lang/Object;",
                    linker,
                )?),
                W::StructNew(linker.builtin_instance(ParsedSuperclass.builtin())),
                W::Call(add),
                W::Drop,
                W::End,
                W::LocalGet(list),
                W::LocalGet(0),
                W::Call(call("interfaces", LIST, linker)?),
                W::StructNew(linker.builtin_instance(ParsedInterfaces.builtin())),
                W::Call(add),
                W::Drop,
            ]);
            let add_all = virtual_call(ARRAY_LIST, "addAll", "(Ljava/util/Collection;)Z", linker)?;
            for name in ["fields", "methods"] {
                code.extend([
                    W::LocalGet(list),
                    W::LocalGet(0),
                    W::Call(call(name, LIST, linker)?),
                    W::Call(add_all),
                    W::Drop,
                ]);
            }
            ClassElement
        }
        BufferedField | ParsedField => FieldElement,
        BufferedMethod | ParsedMethod => MethodElement,
        _ => unreachable!(),
    };
    let element_type = linker.classes.load_builtin(element.builtin());
    code.extend([
        W::LocalGet(0),
        W::Call(call("attributes", LIST, linker)?),
        W::LocalSet(tmp),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(pos),
        W::LocalGet(tmp),
        W::Call(virtual_call(LIST_TYPE, "size", "()I", linker)?),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(tmp),
        W::LocalGet(pos),
        W::Call(virtual_call(
            LIST_TYPE,
            "get",
            "(I)Ljava/lang/Object;",
            linker,
        )?),
        W::LocalTee(4),
    ]);
    linker.type_test(element_type, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(list),
        W::LocalGet(4),
        W::Call(add),
        W::Drop,
        W::End,
        W::LocalGet(pos),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(pos),
        W::Br(0),
        W::End,
        W::End,
    ]);
    collections::snapshot_list(linker, code, |linker, code| {
        code.extend([
            W::LocalGet(list),
            W::Call(virtual_call(
                ARRAY_LIST,
                "toArray",
                "()[Ljava/lang/Object;",
                linker,
            )?),
        ]);
        Ok(())
    })?;
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn traverse<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if name == "forEach" {
        nonnull(1, linker, code);
    }
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            CompoundElement.builtin(),
            "elementList",
            LIST,
            linker,
        )?),
    ]);
    if name == "stream" {
        code.extend([
            W::Call(virtual_call(
                LIST_TYPE,
                "iterator",
                "()Ljava/util/Iterator;",
                linker,
            )?),
            W::I32Const(0x510), // ORDERED | IMMUTABLE | NONNULL
            W::Call(static_call(
                class,
                Builtin::Collections(Collection::Spliterators),
                "spliteratorUnknownSize",
                "(Ljava/util/Iterator;I)Ljava/util/Spliterator;",
                linker,
            )?),
            W::I32Const(0),
            W::Call(static_call(
                class,
                Builtin::Streams(streams::Class::StreamSupport),
                "stream",
                "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;",
                linker,
            )?),
        ]);
    } else {
        if name == "forEach" {
            code.push(W::LocalGet(1));
        }
        code.push(W::Call(virtual_call(LIST_TYPE, name, descriptor, linker)?));
    }
    Ok(Vec::new())
}

pub(super) fn flag_location<R: Read + Seek>(
    location: &'static str,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::Call(word(location, linker)),
        W::Call(static_call(
            class,
            access_flag(access_flags::Class::Location),
            "valueOf",
            "(Ljava/lang/String;)Ljava/lang/reflect/AccessFlag$Location;",
            linker,
        )?),
    ]);
    Ok(())
}

pub(super) fn info_rows<R: Read + Seek>(
    parameters: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (items, count, pos, temp, pool) = (2, 3, 4, 5, 6);
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let query = |property, code: &mut Vec<W<'static>>| {
        field(class, 1, 0, code);
        code.push(W::RefAsNonNull);
        if parameters {
            let category = match property {
                abi::COUNT => abi::PARAMETER_COUNT,
                abi::FLAGS => abi::PARAMETER_FLAGS,
                abi::DESCRIPTOR_INDEX => abi::PARAMETER_NAME,
                _ => unreachable!(),
            };
            code.push(W::I32Const(category));
            field(class, 3, 0, code);
        } else {
            code.extend([W::I32Const(abi::INNER_CLASS), W::I32Const(property)]);
        }
        code.push(W::LocalGet(pos));
    };
    cached(class, 4, code, |code| {
        collections::snapshot_list(linker, code, |linker, code| {
            attributes::bound_pool(class, linker, code)?;
            code.push(W::LocalSet(pool));
            let entry = virtual_call(
                ParsedPool.builtin(), "entryByIndex",
                "(I)Ljava/lang/classfile/constantpool/PoolEntry;", linker,
            )?;
            query(abi::COUNT, code);
            code.extend([
                W::Call(linker.import(Import::ClassFileNumber)),
                W::LocalTee(count),
                W::ArrayNewDefault(objects),
                W::LocalSet(items),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(pos),
                W::LocalGet(count),
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(items),
                cast(objects),
                W::LocalGet(pos),
            ]);
            query(abi::FLAGS, code);
            code.push(W::Call(linker.import(Import::ClassFileNumber)));
            let properties = [abi::NAME_INDEX, abi::SUPER_INDEX, abi::DESCRIPTOR_INDEX];
            for &property in &properties[if parameters { 2 } else { 0 }..] {
                query(property, code);
                code.push(W::Call(linker.import(Import::ClassFileNumber)));
                let optional_index = property != abi::NAME_INDEX;
                code.push(W::LocalSet(temp));
                if optional_index {
                    code.extend([W::LocalGet(temp), W::If(BlockType::Result(PAYLOAD))]);
                }
                code.extend([W::LocalGet(pool), W::LocalGet(temp), W::Call(entry)]);
                if optional_index {
                    code.extend([W::Else, W::RefNull(NULL_REF), W::End]);
                    optional(class, linker, code)?;
                }
            }
            code.extend([
                W::StructNew(linker.builtin_instance(if parameters { ParsedParameter } else { ParsedInner }.builtin())),
                W::ArraySet(objects),
                W::LocalGet(pos),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(pos),
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(items),
                cast(objects),
            ]);
            Ok(())
        })
    })?;
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, ValType::I32, PAYLOAD])
}

// Standard attributes share the mapper returned by the corresponding
// Attributes factory. Unknown attributes retain their own name and mapper.
pub(super) fn mapper<R: Read + Seek>(
    model: Class,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Bound(kind) = model else { unreachable!() };
    if kind == Kind::Unknown {
        cached(class, 4, code, |code| {
            field(class, 0, 0, code);
            code.extend([
                W::Call(virtual_call(
                    Utf8Entry.builtin(),
                    "stringValue",
                    TEXT,
                    linker,
                )?),
                W::I32Const(1),
                W::I32Const(4),
                W::StructNew(linker.builtin_instance(StandardMapper.builtin())),
            ]);
            Ok(())
        })?;
        return Ok(vec![PAYLOAD]);
    }
    let (name,desc)=Method::operation_signatures(Attributes).find(|&(name,desc)|
        matches!(Method::operation(Attributes,name,desc),Some(Method::MapperFactory(k)) if k==kind)
    ).expect("standard attribute mapper factory");
    code.push(W::Call(static_call(
        class,
        Attributes.builtin(),
        name,
        desc,
        linker,
    )?));
    Ok(Vec::new())
}

pub(super) fn find<R: Read + Seek>(
    all: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (attributes, pos, item, result) = (2, 3, 4, 5);
    nonnull(1, linker, code);
    if all {
        let concrete = linker.builtin_instance(ARRAY_LIST);
        let init = linker
            .construct(
                class,
                &MethodRef {
                    class: ARRAY_LIST.name().into(),
                    name: "<init>".into(),
                    descriptor: "()V".into(),
                },
                concrete,
                concrete,
            )?
            .expect("ArrayList constructor");
        code.extend([
            W::StructNewDefault(concrete),
            W::LocalTee(result),
            W::Call(init),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            AttributedElement.builtin(),
            "attributes",
            LIST,
            linker,
        )?),
        W::LocalSet(attributes),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(pos),
        W::LocalGet(attributes),
        W::Call(virtual_call(LIST_TYPE, "size", "()I", linker)?),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(attributes),
        W::LocalGet(pos),
        W::Call(virtual_call(
            LIST_TYPE,
            "get",
            "(I)Ljava/lang/Object;",
            linker,
        )?),
        W::LocalTee(item),
        W::Call(virtual_call(
            Attribute.builtin(),
            "attributeMapper",
            MAPPER,
            linker,
        )?),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    if all {
        code.extend([
            W::LocalGet(result),
            W::LocalGet(item),
            W::Call(virtual_call(
                ARRAY_LIST,
                "add",
                "(Ljava/lang/Object;)Z",
                linker,
            )?),
            W::Drop,
        ]);
    } else {
        code.extend([W::LocalGet(item), W::LocalSet(result), W::Br(2)]);
    }
    code.extend([
        W::End,
        W::LocalGet(pos),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(pos),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if all {
        collections::snapshot_list(linker, code, |linker, code| {
            code.extend([
                W::LocalGet(result),
                W::Call(virtual_call(
                    ARRAY_LIST,
                    "toArray",
                    "()[Ljava/lang/Object;",
                    linker,
                )?),
            ]);
            Ok(())
        })?;
    } else {
        code.push(W::LocalGet(result));
        optional(class, linker, code)?;
    }
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}
