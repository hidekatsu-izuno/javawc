//! Managed Java Class-File API metadata backed by the structural classfile decoder.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, INTERFACE, MODULE, PUBLIC, STATIC},
    wasm::archive_runtime::{Import, class_file as abi},
};

use super::{
    Body, Value,
    arrays::ARRAY_HEAP,
    collections::{self, Class as Collection},
    concat::word,
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    http,
    instant::static_call,
    language::{self, access_flags},
    link::{Linker, NULL_REF},
    resource,
};

const STATE: u32 = 0;
const THIS_CLASS: u32 = 1;
const SUPERCLASS: u32 = 2;
const INTERFACES: u32 = 3;
const FIELDS: u32 = 4;
const METHODS: u32 = 5;
const MEMBER_INDEX: u32 = 1;
const MEMBER_PARENT: u32 = 2;
const MEMBER_NAME: u32 = 3;
const MEMBER_DESCRIPTOR: u32 = 4;
const MASK: u32 = 0;
const LOCATION: u32 = 1;
const ACCESS_FLAGS: u32 = 2;
const STATE_TYPE: ValType = ValType::Ref(RefType::EXTERNREF);
const ARRAY: ValType = ValType::Ref(RefType {
    nullable: true,
    heap_type: ARRAY_HEAP,
});

const CONTEXT: &str = "()Ljava/lang/classfile/ClassFile;";
const PARSE: &str = "([B)Ljava/lang/classfile/ClassModel;";
const FLAG: &str = "()Ljava/lang/classfile/AccessFlags;";
const FLAG_LOCATION: &str = "()Ljava/lang/reflect/AccessFlag$Location;";
const ENTRY: &str = "()Ljava/lang/classfile/constantpool/ClassEntry;";
const UTF8: &str = "()Ljava/lang/classfile/constantpool/Utf8Entry;";
const LIST: &str = "()Ljava/util/List;";
const OPTIONAL: &str = "()Ljava/util/Optional;";
const SET: &str = "()Ljava/util/Set;";
const TEXT: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    File,
    Context,
    ClassModel,
    ParsedClass,
    FieldModel,
    ParsedField,
    MethodModel,
    ParsedMethod,
    AccessFlags,
    ParsedFlags,
    ClassEntry,
    ParsedClassEntry,
    Utf8Entry,
    ParsedUtf8,
    CompoundElement,
    AttributedElement,
    ClassFileElement,
    ClassElement,
    FieldElement,
    MethodElement,
    PoolEntry,
    LoadableConstantEntry,
    AnnotationConstantValueEntry,
}

use Class::*;

impl Class {
    pub(super) const ALL: [Self; 23] = [
        File,
        Context,
        ClassModel,
        ParsedClass,
        FieldModel,
        ParsedField,
        MethodModel,
        ParsedMethod,
        AccessFlags,
        ParsedFlags,
        ClassEntry,
        ParsedClassEntry,
        Utf8Entry,
        ParsedUtf8,
        CompoundElement,
        AttributedElement,
        ClassFileElement,
        ClassElement,
        FieldElement,
        MethodElement,
        PoolEntry,
        LoadableConstantEntry,
        AnnotationConstantValueEntry,
    ];

    fn builtin(self) -> Builtin {
        Builtin::ClassFileApi(self)
    }

    pub fn name(self) -> &'static str {
        match self {
            File => "java/lang/classfile/ClassFile",
            Context => "jdk/internal/classfile/impl/ClassFileImpl",
            ClassModel => "java/lang/classfile/ClassModel",
            ParsedClass => "jdk/internal/classfile/impl/ClassImpl",
            FieldModel => "java/lang/classfile/FieldModel",
            ParsedField => "jdk/internal/classfile/impl/FieldImpl",
            MethodModel => "java/lang/classfile/MethodModel",
            ParsedMethod => "jdk/internal/classfile/impl/MethodImpl",
            AccessFlags => "java/lang/classfile/AccessFlags",
            ParsedFlags => "jdk/internal/classfile/impl/AccessFlagsImpl",
            ClassEntry => "java/lang/classfile/constantpool/ClassEntry",
            ParsedClassEntry => "jdk/internal/classfile/impl/AbstractPoolEntry$ClassEntryImpl",
            Utf8Entry => "java/lang/classfile/constantpool/Utf8Entry",
            ParsedUtf8 => "jdk/internal/classfile/impl/AbstractPoolEntry$Utf8EntryImpl",
            CompoundElement => "java/lang/classfile/CompoundElement",
            AttributedElement => "java/lang/classfile/AttributedElement",
            ClassFileElement => "java/lang/classfile/ClassFileElement",
            ClassElement => "java/lang/classfile/ClassElement",
            FieldElement => "java/lang/classfile/FieldElement",
            MethodElement => "java/lang/classfile/MethodElement",
            PoolEntry => "java/lang/classfile/constantpool/PoolEntry",
            LoadableConstantEntry => "java/lang/classfile/constantpool/LoadableConstantEntry",
            AnnotationConstantValueEntry => {
                "java/lang/classfile/constantpool/AnnotationConstantValueEntry"
            }
        }
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Context | ParsedClass | ParsedField | ParsedMethod | ParsedFlags
                | ParsedClassEntry | ParsedUtf8 => FINAL,
                _ => INTERFACE | ABSTRACT,
            }
    }

    pub fn interfaces(self) -> Vec<Builtin> {
        match self {
            Context => vec![File.builtin()],
            ParsedClass => vec![ClassModel.builtin()],
            ParsedField => vec![FieldModel.builtin()],
            ParsedMethod => vec![MethodModel.builtin()],
            ParsedFlags => vec![AccessFlags.builtin()],
            ParsedClassEntry => vec![ClassEntry.builtin()],
            ParsedUtf8 => vec![Utf8Entry.builtin()],
            ClassModel => vec![CompoundElement.builtin(), AttributedElement.builtin()],
            FieldModel | MethodModel => vec![
                CompoundElement.builtin(),
                AttributedElement.builtin(),
                ClassElement.builtin(),
            ],
            AccessFlags => vec![
                ClassElement.builtin(),
                MethodElement.builtin(),
                FieldElement.builtin(),
            ],
            CompoundElement => vec![
                ClassFileElement.builtin(),
                Builtin::Collections(Collection::Iterable),
            ],
            AttributedElement | ClassElement | FieldElement | MethodElement => {
                vec![ClassFileElement.builtin()]
            }
            ClassEntry => vec![LoadableConstantEntry.builtin()],
            Utf8Entry => vec![
                Builtin::Language(language::Class::CharSequence),
                AnnotationConstantValueEntry.builtin(),
            ],
            LoadableConstantEntry | AnnotationConstantValueEntry => vec![PoolEntry.builtin()],
            _ => Vec::new(),
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            ParsedClass => &[STATE_TYPE, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD],
            ParsedField | ParsedMethod => &[STATE_TYPE, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD],
            ParsedFlags => &[ValType::I32, PAYLOAD, PAYLOAD],
            ParsedClassEntry | ParsedUtf8 => &[PAYLOAD],
            _ => &[],
        }
    }

    fn category(self) -> i32 {
        match self {
            ParsedClass => abi::CLASS,
            ParsedField => abi::FIELD,
            ParsedMethod => abi::METHOD,
            _ => unreachable!("model category"),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Of,
    Latest(bool),
    Abstract,
    Parse,
    Version(i32),
    ModuleInfo,
    ModelFlags,
    ClassName(bool),
    List(i32, u32),
    Parent,
    MemberText(bool),
    Field(u32),
    InternalName,
    Utf8(&'static str, &'static str),
    Mask,
    Flags,
    HasFlag,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, desc => Self;
        (File, "of", CONTEXT) => Self::Of,
        (File, "latestMajorVersion", "()I") => Self::Latest(true),
        (File, "latestMinorVersion", "()I") => Self::Latest(false),
        (File, "parse", PARSE) => Self::Abstract,
        (Context, "parse", PARSE) => Self::Parse,
        (ClassModel, "flags", FLAG) => Self::Abstract,
        (FieldModel | MethodModel, "flags", FLAG) => Self::Abstract,
        (ParsedClass | ParsedField | ParsedMethod, "flags", FLAG) => Self::ModelFlags,
        (ClassModel, "majorVersion" | "minorVersion", "()I") => Self::Abstract,
        (ParsedClass, "majorVersion", "()I") => Self::Version(abi::MAJOR),
        (ParsedClass, "minorVersion", "()I") => Self::Version(abi::MINOR),
        (ClassModel, "isModuleInfo", "()Z") => Self::Abstract,
        (ParsedClass, "isModuleInfo", "()Z") => Self::ModuleInfo,
        (ClassModel, "thisClass", ENTRY) => Self::Abstract,
        (ParsedClass, "thisClass", ENTRY) => Self::ClassName(false),
        (ClassModel, "superclass", OPTIONAL) => Self::Abstract,
        (ParsedClass, "superclass", OPTIONAL) => Self::ClassName(true),
        (ClassModel, "interfaces" | "fields" | "methods", LIST) => Self::Abstract,
        (ParsedClass, "interfaces", LIST) => Self::List(abi::INTERFACE, INTERFACES),
        (ParsedClass, "fields", LIST) => Self::List(abi::FIELD, FIELDS),
        (ParsedClass, "methods", LIST) => Self::List(abi::METHOD, METHODS),
        (FieldModel | MethodModel, "parent", OPTIONAL) => Self::Abstract,
        (ParsedField | ParsedMethod, "parent", OPTIONAL) => Self::Parent,
        (FieldModel, "fieldName" | "fieldType", UTF8) => Self::Abstract,
        (MethodModel, "methodName" | "methodType", UTF8) => Self::Abstract,
        (ParsedField, "fieldName", UTF8) => Self::MemberText(false),
        (ParsedField, "fieldType", UTF8) => Self::MemberText(true),
        (ParsedMethod, "methodName", UTF8) => Self::MemberText(false),
        (ParsedMethod, "methodType", UTF8) => Self::MemberText(true),
        (ClassEntry, "name", UTF8) => Self::Abstract,
        (ParsedClassEntry, "name", UTF8) => Self::Field(0),
        (ClassEntry, "asInternalName", TEXT) => Self::Abstract,
        (ParsedClassEntry, "asInternalName", TEXT) => Self::InternalName,
        (Utf8Entry, "stringValue", TEXT) => Self::Abstract,
        (ParsedUtf8, "stringValue" | "toString", TEXT) => Self::Field(0),
        (Utf8Entry, "equalsString", "(Ljava/lang/String;)Z") => Self::Abstract,
        (ParsedUtf8, "equalsString", "(Ljava/lang/String;)Z") => Self::Utf8("equals", "(Ljava/lang/Object;)Z"),
        (ParsedUtf8, "length", "()I") => Self::Utf8("length", "()I"),
        (ParsedUtf8, "charAt", "(I)C") => Self::Utf8("charAt", "(I)C"),
        (ParsedUtf8, "subSequence", "(II)Ljava/lang/CharSequence;") => Self::Utf8("subSequence", "(II)Ljava/lang/CharSequence;"),
        (AccessFlags, "flagsMask", "()I") => Self::Abstract,
        (ParsedFlags, "flagsMask", "()I") => Self::Mask,
        (AccessFlags, "flags", SET) => Self::Abstract,
        (ParsedFlags, "flags", SET) => Self::Flags,
        (AccessFlags, "has", "(Ljava/lang/reflect/AccessFlag;)Z") => Self::Abstract,
        (ParsedFlags, "has", "(Ljava/lang/reflect/AccessFlag;)Z") => Self::HasFlag,
        (AccessFlags, "location", FLAG_LOCATION) => Self::Abstract,
        (ParsedFlags, "location", FLAG_LOCATION) => Self::Field(LOCATION),
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Of | Self::Latest(_) => STATIC,
                Self::Abstract => ABSTRACT,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        receiver: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let class = match linker.classes.builtin(receiver) {
            Some(Builtin::ClassFileApi(class)) => class,
            _ => unreachable!("classfile method receiver"),
        };
        let locals = match self {
            Self::Of => {
                let context = linker.builtin_instance(Context.builtin());
                let cache = linker.global(Value::Ref(context));
                return Ok(resource::singleton(context, cache, []));
            }
            Self::Latest(major) => {
                code.push(W::I32Const(if major { abi::LATEST_MAJOR } else { 0 }));
                Vec::new()
            }
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Parse => parse(linker, &mut code)?,
            Self::Version(property) => {
                number(
                    receiver,
                    abi::CLASS,
                    property,
                    Index::Zero,
                    linker,
                    &mut code,
                );
                Vec::new()
            }
            Self::ModuleInfo => {
                number(
                    receiver,
                    abi::CLASS,
                    abi::FLAGS,
                    Index::Zero,
                    linker,
                    &mut code,
                );
                code.extend([
                    W::I32Const(i32::from(MODULE)),
                    W::I32And,
                    W::I32Eqz,
                    W::I32Eqz,
                ]);
                Vec::new()
            }
            Self::ModelFlags => {
                let location = match class {
                    ParsedClass => "CLASS",
                    ParsedField => "FIELD",
                    ParsedMethod => "METHOD",
                    _ => unreachable!("model access flags"),
                };
                let index = if class == ParsedClass {
                    Index::Zero
                } else {
                    Index::Member
                };
                number(
                    receiver,
                    class.category(),
                    abi::FLAGS,
                    index,
                    linker,
                    &mut code,
                );
                code.push(W::Call(word(location, linker)));
                code.push(W::Call(static_call(
                    receiver,
                    access_flag(access_flags::Class::Location),
                    "valueOf",
                    "(Ljava/lang/String;)Ljava/lang/reflect/AccessFlag$Location;",
                    linker,
                )?));
                code.extend([
                    W::RefNull(NULL_REF),
                    W::StructNew(linker.builtin_instance(ParsedFlags.builtin())),
                ]);
                Vec::new()
            }
            Self::ClassName(superclass) => {
                let slot = if superclass { SUPERCLASS } else { THIS_CLASS };
                cached(receiver, slot, &mut code, |code| {
                    text(
                        receiver,
                        abi::CLASS,
                        if superclass { abi::SUPER } else { abi::NAME },
                        Index::Zero,
                        linker,
                        code,
                    )?;
                    if superclass {
                        code.extend([
                            W::LocalTee(2),
                            W::RefIsNull,
                            W::If(BlockType::Result(PAYLOAD)),
                            W::RefNull(NULL_REF),
                            W::Else,
                            W::LocalGet(2),
                        ]);
                        class_entry(linker, code);
                        code.push(W::End);
                        optional(receiver, linker, code)?;
                    } else {
                        class_entry(linker, code);
                    }
                    Ok(())
                })?;
                if superclass {
                    vec![PAYLOAD, ARRAY]
                } else {
                    vec![PAYLOAD]
                }
            }
            Self::List(category, slot) => list(receiver, category, slot, linker, &mut code)?,
            Self::Parent => {
                field(receiver, MEMBER_PARENT, 0, &mut code);
                optional(receiver, linker, &mut code)?;
                Vec::new()
            }
            Self::MemberText(descriptor) => {
                let slot = if descriptor {
                    MEMBER_DESCRIPTOR
                } else {
                    MEMBER_NAME
                };
                let property = if descriptor {
                    abi::DESCRIPTOR
                } else {
                    abi::NAME
                };
                cached(receiver, slot, &mut code, |code| {
                    text(
                        receiver,
                        class.category(),
                        property,
                        Index::Member,
                        linker,
                        code,
                    )?;
                    utf8_entry(linker, code);
                    Ok(())
                })?;
                vec![PAYLOAD]
            }
            Self::Field(slot) => {
                field(receiver, slot, 0, &mut code);
                Vec::new()
            }
            Self::InternalName => {
                let utf8 = linker.classes.load_builtin(ParsedUtf8.builtin());
                field(receiver, 0, 0, &mut code);
                code.extend([
                    cast(utf8),
                    W::StructGet {
                        struct_type_index: utf8,
                        field_index: 0,
                    },
                ]);
                Vec::new()
            }
            Self::Utf8(method, descriptor) => {
                if method == "equals" {
                    nonnull(1, linker, &mut code);
                }
                let string = virtual_call(Builtin::String, method, descriptor, linker)?;
                field(receiver, 0, 0, &mut code);
                match method {
                    "equals" | "charAt" => code.push(W::LocalGet(1)),
                    "subSequence" => code.extend([W::LocalGet(1), W::LocalGet(2)]),
                    _ => {}
                }
                code.push(W::Call(string));
                Vec::new()
            }
            Self::Mask => {
                field(receiver, MASK, 0, &mut code);
                Vec::new()
            }
            Self::Flags => {
                cached(receiver, ACCESS_FLAGS, &mut code, |code| {
                    let convert = static_call(
                        receiver,
                        access_flag(access_flags::Class::Flag),
                        "maskToAccessFlags",
                        "(ILjava/lang/reflect/AccessFlag$Location;)Ljava/util/Set;",
                        linker,
                    )?;
                    field(receiver, MASK, 0, code);
                    field(receiver, LOCATION, 0, code);
                    code.push(W::Call(convert));
                    Ok(())
                })?;
                vec![PAYLOAD]
            }
            Self::HasFlag => {
                check_null(
                    1,
                    "Cannot invoke \"java.lang.reflect.AccessFlag.mask()\" because \"flag\" is null",
                    linker,
                    &mut code,
                );
                let flag = access_flag(access_flags::Class::Flag);
                let mask = virtual_call(flag, "mask", "()I", linker)?;
                let locations = virtual_call(flag, "locations", SET, linker)?;
                let contains = virtual_call(
                    Builtin::Collections(Collection::Set),
                    "contains",
                    "(Ljava/lang/Object;)Z",
                    linker,
                )?;
                field(receiver, MASK, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(mask),
                    W::I32And,
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(1),
                    W::Call(locations),
                ]);
                field(receiver, LOCATION, 0, &mut code);
                code.extend([W::Call(contains), W::Else, W::I32Const(0), W::End]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn access_flag(class: access_flags::Class) -> Builtin {
    Builtin::Language(language::Class::Access(class))
}

fn parse<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_null(
        1,
        "Cannot read the array length because \"classfileBytes\" is null",
        linker,
        code,
    );
    code.extend([W::LocalGet(1), W::RefCastNonNull(ARRAY_HEAP)]);
    chars(linker, code)?;
    code.extend([
        W::Call(linker.import(Import::ClassFileParse)),
        W::LocalSet(3),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::RefAsNonNull,
        W::StructNew(linker.runtime_string()),
        W::LocalSet(4),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(4),
        code,
    );
    code.extend([W::End, W::LocalGet(2)]);
    code.extend(std::iter::repeat_n(W::RefNull(NULL_REF), 5));
    code.push(W::StructNew(linker.builtin_instance(ParsedClass.builtin())));
    Ok(vec![STATE_TYPE, ARRAY, PAYLOAD])
}

fn check_null<R: Read + Seek>(
    local: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let message = word(message, linker);
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(message),
        code,
    );
    code.push(W::End);
}

fn cached(
    class: u32,
    slot: u32,
    code: &mut Vec<W<'static>>,
    value: impl FnOnce(&mut Vec<W<'static>>) -> Result<()>,
) -> Result<()> {
    field(class, slot, 0, code);
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
    ]);
    value(code)?;
    code.extend([
        W::LocalTee(1),
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
        W::End,
        W::LocalGet(1),
    ]);
    Ok(())
}

#[derive(Clone, Copy)]
enum Index {
    Zero,
    Member,
    Local(u32),
}

fn query(class: u32, category: i32, property: i32, index: Index, code: &mut Vec<W<'static>>) {
    field(class, STATE, 0, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(category),
        W::I32Const(property),
    ]);
    match index {
        Index::Zero => code.push(W::I32Const(0)),
        Index::Member => field(class, MEMBER_INDEX, 0, code),
        Index::Local(local) => code.push(W::LocalGet(local)),
    }
}

fn number<R: Read + Seek>(
    class: u32,
    category: i32,
    property: i32,
    index: Index,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    query(class, category, property, index, code);
    code.push(W::Call(linker.import(Import::ClassFileNumber)));
}

fn text<R: Read + Seek>(
    class: u32,
    category: i32,
    property: i32,
    index: Index,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    query(class, category, property, index, code);
    chars(linker, code)?;
    code.push(W::Call(linker.import(Import::ClassFileText)));
    Ok(())
}

fn chars<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    code.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
    Ok(())
}

fn utf8_entry<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefAsNonNull,
        W::StructNew(linker.runtime_string()),
        W::StructNew(linker.builtin_instance(ParsedUtf8.builtin())),
    ]);
}

fn class_entry<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    utf8_entry(linker, code);
    code.push(W::StructNew(
        linker.builtin_instance(ParsedClassEntry.builtin()),
    ));
}

fn optional<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Call(static_call(
        class,
        Builtin::Http(http::Class::Optional),
        "ofNullable",
        "(Ljava/lang/Object;)Ljava/util/Optional;",
        linker,
    )?));
    Ok(())
}

fn list<R: Read + Seek>(
    class: u32,
    category: i32,
    slot: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let array_ref = ValType::Ref(RefType {
        nullable: true,
        heap_type: HeapType::Concrete(array),
    });
    let array_local = 2;
    let index = 3;
    let count = 4;
    cached(class, slot, code, |code| {
        collections::snapshot_list(linker, code, |linker, code| {
            number(class, category, abi::COUNT, Index::Zero, linker, code);
            code.extend([
                W::LocalTee(count),
                W::ArrayNewDefault(array),
                W::LocalSet(array_local),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(index),
                W::LocalGet(count),
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(array_local),
                W::LocalGet(index),
            ]);
            if category == abi::INTERFACE {
                text(
                    class,
                    category,
                    abi::NAME,
                    Index::Local(index),
                    linker,
                    code,
                )?;
                class_entry(linker, code);
            } else {
                let member = if category == abi::FIELD {
                    ParsedField
                } else {
                    ParsedMethod
                };
                field(class, STATE, 0, code);
                code.extend([
                    W::LocalGet(index),
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(linker.builtin_instance(member.builtin())),
                ]);
            }
            code.extend([
                W::ArraySet(array),
                W::LocalGet(index),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(index),
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(array_local),
            ]);
            Ok(())
        })
    })?;
    Ok(vec![PAYLOAD, array_ref, ValType::I32, ValType::I32])
}
