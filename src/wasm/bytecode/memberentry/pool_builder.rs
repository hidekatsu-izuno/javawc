//! ConstantPoolBuilder default/static methods and PoolBuilder runtime implementation.
use super::*;
use crate::wasm::archive_runtime::{Import, class_file as abi};
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    Code, NIL,
    boxing::Primitive,
    builder::TextBuilder,
    documents::cast,
};
use wasm_encoder::HeapType;
use W::*;

const E: BlockType = BlockType::Empty;
const R: BlockType = BlockType::Result(PAYLOAD);
const CPB: Builtin = Builtin::MemberEntry(ConstantPoolBuilder);
const CPE: Builtin = Builtin::MemberEntry(ConstantPoolException);
const UTF8_ENTRY: Builtin = Builtin::ClassFileApi(class_file::Class::Utf8Entry);
const CLASS_ENTRY: Builtin = Builtin::ClassFileApi(class_file::Class::ClassEntry);
const POOL_ENTRY: Builtin = Builtin::ClassFileApi(class_file::Class::PoolEntry);
const LOADABLE: Builtin = Builtin::ClassFileApi(class_file::Class::LoadableConstantEntry);
const DCD: Builtin = Builtin::ClassFileApi(class_file::Class::DynamicConstantDesc);

fn array_list() -> Builtin {
    contract("java/util/ArrayList")
}
fn hash_map() -> Builtin {
    contract("java/util/HashMap")
}
fn list_iface() -> Builtin {
    contract("java/util/List")
}

fn new_default<R: Read + Seek>(
    kind: Builtin,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let ty = l.builtin_instance(kind);
    let ctor = MethodRef {
        class: kind.name().into(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let init = l.construct(ty, &ctor, ty, ty)?.expect("default constructor");
    c.extend([StructNewDefault(ty), LocalTee(local), Call(init)]);
    Ok(())
}

fn int_to_string<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(Call(static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "toString",
        "(I)Ljava/lang/String;",
        l,
    )?));
    Ok(())
}

fn long_to_string<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(Call(static_call(
        class,
        Builtin::Wrapper(Primitive::Long),
        "toString",
        "(J)Ljava/lang/String;",
        l,
    )?));
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match m.owner {
        ConstantPoolBuilder => emit_interface(m, class, l, c),
        PoolBuilder => emit_builder(m, class, l, c),
        _ => unreachable!(),
    }
}

// The two lists and maps contain only additions. For inherited entries the
// immutable ClassModel provides the original index space and object identity.
const MODEL: Builtin = Builtin::ClassFileApi(class_file::Class::ParsedClass);
const PARENT: u32 = 4;
const FIRST_ENTRY: u32 = 5;
const FIRST_BSM: u32 = 6;

fn new_builder<R: Read + Seek>(
    parent: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let start = u32::from(parent);
    if parent {
        nonnull(0, l, c);
    }
    for slot in 0..4 {
        let kind = if slot % 2 == 0 { array_list() } else { hash_map() };
        new_default(kind, start + slot, l, c)?;
        c.push(LocalGet(start + slot));
    }
    if parent {
        c.push(LocalGet(0));
        for table in [abi::POOL_RECORD, abi::BOOTSTRAP_RECORD] {
            field(l.builtin_instance(MODEL), class_file::STATE, 0, c);
            c.extend([
                RefAsNonNull,
                I32Const(table),
                I32Const(abi::COUNT),
                I32Const(0),
                Call(l.import(Import::ClassFileNumber)),
            ]);
        }
    } else {
        // Constant pool slot zero is reserved. Bootstrap numbering starts at zero.
        c.extend([NIL, I32Const(1), I32Const(0)]);
    }
    c.push(StructNew(PoolBuilder.ty(l)));
    Ok(vec![PAYLOAD; 4])
}

fn parent_pool<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    field(class, PARENT, 0, c);
    c.push(call(MODEL, "constantPool", "()Ljava/lang/classfile/constantpool/ConstantPool;", l)?);
    Ok(())
}

// A parent entry can only have escaped if the model already materialized
// its pool. Comparing identities never needs to force that allocation.
fn cached_parent<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) {
    field(class, PARENT, 0, c);
    c.extend([RefIsNull, If(R), NIL, Else]);
    field(class, PARENT, 0, c);
    let model = l.builtin_instance(MODEL);
    c.extend([
        cast(model),
        StructGet { struct_type_index: model, field_index: class_file::POOL_CACHE },
        End,
    ]);
}

fn total_size<R: Read + Seek>(
    class: u32, bootstrap: bool, l: &mut Linker<R>, c: &mut Code,
) -> Result<()> {
    field(class, if bootstrap { FIRST_BSM } else { FIRST_ENTRY }, 0, c);
    field(class, if bootstrap { 2 } else { 0 }, 0, c);
    c.extend([call(array_list(), "size", "()I", l)?, I32Add]);
    Ok(())
}

// Return from the generated builder method if the parent owns this entry.
fn parent_entry<R: Read + Seek>(
    class: u32, bootstrap: bool, index: u32, l: &mut Linker<R>, c: &mut Code,
) -> Result<()> {
    let (name, descriptor) = if bootstrap {
        ("bootstrapMethodEntry", "(I)Ljava/lang/classfile/BootstrapMethodEntry;")
    } else {
        ("entryByIndex", "(I)Ljava/lang/classfile/constantpool/PoolEntry;")
    };
    parent_pool(class, l, c)?;
    c.extend([
        LocalGet(index),
        call(Builtin::ClassFileApi(class_file::Class::ParsedPool), name, descriptor, l)?,
        Return,
    ]);
    Ok(())
}

fn lookup_parent<R: Read + Seek>(
    class: u32, bootstrap: bool, key: u32, index: u32, l: &mut Linker<R>, c: &mut Code,
) -> Result<()> {
    field(class, PARENT, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    field(class, PARENT, 0, c);
    let model = l.builtin_instance(MODEL);
    c.extend([
        cast(model),
        StructGet { struct_type_index: model, field_index: class_file::STATE },
        RefAsNonNull,
        I32Const(if bootstrap { abi::BOOTSTRAP_RECORD } else { abi::POOL_RECORD }),
        LocalGet(key),
    ]);
    c.extend(crate::wasm::bytecode::standard::backing(l.runtime_string(), l.classes.load("[C")?));
    c.extend([
        Call(l.import(Import::ClassFileFindEntry)),
        LocalTee(index),
        I32Const(0),
        I32GeS,
        If(E),
    ]);
    parent_entry(class, bootstrap, index, l, c)?;
    c.extend([End, End]);
    Ok(())
}

fn indexed_entry<R: Read + Seek>(
    class: u32, bootstrap: bool, l: &mut Linker<R>, c: &mut Code,
) -> Result<Vec<ValType>> {
    let offset = if bootstrap { FIRST_BSM } else { FIRST_ENTRY };
    c.extend([LocalGet(1), I32Const(if bootstrap { 0 } else { 1 }), I32LtS]);
    total_size(class, bootstrap, l, c)?;
    c.extend([LocalGet(1), I32LeS, I32Or, If(E)]);
    throw(CPE, l, c);
    c.extend([End, LocalGet(1)]);
    field(class, offset, 0, c);
    c.extend([I32LtU, If(E)]);
    parent_entry(class, bootstrap, 1, l, c)?;
    c.push(End);
    field(class, if bootstrap { 2 } else { 0 }, 0, c);
    c.push(LocalGet(1));
    field(class, offset, 0, c);
    c.extend([
        I32Sub,
        call(array_list(), "get", "(I)Ljava/lang/Object;", l)?,
        LocalTee(2),
        RefIsNull,
        If(E),
    ]);
    throw(CPE, l, c);
    c.extend([End, LocalGet(2)]);
    Ok(vec![PAYLOAD])
}

fn emit_interface<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match (m.name, m.desc) {
        ("of", "()Ljava/lang/classfile/constantpool/ConstantPoolBuilder;") => {
            new_builder(false, l, c)
        }
        (
            "of",
            "(Ljava/lang/classfile/ClassModel;)Ljava/lang/classfile/constantpool/ConstantPoolBuilder;",
        ) => new_builder(true, l, c),
        ("utf8Entry", "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/Utf8Entry;") => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                call(CLASS, "descriptorString", TEXT, l)?,
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        (
            "utf8Entry",
            "(Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/Utf8Entry;",
        ) => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                call(METHOD, "descriptorString", TEXT, l)?,
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        (
            "classEntry",
            "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/ClassEntry;",
        ) => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(1),
                call(CLASS, "isPrimitive", "()Z", l)?,
                If(E),
            ]);
            throw(BAD, l, c);
            c.extend([
                End,
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(CLASS, "isArray", "()Z", l)?,
                If(R),
                LocalGet(1),
                call(CLASS, "descriptorString", TEXT, l)?,
                Else,
                LocalGet(1),
                call(CLASS, "descriptorString", TEXT, l)?,
                LocalTee(2),
                I32Const(1),
                LocalGet(2),
                call(STRING, "length", "()I", l)?,
                I32Const(1),
                I32Sub,
                call(STRING, "substring", "(II)Ljava/lang/String;", l)?,
                End,
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
                call(
                    CPB,
                    "classEntry",
                    "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/ClassEntry;",
                    l,
                )?,
            ]);
            Ok(vec![PAYLOAD])
        }
        (
            "packageEntry",
            "(Ljava/lang/constant/PackageDesc;)Ljava/lang/classfile/constantpool/PackageEntry;",
        ) => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(Builtin::MemberEntry(PackageDesc), "internalName", TEXT, l)?,
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
                call(
                    CPB,
                    "packageEntry",
                    "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/PackageEntry;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        (
            "moduleEntry",
            "(Ljava/lang/constant/ModuleDesc;)Ljava/lang/classfile/constantpool/ModuleEntry;",
        ) => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(Builtin::MemberEntry(ModuleDesc), "name", TEXT, l)?,
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
                call(
                    CPB,
                    "moduleEntry",
                    "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/ModuleEntry;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        (
            "nameAndTypeEntry",
            "(Ljava/lang/String;Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
        ) => {
            nonnull(1, l, c);
            nonnull(2, l, c);
            c.extend([
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
                LocalGet(0),
                LocalGet(2),
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
                call(
                    CPB,
                    "nameAndTypeEntry",
                    "(Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        (
            "nameAndTypeEntry",
            "(Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
        ) => {
            nonnull(1, l, c);
            nonnull(2, l, c);
            c.extend([
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
                LocalGet(0),
                LocalGet(2),
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
                call(
                    CPB,
                    "nameAndTypeEntry",
                    "(Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        (
            "fieldRefEntry",
            "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/FieldRefEntry;",
        ) => {
            c.extend([
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(
                    CPB,
                    "classEntry",
                    "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/ClassEntry;",
                    l,
                )?,
                LocalGet(0),
                LocalGet(2),
                LocalGet(3),
                call(
                    CPB,
                    "nameAndTypeEntry",
                    "(Ljava/lang/String;Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                    l,
                )?,
                call(
                    CPB,
                    "fieldRefEntry",
                    "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/FieldRefEntry;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        (
            "methodRefEntry",
            "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/MethodRefEntry;",
        ) => {
            c.extend([
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(
                    CPB,
                    "classEntry",
                    "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/ClassEntry;",
                    l,
                )?,
                LocalGet(0),
                LocalGet(2),
                LocalGet(3),
                call(
                    CPB,
                    "nameAndTypeEntry",
                    "(Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                    l,
                )?,
                call(
                    CPB,
                    "methodRefEntry",
                    "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/MethodRefEntry;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        (
            "interfaceMethodRefEntry",
            "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/InterfaceMethodRefEntry;",
        ) => {
            c.extend([
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(
                    CPB,
                    "classEntry",
                    "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/ClassEntry;",
                    l,
                )?,
                LocalGet(0),
                LocalGet(2),
                LocalGet(3),
                call(
                    CPB,
                    "nameAndTypeEntry",
                    "(Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                    l,
                )?,
                call(
                    CPB,
                    "interfaceMethodRefEntry",
                    "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/InterfaceMethodRefEntry;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        (
            "methodHandleEntry",
            "(Ljava/lang/constant/DirectMethodHandleDesc;)Ljava/lang/classfile/constantpool/MethodHandleEntry;",
        ) => {
            let dmhd = Builtin::MemberEntry(DirectMethodHandleDesc);
            nonnull(1, l, c);
            c.extend([
                LocalGet(1),
                call(dmhd, "refKind", "()I", l)?,
                LocalSet(2),
                LocalGet(0),
                LocalGet(1),
                call(dmhd, "owner", "()Ljava/lang/constant/ClassDesc;", l)?,
                call(
                    CPB,
                    "classEntry",
                    "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/ClassEntry;",
                    l,
                )?,
                LocalSet(3),
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(dmhd, "methodName", TEXT, l)?,
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
                LocalGet(0),
                LocalGet(1),
                call(dmhd, "lookupDescriptor", TEXT, l)?,
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
                call(
                    CPB,
                    "nameAndTypeEntry",
                    "(Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                    l,
                )?,
                LocalSet(4),
                LocalGet(0),
                LocalGet(2),
                LocalGet(2),
                I32Const(4),
                I32LeU,
                If(R),
                LocalGet(0),
                LocalGet(3),
                LocalGet(4),
                call(
                    CPB,
                    "fieldRefEntry",
                    "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/FieldRefEntry;",
                    l,
                )?,
                Else,
                LocalGet(1),
                call(dmhd, "isOwnerInterface", "()Z", l)?,
                If(R),
                LocalGet(0),
                LocalGet(3),
                LocalGet(4),
                call(
                    CPB,
                    "interfaceMethodRefEntry",
                    "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/InterfaceMethodRefEntry;",
                    l,
                )?,
                Else,
                LocalGet(0),
                LocalGet(3),
                LocalGet(4),
                call(
                    CPB,
                    "methodRefEntry",
                    "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/MethodRefEntry;",
                    l,
                )?,
                End,
                End,
                call(
                    CPB,
                    "methodHandleEntry",
                    "(ILjava/lang/classfile/constantpool/MemberRefEntry;)Ljava/lang/classfile/constantpool/MethodHandleEntry;",
                    l,
                )?,
            ]);
            Ok(vec![INT, PAYLOAD, PAYLOAD])
        }
        (
            "invokeDynamicEntry",
            "(Ljava/lang/constant/DynamicCallSiteDesc;)Ljava/lang/classfile/constantpool/InvokeDynamicEntry;",
        ) => {
            let dcsd = Builtin::MemberEntry(DynamicCallSiteDesc);
            let dmhd_id = l
                .classes
                .load_builtin(Builtin::MemberEntry(DirectMethodHandleDesc));
            nonnull(1, l, c);
            c.extend([
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(
                    dcsd,
                    "bootstrapMethod",
                    "()Ljava/lang/constant/MethodHandleDesc;",
                    l,
                )?,
            ]);
            l.checked_cast(dmhd_id, 2, c);
            c.extend([
                LocalGet(1),
                call(
                    dcsd,
                    "bootstrapArgs",
                    "()[Ljava/lang/constant/ConstantDesc;",
                    l,
                )?,
                Call(static_call(
                    class,
                    list_iface(),
                    "of",
                    "([Ljava/lang/Object;)Ljava/util/List;",
                    l,
                )?),
                call(
                    CPB,
                    "bsmEntry",
                    "(Ljava/lang/constant/DirectMethodHandleDesc;Ljava/util/List;)Ljava/lang/classfile/BootstrapMethodEntry;",
                    l,
                )?,
                LocalGet(0),
                LocalGet(1),
                call(dcsd, "invocationName", TEXT, l)?,
                LocalGet(1),
                call(
                    dcsd,
                    "invocationType",
                    "()Ljava/lang/constant/MethodTypeDesc;",
                    l,
                )?,
                call(
                    CPB,
                    "nameAndTypeEntry",
                    "(Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                    l,
                )?,
                call(
                    CPB,
                    "invokeDynamicEntry",
                    "(Ljava/lang/classfile/BootstrapMethodEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/InvokeDynamicEntry;",
                    l,
                )?,
            ]);
            Ok(vec![PAYLOAD])
        }
        (
            "constantDynamicEntry",
            "(Ljava/lang/constant/DynamicConstantDesc;)Ljava/lang/classfile/constantpool/ConstantDynamicEntry;",
        ) => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(
                    DCD,
                    "bootstrapMethod",
                    "()Ljava/lang/constant/DirectMethodHandleDesc;",
                    l,
                )?,
                LocalGet(1),
                call(DCD, "bootstrapArgsList", "()Ljava/util/List;", l)?,
                call(
                    CPB,
                    "bsmEntry",
                    "(Ljava/lang/constant/DirectMethodHandleDesc;Ljava/util/List;)Ljava/lang/classfile/BootstrapMethodEntry;",
                    l,
                )?,
                LocalGet(0),
                LocalGet(1),
                call(DCD, "constantName", TEXT, l)?,
                LocalGet(1),
                call(DCD, "constantType", "()Ljava/lang/constant/ClassDesc;", l)?,
                call(
                    CPB,
                    "nameAndTypeEntry",
                    "(Ljava/lang/String;Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                    l,
                )?,
                call(
                    CPB,
                    "constantDynamicEntry",
                    "(Ljava/lang/classfile/BootstrapMethodEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/ConstantDynamicEntry;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        (
            "stringEntry",
            "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/StringEntry;",
        ) => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
                call(
                    CPB,
                    "stringEntry",
                    "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/StringEntry;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        (
            "constantValueEntry",
            "(Ljava/lang/constant/ConstantDesc;)Ljava/lang/classfile/constantpool/ConstantValueEntry;",
        ) => emit_constant_dispatch(class, false, l, c),
        (
            "loadableConstantEntry",
            "(Ljava/lang/constant/ConstantDesc;)Ljava/lang/classfile/constantpool/LoadableConstantEntry;",
        ) => emit_constant_dispatch(class, true, l, c),
        (
            "bsmEntry",
            "(Ljava/lang/constant/DirectMethodHandleDesc;Ljava/util/List;)Ljava/lang/classfile/BootstrapMethodEntry;",
        ) => {
            let list = array_list();
            let list_if = list_iface();
            let iter = contract("java/util/Iterator");
            nonnull(1, l, c);
            // The Java default method evaluates the handle before mapping the
            // arguments. This order is visible through constant pool indices.
            c.extend([
                LocalGet(0),
                LocalGet(1),
                call(
                    CPB,
                    "methodHandleEntry",
                    "(Ljava/lang/constant/DirectMethodHandleDesc;)Ljava/lang/classfile/constantpool/MethodHandleEntry;",
                    l,
                )?,
                LocalSet(1),
            ]);
            nonnull(2, l, c);
            // 3 = ArrayList, 4 = Iterator
            new_default(list, 3, l, c)?;
            c.extend([
                LocalGet(2),
                call(list_if, "iterator", "()Ljava/util/Iterator;", l)?,
                LocalSet(4),
                Block(E),
                Loop(E),
                LocalGet(4),
                call(iter, "hasNext", "()Z", l)?,
                I32Eqz,
                BrIf(1),
                LocalGet(3),
                LocalGet(0),
                LocalGet(4),
                call(iter, "next", "()Ljava/lang/Object;", l)?,
                call(
                    CPB,
                    "loadableConstantEntry",
                    "(Ljava/lang/constant/ConstantDesc;)Ljava/lang/classfile/constantpool/LoadableConstantEntry;",
                    l,
                )?,
                call(list, "add", "(Ljava/lang/Object;)Z", l)?,
                Drop,
                Br(0),
                End,
                End,
                LocalGet(0),
                LocalGet(1),
                LocalGet(3),
                call(
                    CPB,
                    "bsmEntry",
                    "(Ljava/lang/classfile/constantpool/MethodHandleEntry;Ljava/util/List;)Ljava/lang/classfile/BootstrapMethodEntry;",
                    l,
                )?,
            ]);
            Ok(vec![PAYLOAD, PAYLOAD])
        }
        _ => unreachable!(),
    }
}

fn emit_constant_dispatch<R: Read + Seek>(
    class: u32,
    loadable: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    for (wrapper, unbox, unbox_desc, factory, factory_desc) in [
        (
            Builtin::Wrapper(Primitive::Int),
            "intValue",
            "()I",
            "intEntry",
            "(I)Ljava/lang/classfile/constantpool/IntegerEntry;",
        ),
        (
            Builtin::Wrapper(Primitive::Long),
            "longValue",
            "()J",
            "longEntry",
            "(J)Ljava/lang/classfile/constantpool/LongEntry;",
        ),
        (
            Builtin::Wrapper(Primitive::Float),
            "floatValue",
            "()F",
            "floatEntry",
            "(F)Ljava/lang/classfile/constantpool/FloatEntry;",
        ),
        (
            Builtin::Wrapper(Primitive::Double),
            "doubleValue",
            "()D",
            "doubleEntry",
            "(D)Ljava/lang/classfile/constantpool/DoubleEntry;",
        ),
    ] {
        let ty = l.classes.load_builtin(wrapper);
        c.push(LocalGet(1));
        l.type_test(ty, c);
        c.extend([
            If(E),
            LocalGet(0),
            LocalGet(1),
            call(wrapper, unbox, unbox_desc, l)?,
            call(CPB, factory, factory_desc, l)?,
            Return,
            End,
        ]);
    }
    let str_ty = l.classes.load_builtin(STRING);
    c.push(LocalGet(1));
    l.type_test(str_ty, c);
    c.extend([
        If(E),
        LocalGet(0),
        LocalGet(1),
        call(
            CPB,
            "stringEntry",
            "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/StringEntry;",
            l,
        )?,
        Return,
        End,
    ]);
    if loadable {
        let class_ty = l.classes.load_builtin(CLASS);
        c.push(LocalGet(1));
        l.type_test(class_ty, c);
        c.extend([
            If(E),
            LocalGet(1),
            call(CLASS, "isPrimitive", "()Z", l)?,
            If(E),
        ]);
        let descs = Builtin::ClassFileApi(class_file::Class::ConstantDescs);
        let descs_id = l.classes.load_builtin(descs);
        c.extend([
            Call(l.initialize(descs_id)),
            LocalGet(0),
            LocalGet(0),
            GlobalGet(l.object_constant(descs, "BSM_PRIMITIVE_CLASS").index),
            Call(static_call(class, list_iface(), "of", "()Ljava/util/List;", l)?),
            call(
                CPB,
                "bsmEntry",
                "(Ljava/lang/constant/DirectMethodHandleDesc;Ljava/util/List;)Ljava/lang/classfile/BootstrapMethodEntry;",
                l,
            )?,
            LocalGet(0),
            LocalGet(1),
            call(CLASS, "descriptorString", TEXT, l)?,
            GlobalGet(l.object_constant(descs, "CD_Class").index),
            call(
                CPB,
                "nameAndTypeEntry",
                "(Ljava/lang/String;Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                l,
            )?,
            call(
                CPB,
                "constantDynamicEntry",
                "(Ljava/lang/classfile/BootstrapMethodEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/ConstantDynamicEntry;",
                l,
            )?,
            Return,
            End,
            LocalGet(0),
            LocalGet(1),
            call(
                CPB,
                "classEntry",
                "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/ClassEntry;",
                l,
            )?,
            Return,
            End,
        ]);
        for (target, factory, factory_desc) in [
            (
                METHOD,
                "methodTypeEntry",
                "(Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/MethodTypeEntry;",
            ),
            (
                Builtin::MemberEntry(DirectMethodHandleDesc),
                "methodHandleEntry",
                "(Ljava/lang/constant/DirectMethodHandleDesc;)Ljava/lang/classfile/constantpool/MethodHandleEntry;",
            ),
            (
                DCD,
                "constantDynamicEntry",
                "(Ljava/lang/constant/DynamicConstantDesc;)Ljava/lang/classfile/constantpool/ConstantDynamicEntry;",
            ),
        ] {
            let ty = l.classes.load_builtin(target);
            c.push(LocalGet(1));
            l.type_test(ty, c);
            c.extend([
                If(E),
                LocalGet(0),
                LocalGet(1),
                call(CPB, factory, factory_desc, l)?,
                Return,
                End,
            ]);
        }
    }
    throw(BAD, l, c);
    Ok(vec![])
}

/// Looks up `key_local` in `this.indexMap`, or allocates a new CP index, builds the entry,
/// stores it in `this.entries` (with a trailing `null` if `wide`) and `this.indexMap`, and returns it.
fn lookup_or_insert<R: Read + Seek>(
    class: u32,
    key_local: u32,
    entry_local: u32,
    idx_local: u32,
    wide: bool,
    l: &mut Linker<R>,
    c: &mut Code,
    build: impl FnOnce(u32, &mut Linker<R>, &mut Code) -> Result<()>,
) -> Result<()> {
    let list = array_list();
    let map = hash_map();
    field(class, 1, 0, c);
    c.extend([
        LocalGet(key_local),
        call(map, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?,
        LocalTee(entry_local),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(entry_local),
        Return,
        End,
    ]);
    lookup_parent(class, false, key_local, idx_local, l, c)?;
    total_size(class, false, l, c)?;
    c.push(LocalSet(idx_local));
    build(idx_local, l, c)?;
    c.push(LocalSet(entry_local));
    field(class, 0, 0, c);
    c.extend([
        LocalGet(entry_local),
        call(list, "add", "(Ljava/lang/Object;)Z", l)?,
        Drop,
    ]);
    if wide {
        field(class, 0, 0, c);
        c.extend([
            NIL,
            call(list, "add", "(Ljava/lang/Object;)Z", l)?,
            Drop,
        ]);
    }
    field(class, 1, 0, c);
    c.extend([
        LocalGet(key_local),
        LocalGet(entry_local),
        call(
            map,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?,
        Drop,
        LocalGet(entry_local),
    ]);
    Ok(())
}

// Inside a result block, return the exact entry for either writable pool.
// This also avoids traversing cyclic dynamic constants in the parent.
fn reuse<R: Read + Seek>(
    src: u32,
    ty: u32,
    owner: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) {
    c.extend([
        LocalGet(src),
        RefTestNonNull(HeapType::Concrete(ty)),
        If(E),
    ]);
    field(ty, owner, src, c);
    c.extend([LocalGet(0), RefEq]);
    cached_parent(PoolBuilder.ty(l), l, c);
    field(ty, owner, src, c);
    c.extend([RefEq, I32Or]);
    field(ty, owner, src, c);
    c.extend([RefIsNull, I32Eqz, I32And, If(E), LocalGet(src), Br(2), End, End]);
}

fn intern_utf8<R: Read + Seek>(
    src: u32,
    dst: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let ty = PoolUtf8Entry.ty(l);
    c.push(Block(R));
    reuse(src, ty, 1, l, c);
    c.extend([
        LocalGet(0),
        LocalGet(src),
        call(UTF8_ENTRY, "stringValue", TEXT, l)?,
        call(
            CPB,
            "utf8Entry",
            "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
            l,
        )?,
        End,
        LocalSet(dst),
    ]);
    Ok(())
}

fn intern_class<R: Read + Seek>(
    src: u32,
    dst: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let ty = PoolClassEntry.ty(l);
    c.push(Block(R));
    reuse(src, ty, 1, l, c);
    c.extend([
        LocalGet(0),
        LocalGet(0),
        LocalGet(src),
        call(CLASS_ENTRY, "asInternalName", TEXT, l)?,
        call(
            CPB,
            "utf8Entry",
            "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
            l,
        )?,
        call(
            CPB,
            "classEntry",
            "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/ClassEntry;",
            l,
        )?,
        End,
        LocalSet(dst),
    ]);
    Ok(())
}

fn intern_nat<R: Read + Seek>(
    src: u32,
    dst: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let ty = ParsedNameAndTypeEntry.ty(l);
    let nat = Builtin::MemberEntry(NameAndTypeEntry);
    c.push(Block(R));
    reuse(src, ty, 2, l, c);
    c.extend([
        LocalGet(0),
        LocalGet(src),
        call(nat, "name", UTF, l)?,
        LocalGet(src),
        call(nat, "type", UTF, l)?,
        call(
            CPB,
            "nameAndTypeEntry",
            "(Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
            l,
        )?,
        End,
        LocalSet(dst),
    ]);
    Ok(())
}

fn intern_member_ref<R: Read + Seek>(
    src: u32,
    dst: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let member = Builtin::MemberEntry(MemberRefEntry);
    c.push(Block(R));
    for concrete in [
        ParsedFieldRefEntry,
        ParsedMethodRefEntry,
        ParsedInterfaceMethodRefEntry,
    ] {
        let ty = concrete.ty(l);
        reuse(src, ty, 2, l, c);
    }
    let field_if = l.classes.load_builtin(Builtin::MemberEntry(FieldRefEntry));
    let iface_if = l
        .classes
        .load_builtin(Builtin::MemberEntry(InterfaceMethodRefEntry));
    c.push(LocalGet(src));
    l.type_test(field_if, c);
    c.extend([
        If(R),
        LocalGet(0),
        LocalGet(src),
        call(
            member,
            "owner",
            "()Ljava/lang/classfile/constantpool/ClassEntry;",
            l,
        )?,
        LocalGet(src),
        call(member, "nameAndType", NAT, l)?,
        call(
            CPB,
            "fieldRefEntry",
            "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/FieldRefEntry;",
            l,
        )?,
        Else,
        LocalGet(src),
    ]);
    l.type_test(iface_if, c);
    c.extend([
        If(R),
        LocalGet(0),
        LocalGet(src),
        call(
            member,
            "owner",
            "()Ljava/lang/classfile/constantpool/ClassEntry;",
            l,
        )?,
        LocalGet(src),
        call(member, "nameAndType", NAT, l)?,
        call(
            CPB,
            "interfaceMethodRefEntry",
            "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/InterfaceMethodRefEntry;",
            l,
        )?,
        Else,
        LocalGet(0),
        LocalGet(src),
        call(
            member,
            "owner",
            "()Ljava/lang/classfile/constantpool/ClassEntry;",
            l,
        )?,
        LocalGet(src),
        call(member, "nameAndType", NAT, l)?,
        call(
            CPB,
            "methodRefEntry",
            "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/MethodRefEntry;",
            l,
        )?,
        End,
        End,
        End,
        LocalSet(dst),
    ]);
    Ok(())
}

fn intern_mh<R: Read + Seek>(
    src: u32,
    dst: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let ty = ParsedMethodHandleEntry.ty(l);
    let mh = Builtin::MemberEntry(MethodHandleEntry);
    c.push(Block(R));
    reuse(src, ty, 2, l, c);
    c.extend([
        LocalGet(0),
        LocalGet(src),
        call(mh, "kind", "()I", l)?,
        LocalGet(src),
        call(
            mh,
            "reference",
            "()Ljava/lang/classfile/constantpool/MemberRefEntry;",
            l,
        )?,
        call(
            CPB,
            "methodHandleEntry",
            "(ILjava/lang/classfile/constantpool/MemberRefEntry;)Ljava/lang/classfile/constantpool/MethodHandleEntry;",
            l,
        )?,
        End,
        LocalSet(dst),
    ]);
    Ok(())
}

fn intern_bsm<R: Read + Seek>(
    src: u32,
    dst: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let ty = ParsedBootstrapMethodEntry.ty(l);
    let bsm = Builtin::MemberEntry(BootstrapMethodEntry);
    c.push(Block(R));
    reuse(src, ty, 2, l, c);
    c.extend([
        LocalGet(0),
        LocalGet(src),
        call(
            bsm,
            "bootstrapMethod",
            "()Ljava/lang/classfile/constantpool/MethodHandleEntry;",
            l,
        )?,
        LocalGet(src),
        call(bsm, "arguments", "()Ljava/util/List;", l)?,
        call(
            CPB,
            "bsmEntry",
            "(Ljava/lang/classfile/constantpool/MethodHandleEntry;Ljava/util/List;)Ljava/lang/classfile/BootstrapMethodEntry;",
            l,
        )?,
        End,
        LocalSet(dst),
    ]);
    Ok(())
}

fn intern_loadable<R: Read + Seek>(
    src: u32,
    dst: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.push(Block(R));
    for (concrete, pool_slot) in [
        (PoolClassEntry, 1u32),
        (PoolIntegerEntry, 1),
        (PoolFloatEntry, 1),
        (PoolLongEntry, 1),
        (PoolDoubleEntry, 1),
        (PoolStringEntry, 1),
        (ParsedMethodTypeEntry, 1),
        (ParsedMethodHandleEntry, 2),
        (ParsedConstantDynamicEntry, 2),
    ] {
        let ty = concrete.ty(l);
        reuse(src, ty, pool_slot, l, c);
    }
    c.extend([
        LocalGet(0),
        LocalGet(src),
        call(
            LOADABLE,
            "constantValue",
            "()Ljava/lang/constant/ConstantDesc;",
            l,
        )?,
        call(
            CPB,
            "loadableConstantEntry",
            "(Ljava/lang/constant/ConstantDesc;)Ljava/lang/classfile/constantpool/LoadableConstantEntry;",
            l,
        )?,
        End,
        LocalSet(dst),
    ]);
    Ok(())
}

fn emit_single_utf8<R: Read + Seek>(
    tag_prefix: &str,
    target: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0 = this, 1 = Utf8Entry
    // locals: 2 = local_utf8, 3 = key, 4 = entry, 5 = idx
    nonnull(1, l, c);
    intern_utf8(1, 2, l, c)?;
    c.extend([
        Call(concat::word(tag_prefix, l)),
        LocalGet(2),
        call(POOL_ENTRY, "index", "()I", l)?,
    ]);
    int_to_string(class, l, c)?;
    c.extend([Call(l.concatenate_strings(2)), LocalSet(3)]);
    lookup_or_insert(class, 3, 4, 5, false, l, c, |idx, l, c| {
        c.extend([
            LocalGet(2),
            LocalGet(0),
            LocalGet(idx),
            StructNew(target.ty(l)),
        ]);
        Ok(())
    })?;
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, INT])
}

fn emit_member_ref<R: Read + Seek>(
    tag_prefix: &str,
    target: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0 = this, 1 = ClassEntry, 2 = NameAndTypeEntry
    // locals: 3 = local_cls, 4 = local_nat, 5 = key, 6 = entry, 7 = idx
    nonnull(1, l, c);
    nonnull(2, l, c);
    intern_class(1, 3, l, c)?;
    intern_nat(2, 4, l, c)?;
    c.extend([
        Call(concat::word(tag_prefix, l)),
        LocalGet(3),
        call(POOL_ENTRY, "index", "()I", l)?,
    ]);
    int_to_string(class, l, c)?;
    c.extend([
        Call(concat::word(":", l)),
        LocalGet(4),
        call(POOL_ENTRY, "index", "()I", l)?,
    ]);
    int_to_string(class, l, c)?;
    c.extend([Call(l.concatenate_strings(4)), LocalSet(5)]);
    lookup_or_insert(class, 5, 6, 7, false, l, c, |idx, l, c| {
        c.extend([
            LocalGet(3),
            LocalGet(4),
            LocalGet(0),
            LocalGet(idx),
            StructNew(target.ty(l)),
        ]);
        Ok(())
    })?;
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT])
}

fn emit_dynamic<R: Read + Seek>(
    tag_prefix: &str,
    target: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // params: 0 = this, 1 = BootstrapMethodEntry, 2 = NameAndTypeEntry
    // locals: 3 = local_bsm, 4 = local_nat, 5 = key, 6 = entry, 7 = idx, 8 = bsm_idx
    let bsm_if = Builtin::MemberEntry(BootstrapMethodEntry);
    nonnull(1, l, c);
    nonnull(2, l, c);
    intern_bsm(1, 3, l, c)?;
    intern_nat(2, 4, l, c)?;
    c.extend([
        LocalGet(3),
        call(bsm_if, "bsmIndex", "()I", l)?,
        LocalSet(8),
        Call(concat::word(tag_prefix, l)),
        LocalGet(8),
    ]);
    int_to_string(class, l, c)?;
    c.extend([
        Call(concat::word(":", l)),
        LocalGet(4),
        call(POOL_ENTRY, "index", "()I", l)?,
    ]);
    int_to_string(class, l, c)?;
    c.extend([Call(l.concatenate_strings(4)), LocalSet(5)]);
    lookup_or_insert(class, 5, 6, 7, false, l, c, |idx, l, c| {
        c.extend([
            LocalGet(4),
            LocalGet(3),
            LocalGet(0),
            LocalGet(8),
            LocalGet(idx),
            StructNew(target.ty(l)),
        ]);
        Ok(())
    })?;
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, INT])
}

fn emit_builder<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let list = array_list();
    match (m.name, m.desc) {
        ("size", "()I") | ("bootstrapMethodCount", "()I") => {
            total_size(class, m.name == "bootstrapMethodCount", l, c)?;
            Ok(vec![])
        }
        ("entryByIndex", "(I)Ljava/lang/classfile/constantpool/PoolEntry;") => {
            indexed_entry(class, false, l, c)
        }
        (
            "entryByIndex",
            "(ILjava/lang/Class;)Ljava/lang/classfile/constantpool/PoolEntry;",
        ) => {
            c.extend([
                LocalGet(0),
                LocalGet(1),
                call(
                    Builtin::MemberEntry(ConstantPool),
                    "entryByIndex",
                    "(I)Ljava/lang/classfile/constantpool/PoolEntry;",
                    l,
                )?,
                LocalSet(3),
            ]);
            nonnull(2, l, c);
            c.extend([
                LocalGet(2),
                LocalGet(3),
                call(Builtin::Class, "isInstance", "(Ljava/lang/Object;)Z", l)?,
                I32Eqz,
                If(E),
            ]);
            throw(CPE, l, c);
            c.extend([End, LocalGet(3)]);
            Ok(vec![PAYLOAD])
        }
        ("bootstrapMethodEntry", "(I)Ljava/lang/classfile/BootstrapMethodEntry;") => {
            indexed_entry(class, true, l, c)
        }
        ("canWriteDirect", "(Ljava/lang/classfile/constantpool/ConstantPool;)Z") => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(BlockType::Result(INT)),
                I32Const(1),
                Else,
            ]);
            cached_parent(class, l, c);
            c.extend([LocalGet(1), RefEq, End]);
            Ok(vec![])
        }
        (
            "utf8Entry",
            "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;",
        ) => {
            // params: 0 = this, 1 = String; locals: 2 = key, 3 = entry, 4 = idx
            nonnull(1, l, c);
            c.extend([
                Call(concat::word("1:", l)),
                LocalGet(1),
                Call(l.concatenate_strings(2)),
                LocalSet(2),
            ]);
            lookup_or_insert(class, 2, 3, 4, false, l, c, |idx, l, c| {
                c.extend([
                    LocalGet(1),
                    LocalGet(0),
                    LocalGet(idx),
                    StructNew(PoolUtf8Entry.ty(l)),
                ]);
                Ok(())
            })?;
            Ok(vec![PAYLOAD, PAYLOAD, INT])
        }
        (
            "classEntry",
            "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/ClassEntry;",
        ) => emit_single_utf8("7:", PoolClassEntry, class, l, c),
        (
            "stringEntry",
            "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/StringEntry;",
        ) => emit_single_utf8("8:", PoolStringEntry, class, l, c),
        (
            "methodTypeEntry",
            "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/MethodTypeEntry;",
        ) => emit_single_utf8("16:", ParsedMethodTypeEntry, class, l, c),
        (
            "methodTypeEntry",
            "(Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/MethodTypeEntry;",
        ) => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(0),
                LocalGet(0),
                LocalGet(1),
                call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?,
                call(
                    CPB,
                    "methodTypeEntry",
                    "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/MethodTypeEntry;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        (
            "moduleEntry",
            "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/ModuleEntry;",
        ) => emit_single_utf8("19:", ParsedModuleEntry, class, l, c),
        (
            "packageEntry",
            "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/PackageEntry;",
        ) => emit_single_utf8("20:", ParsedPackageEntry, class, l, c),
        (
            "nameAndTypeEntry",
            "(Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
        ) => {
            // params: 0 = this, 1 = name, 2 = type
            // locals: 3 = u1, 4 = u2, 5 = key, 6 = entry, 7 = idx
            nonnull(1, l, c);
            nonnull(2, l, c);
            intern_utf8(1, 3, l, c)?;
            intern_utf8(2, 4, l, c)?;
            c.extend([
                Call(concat::word("12:", l)),
                LocalGet(3),
                call(POOL_ENTRY, "index", "()I", l)?,
            ]);
            int_to_string(class, l, c)?;
            c.extend([
                Call(concat::word(":", l)),
                LocalGet(4),
                call(POOL_ENTRY, "index", "()I", l)?,
            ]);
            int_to_string(class, l, c)?;
            c.extend([Call(l.concatenate_strings(4)), LocalSet(5)]);
            lookup_or_insert(class, 5, 6, 7, false, l, c, |idx, l, c| {
                c.extend([
                    LocalGet(3),
                    LocalGet(4),
                    LocalGet(0),
                    LocalGet(idx),
                    StructNew(ParsedNameAndTypeEntry.ty(l)),
                ]);
                Ok(())
            })?;
            Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT])
        }
        (
            "fieldRefEntry",
            "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/FieldRefEntry;",
        ) => emit_member_ref("9:", ParsedFieldRefEntry, class, l, c),
        (
            "methodRefEntry",
            "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/MethodRefEntry;",
        ) => emit_member_ref("10:", ParsedMethodRefEntry, class, l, c),
        (
            "interfaceMethodRefEntry",
            "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/InterfaceMethodRefEntry;",
        ) => emit_member_ref("11:", ParsedInterfaceMethodRefEntry, class, l, c),
        (
            "methodHandleEntry",
            "(ILjava/lang/classfile/constantpool/MemberRefEntry;)Ljava/lang/classfile/constantpool/MethodHandleEntry;",
        ) => {
            // params: 0 = this, 1 = refKind (INT), 2 = MemberRefEntry
            // locals: 3 = local_ref, 4 = key, 5 = entry, 6 = idx
            nonnull(2, l, c);
            c.extend([
                LocalGet(1),
                I32Const(1),
                I32LtS,
                LocalGet(1),
                I32Const(9),
                I32GtS,
                I32Or,
                If(E),
            ]);
            throw(BAD, l, c);
            c.push(End);
            intern_member_ref(2, 3, l, c)?;
            c.extend([Call(concat::word("15:", l)), LocalGet(1)]);
            int_to_string(class, l, c)?;
            c.extend([
                Call(concat::word(":", l)),
                LocalGet(3),
                call(POOL_ENTRY, "index", "()I", l)?,
            ]);
            int_to_string(class, l, c)?;
            c.extend([Call(l.concatenate_strings(4)), LocalSet(4)]);
            lookup_or_insert(class, 4, 5, 6, false, l, c, |idx, l, c| {
                c.extend([
                    LocalGet(1),
                    LocalGet(3),
                    LocalGet(0),
                    LocalGet(idx),
                    StructNew(ParsedMethodHandleEntry.ty(l)),
                ]);
                Ok(())
            })?;
            Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, INT])
        }
        (
            "invokeDynamicEntry",
            "(Ljava/lang/classfile/BootstrapMethodEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/InvokeDynamicEntry;",
        ) => emit_dynamic("18:", ParsedInvokeDynamicEntry, class, l, c),
        (
            "constantDynamicEntry",
            "(Ljava/lang/classfile/BootstrapMethodEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/ConstantDynamicEntry;",
        ) => emit_dynamic("17:", ParsedConstantDynamicEntry, class, l, c),
        ("intEntry", "(I)Ljava/lang/classfile/constantpool/IntegerEntry;") => {
            // params: 0 = this, 1 = int; locals: 2 = key, 3 = entry, 4 = idx
            c.extend([Call(concat::word("3:", l)), LocalGet(1)]);
            int_to_string(class, l, c)?;
            c.extend([Call(l.concatenate_strings(2)), LocalSet(2)]);
            lookup_or_insert(class, 2, 3, 4, false, l, c, |idx, l, c| {
                c.extend([
                    LocalGet(1),
                    LocalGet(0),
                    LocalGet(idx),
                    StructNew(PoolIntegerEntry.ty(l)),
                ]);
                Ok(())
            })?;
            Ok(vec![PAYLOAD, PAYLOAD, INT])
        }
        ("floatEntry", "(F)Ljava/lang/classfile/constantpool/FloatEntry;") => {
            c.extend([Call(concat::word("4:", l)), LocalGet(1), I32ReinterpretF32]);
            int_to_string(class, l, c)?;
            c.extend([Call(l.concatenate_strings(2)), LocalSet(2)]);
            lookup_or_insert(class, 2, 3, 4, false, l, c, |idx, l, c| {
                c.extend([
                    LocalGet(1),
                    LocalGet(0),
                    LocalGet(idx),
                    StructNew(PoolFloatEntry.ty(l)),
                ]);
                Ok(())
            })?;
            Ok(vec![PAYLOAD, PAYLOAD, INT])
        }
        ("longEntry", "(J)Ljava/lang/classfile/constantpool/LongEntry;") => {
            c.extend([Call(concat::word("5:", l)), LocalGet(1)]);
            long_to_string(class, l, c)?;
            c.extend([Call(l.concatenate_strings(2)), LocalSet(2)]);
            lookup_or_insert(class, 2, 3, 4, true, l, c, |idx, l, c| {
                c.extend([
                    LocalGet(1),
                    LocalGet(0),
                    LocalGet(idx),
                    StructNew(PoolLongEntry.ty(l)),
                ]);
                Ok(())
            })?;
            Ok(vec![PAYLOAD, PAYLOAD, INT])
        }
        ("doubleEntry", "(D)Ljava/lang/classfile/constantpool/DoubleEntry;") => {
            c.extend([Call(concat::word("6:", l)), LocalGet(1), I64ReinterpretF64]);
            long_to_string(class, l, c)?;
            c.extend([Call(l.concatenate_strings(2)), LocalSet(2)]);
            lookup_or_insert(class, 2, 3, 4, true, l, c, |idx, l, c| {
                c.extend([
                    LocalGet(1),
                    LocalGet(0),
                    LocalGet(idx),
                    StructNew(PoolDoubleEntry.ty(l)),
                ]);
                Ok(())
            })?;
            Ok(vec![PAYLOAD, PAYLOAD, INT])
        }
        (
            "bsmEntry",
            "(Ljava/lang/classfile/constantpool/MethodHandleEntry;Ljava/util/List;)Ljava/lang/classfile/BootstrapMethodEntry;",
        ) => {
            // params: 0 = this, 1 = mh, 2 = args List
            // locals: 3 = local_mh, 4 = ArrayList, 5 = Iterator, 6 = raw_arg, 7 = interned_arg,
            //         8 = TextBuilder, 9 = key, 10 = bsm_entry, 11 = bsm_idx
            let map = hash_map();
            let list_if = list_iface();
            let iter = contract("java/util/Iterator");
            nonnull(1, l, c);
            nonnull(2, l, c);
            intern_mh(1, 3, l, c)?;
            new_default(list, 4, l, c)?;
            let tb = TextBuilder::start(8, l, c)?;
            let mut prefix = vec![LocalGet(3), call(POOL_ENTRY, "index", "()I", l)?];
            int_to_string(class, l, &mut prefix)?;
            tb.append(prefix, c);
            tb.append([Call(concat::word(":", l))], c);
            c.extend([
                LocalGet(2),
                call(list_if, "iterator", "()Ljava/util/Iterator;", l)?,
                LocalSet(5),
                Block(E),
                Loop(E),
                LocalGet(5),
                call(iter, "hasNext", "()Z", l)?,
                I32Eqz,
                BrIf(1),
                LocalGet(5),
                call(iter, "next", "()Ljava/lang/Object;", l)?,
                LocalSet(6),
            ]);
            nonnull(6, l, c);
            intern_loadable(6, 7, l, c)?;
            c.extend([
                LocalGet(4),
                LocalGet(7),
                call(list, "add", "(Ljava/lang/Object;)Z", l)?,
                Drop,
            ]);
            let mut idx_str = vec![LocalGet(7), call(POOL_ENTRY, "index", "()I", l)?];
            int_to_string(class, l, &mut idx_str)?;
            tb.append(idx_str, c);
            tb.append([Call(concat::word(",", l))], c);
            c.extend([Br(0), End, End]);
            tb.finish(c);
            c.push(LocalSet(9));
            field(class, 3, 0, c);
            c.extend([
                LocalGet(9),
                call(map, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?,
                LocalTee(10),
                RefIsNull,
                I32Eqz,
                If(E),
                LocalGet(10),
                Return,
                End,
            ]);
            lookup_parent(class, true, 9, 11, l, c)?;
            total_size(class, true, l, c)?;
            c.push(LocalSet(11));
            c.extend([
                LocalGet(3),
                LocalGet(4),
                Call(static_call(
                    class,
                    contract("java/util/Collections"),
                    "unmodifiableList",
                    "(Ljava/util/List;)Ljava/util/List;",
                    l,
                )?),
                LocalGet(0),
                LocalGet(11),
                StructNew(ParsedBootstrapMethodEntry.ty(l)),
                LocalSet(10),
            ]);
            field(class, 2, 0, c);
            c.extend([
                LocalGet(10),
                call(list, "add", "(Ljava/lang/Object;)Z", l)?,
                Drop,
            ]);
            field(class, 3, 0, c);
            c.extend([
                LocalGet(9),
                LocalGet(10),
                call(
                    map,
                    "put",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?,
                Drop,
                LocalGet(10),
            ]);
            Ok(vec![
                PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT,
            ])
        }
        _ => unreachable!(),
    }
}
