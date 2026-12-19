//! Constant pool entries, ConstantPoolException, ConstantPool.iterator(), and dynamic entry symbols.
use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    Code,
    boxing::Primitive,
    class_file::constants::ARRAY_ARGUMENTS,
    documents::cast,
    opcodes,
};
use W::*;

const E: BlockType = BlockType::Empty;
const R: BlockType = BlockType::Result(PAYLOAD);
const UTF8_ENTRY: Builtin = Builtin::ClassFileApi(class_file::Class::Utf8Entry);
const CLASS_ENTRY: Builtin = Builtin::ClassFileApi(class_file::Class::ClassEntry);
const POOL_ENTRY: Builtin = Builtin::ClassFileApi(class_file::Class::PoolEntry);
const LOADABLE: Builtin = Builtin::ClassFileApi(class_file::Class::LoadableConstantEntry);
const HANDLE_KIND: Builtin = Builtin::ClassFileApi(class_file::Class::HandleKind);
const TYPE_KIND: Builtin = Builtin::Opcodes(opcodes::Class::TypeKind);
const INT_ENTRY: Builtin = Builtin::ClassFileApi(class_file::Class::LiteralEntry(1));
const LONG_ENTRY: Builtin = Builtin::ClassFileApi(class_file::Class::LiteralEntry(2));
const FLOAT_ENTRY: Builtin = Builtin::ClassFileApi(class_file::Class::LiteralEntry(3));
const DOUBLE_ENTRY: Builtin = Builtin::ClassFileApi(class_file::Class::LiteralEntry(4));
const STRING_ENTRY: Builtin = Builtin::ClassFileApi(class_file::Class::LiteralEntry(5));

fn type_kind<R: Read + Seek>(name: &str, l: &mut Linker<R>, c: &mut Code) {
    let ty = l.builtin_instance(TYPE_KIND);
    c.extend([
        Call(l.initialize(ty)),
        GlobalGet(l.object_constant(TYPE_KIND, name).index),
    ]);
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match m.owner {
        ConstantPoolException => emit_exception(m, class, l, c),
        ConstantPool => {
            // default iterator()Ljava/util/Iterator;
            c.extend([
                LocalGet(0),
                I32Const(1),
                StructNew(PoolIterator.ty(l)),
            ]);
            Ok(vec![])
        }
        PoolIterator => emit_iterator(m, class, l, c),
        MethodTypeEntry => {
            // default constantValue()
            c.extend([
                LocalGet(0),
                call(
                    Builtin::MemberEntry(MethodTypeEntry),
                    "asSymbol",
                    "()Ljava/lang/constant/MethodTypeDesc;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        ConstantDynamicEntry => emit_const_dynamic_iface(m, class, l, c),
        InvokeDynamicEntry if m.name == "asSymbol" => emit_indy_as_symbol(class, l, c),
        PoolUtf8Entry => emit_utf8(m, class, l, c),
        PoolClassEntry => emit_class_entry(m, class, l, c),
        PoolIntegerEntry | PoolFloatEntry | PoolLongEntry | PoolDoubleEntry => {
            emit_primitive_entry(m, class, l, c)
        }
        PoolStringEntry => emit_string_entry(m, class, l, c),
        ParsedMethodTypeEntry => emit_method_type(m, class, l, c),
        ParsedModuleEntry => emit_module_or_package(m, class, true, l, c),
        ParsedPackageEntry => emit_module_or_package(m, class, false, l, c),
        ParsedMethodHandleEntry => emit_method_handle(m, class, l, c),
        ParsedBootstrapMethodEntry => emit_bsm_entry(m, class, l, c),
        ParsedConstantDynamicEntry | ParsedInvokeDynamicEntry => emit_dynamic_entry(m, class, l, c),
        ParsedNameAndTypeEntry => emit_nat_entry(m, class, l, c),
        ParsedFieldRefEntry | ParsedMethodRefEntry | ParsedInterfaceMethodRefEntry => {
            emit_member_ref_entry(m, class, l, c)
        }
        _ => unreachable!(),
    }
}

fn emit_exception<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let parent = l.classes.load_builtin(Builtin::IllegalArgumentException);
    let reference = MethodRef {
        class: "java/lang/IllegalArgumentException".into(),
        name: "<init>".into(),
        descriptor: m.desc.into(),
    };
    let ctor = l
        .construct(class, &reference, parent, class)?
        .expect("IllegalArgumentException constructor");
    c.push(LocalGet(0));
    match m.desc {
        "()V" => {}
        "(Ljava/lang/String;)V" | "(Ljava/lang/Throwable;)V" => c.push(LocalGet(1)),
        "(Ljava/lang/String;Ljava/lang/Throwable;)V" => c.extend([LocalGet(1), LocalGet(2)]),
        _ => unreachable!(),
    }
    c.push(Call(ctor));
    Ok(vec![])
}

fn emit_iterator<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let cp = Builtin::MemberEntry(ConstantPool);
    match m.name {
        "hasNext" => {
            field(class, 1, 0, c);
            field(class, 0, 0, c);
            c.extend([call(cp, "size", "()I", l)?, I32LtS]);
            Ok(vec![])
        }
        "next" => {
            field(class, 1, 0, c);
            c.push(LocalTee(1));
            field(class, 0, 0, c);
            c.extend([call(cp, "size", "()I", l)?, I32GeS, If(E)]);
            throw(Builtin::NoSuchElementException, l, c);
            c.push(End);
            field(class, 0, 0, c);
            c.extend([
                LocalGet(1),
                call(
                    cp,
                    "entryByIndex",
                    "(I)Ljava/lang/classfile/constantpool/PoolEntry;",
                    l,
                )?,
                LocalSet(2),
                LocalGet(0),
                cast(class),
                LocalGet(1),
                LocalGet(2),
                call(POOL_ENTRY, "width", "()I", l)?,
                I32Add,
                StructSet {
                    struct_type_index: class,
                    field_index: 1,
                },
                LocalGet(2),
            ]);
            Ok(vec![INT, PAYLOAD])
        }
        _ => unreachable!(),
    }
}

/// Extracts bootstrap entry (local `bsm`) and maps `bsm.arguments()` into a `ConstantDesc[]` (local `arr`).
fn extract_bsm_args<R: Read + Seek>(
    bsm: u32,
    list: u32,
    arr: u32,
    len: u32,
    idx: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let list_ty = contract("java/util/List");
    let desc_arr = l.classes.load("[Ljava/lang/constant/ConstantDesc;")?;
    c.extend([
        LocalGet(0),
        call(
            Builtin::MemberEntry(DynamicConstantPoolEntry),
            "bootstrap",
            "()Ljava/lang/classfile/BootstrapMethodEntry;",
            l,
        )?,
        LocalTee(bsm),
        call(
            Builtin::MemberEntry(BootstrapMethodEntry),
            "arguments",
            "()Ljava/util/List;",
            l,
        )?,
        LocalTee(list),
        call(list_ty, "size", "()I", l)?,
        LocalTee(len),
        ArrayNewDefault(desc_arr),
        LocalSet(arr),
        Block(E),
        Loop(E),
        LocalGet(idx),
        LocalGet(len),
        I32GeU,
        BrIf(1),
        LocalGet(arr),
        cast(desc_arr),
        LocalGet(idx),
        LocalGet(list),
        LocalGet(idx),
        call(list_ty, "get", "(I)Ljava/lang/Object;", l)?,
        call(
            LOADABLE,
            "constantValue",
            "()Ljava/lang/constant/ConstantDesc;",
            l,
        )?,
        ArraySet(desc_arr),
        LocalGet(idx),
        I32Const(1),
        I32Add,
        LocalSet(idx),
        Br(0),
        End,
        End,
    ]);
    Ok(())
}

fn emit_const_dynamic_iface<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let cde = Builtin::MemberEntry(ConstantDynamicEntry);
    match m.name {
        "typeSymbol" => {
            c.extend([
                LocalGet(0),
                call(Builtin::MemberEntry(DynamicConstantPoolEntry), "type", UTF, l)?,
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                Call(static_call(
                    class,
                    CLASS,
                    "ofDescriptor",
                    "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
                    l,
                )?),
            ]);
            Ok(vec![])
        }
        "constantValue" => {
            c.extend([
                LocalGet(0),
                call(
                    cde,
                    "asSymbol",
                    "()Ljava/lang/constant/DynamicConstantDesc;",
                    l,
                )?,
            ]);
            Ok(vec![])
        }
        "typeKind" => {
            c.extend([
                LocalGet(0),
                call(cde, "typeSymbol", "()Ljava/lang/constant/ClassDesc;", l)?,
                Call(static_call(
                    class,
                    TYPE_KIND,
                    "from",
                    "(Ljava/lang/invoke/TypeDescriptor$OfField;)Ljava/lang/classfile/TypeKind;",
                    l,
                )?),
            ]);
            Ok(vec![])
        }
        "asSymbol" => {
            extract_bsm_args(1, 2, 3, 4, 5, l, c)?;
            c.extend([
                LocalGet(0),
                call(Builtin::MemberEntry(DynamicConstantPoolEntry), "name", UTF, l)?,
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                LocalGet(0),
                call(cde, "typeSymbol", "()Ljava/lang/constant/ClassDesc;", l)?,
                LocalGet(1),
                call(
                    Builtin::MemberEntry(BootstrapMethodEntry),
                    "bootstrapMethod",
                    "()Ljava/lang/classfile/constantpool/MethodHandleEntry;",
                    l,
                )?,
                call(
                    Builtin::MemberEntry(MethodHandleEntry),
                    "asSymbol",
                    "()Ljava/lang/constant/DirectMethodHandleDesc;",
                    l,
                )?,
                LocalGet(3),
                I32Const(ARRAY_ARGUMENTS),
                StructNew(DynamicConstantSymbol.ty(l)),
            ]);
            Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, INT, INT])
        }
        _ => unreachable!(),
    }
}

fn emit_indy_as_symbol<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    extract_bsm_args(1, 2, 3, 4, 5, l, c)?;
    c.extend([
        LocalGet(1),
        call(
            Builtin::MemberEntry(BootstrapMethodEntry),
            "bootstrapMethod",
            "()Ljava/lang/classfile/constantpool/MethodHandleEntry;",
            l,
        )?,
        call(
            Builtin::MemberEntry(MethodHandleEntry),
            "asSymbol",
            "()Ljava/lang/constant/DirectMethodHandleDesc;",
            l,
        )?,
        LocalGet(0),
        call(Builtin::MemberEntry(DynamicConstantPoolEntry), "name", UTF, l)?,
        call(UTF8_ENTRY, "stringValue", TEXT, l)?,
        LocalGet(0),
        call(
            Builtin::MemberEntry(InvokeDynamicEntry),
            "typeSymbol",
            "()Ljava/lang/constant/MethodTypeDesc;",
            l,
        )?,
        LocalGet(3),
        Call(static_call(
            class,
            Builtin::MemberEntry(DynamicCallSiteDesc),
            "of",
            "(Ljava/lang/constant/DirectMethodHandleDesc;Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;[Ljava/lang/constant/ConstantDesc;)Ljava/lang/constant/DynamicCallSiteDesc;",
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, INT, INT])
}

fn emit_utf8<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match m.name {
        "stringValue" | "toString" | "constantValue" => field(class, 0, 0, c),
        "constantPool" => field(class, 1, 0, c),
        "index" => field(class, 2, 0, c),
        "tag" => c.push(I32Const(1)),
        "width" => c.push(I32Const(1)),
        "equalsString" => {
            nonnull(1, l, c);
            field(class, 0, 0, c);
            c.extend([LocalGet(1), Call(l.string_equals())]);
        }
        "length" => {
            field(class, 0, 0, c);
            c.push(call(STRING, "length", "()I", l)?);
        }
        "charAt" => {
            field(class, 0, 0, c);
            c.extend([LocalGet(1), call(STRING, "charAt", "(I)C", l)?]);
        }
        "subSequence" => {
            field(class, 0, 0, c);
            c.extend([
                LocalGet(1),
                LocalGet(2),
                call(STRING, "subSequence", "(II)Ljava/lang/CharSequence;", l)?,
            ]);
        }
        "isFieldType" => {
            nonnull(1, l, c);
            field(class, 0, 0, c);
            c.extend([
                LocalGet(1),
                call(CLASS, "descriptorString", TEXT, l)?,
                Call(l.string_equals()),
            ]);
        }
        "isMethodType" => {
            nonnull(1, l, c);
            field(class, 0, 0, c);
            c.extend([
                LocalGet(1),
                call(METHOD, "descriptorString", TEXT, l)?,
                Call(l.string_equals()),
            ]);
        }
        "equals" => {
            let expected = l.classes.load_builtin(UTF8_ENTRY);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(E),
                I32Const(1),
                Return,
                End,
                LocalGet(1),
            ]);
            l.type_test(expected, c);
            c.push(If(BlockType::Result(INT)));
            field(class, 0, 0, c);
            c.extend([
                LocalGet(1),
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                Call(l.string_equals()),
                Else,
                I32Const(0),
                End,
            ]);
        }
        "hashCode" => {
            field(class, 0, 0, c);
            c.push(call(STRING, "hashCode", "()I", l)?);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn emit_class_entry<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match m.name {
        "name" => field(class, 0, 0, c),
        "constantPool" => field(class, 1, 0, c),
        "index" => field(class, 2, 0, c),
        "tag" => c.push(I32Const(7)),
        "width" => c.push(I32Const(1)),
        "typeKind" => type_kind("REFERENCE", l, c),
        "asInternalName" => {
            field(class, 0, 0, c);
            c.push(call(UTF8_ENTRY, "stringValue", TEXT, l)?);
        }
        "asSymbol" => {
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                LocalTee(1),
                call(STRING, "length", "()I", l)?,
                If(R),
                LocalGet(1),
                I32Const(0),
                call(STRING, "charAt", "(I)C", l)?,
                I32Const(91), // '['
                I32Eq,
                If(R),
                LocalGet(1),
                Call(static_call(
                    class,
                    CLASS,
                    "ofDescriptor",
                    "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
                    l,
                )?),
                Else,
                LocalGet(1),
                Call(static_call(
                    class,
                    CLASS,
                    "ofInternalName",
                    "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
                    l,
                )?),
                End,
                Else,
                LocalGet(1),
                Call(static_call(
                    class,
                    CLASS,
                    "ofInternalName",
                    "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
                    l,
                )?),
                End,
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "constantValue" => {
            c.extend([
                LocalGet(0),
                call(CLASS_ENTRY, "asSymbol", "()Ljava/lang/constant/ClassDesc;", l)?,
            ]);
        }
        "matches" => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(1),
                call(CLASS, "isPrimitive", "()Z", l)?,
                If(E),
                I32Const(0),
                Return,
                End,
            ]);
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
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
                Call(l.string_equals()),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "equals" => {
            let expected = l.classes.load_builtin(CLASS_ENTRY);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(E),
                I32Const(1),
                Return,
                End,
                LocalGet(1),
            ]);
            l.type_test(expected, c);
            c.push(If(BlockType::Result(INT)));
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                LocalGet(1),
                call(CLASS_ENTRY, "asInternalName", TEXT, l)?,
                Call(l.string_equals()),
                Else,
                I32Const(0),
                End,
            ]);
        }
        "hashCode" => {
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                call(STRING, "hashCode", "()I", l)?,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn emit_primitive_entry<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match m.name {
        "intValue" | "floatValue" | "longValue" | "doubleValue" => field(class, 0, 0, c),
        "constantPool" => field(class, 1, 0, c),
        "index" => field(class, 2, 0, c),
        "tag" => c.push(I32Const(match m.owner {
            PoolIntegerEntry => 3,
            PoolFloatEntry => 4,
            PoolLongEntry => 5,
            PoolDoubleEntry => 6,
            _ => unreachable!(),
        })),
        "width" => c.push(I32Const(match m.owner {
            PoolLongEntry | PoolDoubleEntry => 2,
            _ => 1,
        })),
        "typeKind" => type_kind(
            match m.owner {
                PoolIntegerEntry => "INT",
                PoolFloatEntry => "FLOAT",
                PoolLongEntry => "LONG",
                PoolDoubleEntry => "DOUBLE",
                _ => unreachable!(),
            },
            l,
            c,
        ),
        "constantValue" => {
            let (p, desc) = match m.owner {
                PoolIntegerEntry => (Primitive::Int, "(I)Ljava/lang/Integer;"),
                PoolFloatEntry => (Primitive::Float, "(F)Ljava/lang/Float;"),
                PoolLongEntry => (Primitive::Long, "(J)Ljava/lang/Long;"),
                PoolDoubleEntry => (Primitive::Double, "(D)Ljava/lang/Double;"),
                _ => unreachable!(),
            };
            field(class, 0, 0, c);
            c.push(Call(static_call(
                class,
                Builtin::Wrapper(p),
                "valueOf",
                desc,
                l,
            )?));
        }
        "equals" => {
            let iface = match m.owner {
                PoolIntegerEntry => INT_ENTRY,
                PoolFloatEntry => FLOAT_ENTRY,
                PoolLongEntry => LONG_ENTRY,
                PoolDoubleEntry => DOUBLE_ENTRY,
                _ => unreachable!(),
            };
            let expected = l.classes.load_builtin(iface);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(E),
                I32Const(1),
                Return,
                End,
                LocalGet(1),
            ]);
            l.type_test(expected, c);
            c.push(If(BlockType::Result(INT)));
            field(class, 0, 0, c);
            match m.owner {
                PoolIntegerEntry => c.extend([
                    LocalGet(1),
                    call(INT_ENTRY, "intValue", "()I", l)?,
                    I32Eq,
                ]),
                PoolFloatEntry => c.extend([
                    I32ReinterpretF32,
                    LocalGet(1),
                    call(FLOAT_ENTRY, "floatValue", "()F", l)?,
                    I32ReinterpretF32,
                    I32Eq,
                ]),
                PoolLongEntry => c.extend([
                    LocalGet(1),
                    call(LONG_ENTRY, "longValue", "()J", l)?,
                    I64Eq,
                ]),
                PoolDoubleEntry => c.extend([
                    I64ReinterpretF64,
                    LocalGet(1),
                    call(DOUBLE_ENTRY, "doubleValue", "()D", l)?,
                    I64ReinterpretF64,
                    I64Eq,
                ]),
                _ => unreachable!(),
            }
            c.extend([Else, I32Const(0), End]);
        }
        "hashCode" => {
            field(class, 0, 0, c);
            match m.owner {
                PoolIntegerEntry => {}
                PoolFloatEntry => c.push(I32ReinterpretF32),
                PoolLongEntry => {
                    c.extend([
                        LocalTee(1),
                        LocalGet(1),
                        I64Const(32),
                        I64ShrU,
                        I64Xor,
                        I32WrapI64,
                    ]);
                    return Ok(vec![ValType::I64]);
                }
                PoolDoubleEntry => {
                    c.extend([
                        I64ReinterpretF64,
                        LocalTee(1),
                        LocalGet(1),
                        I64Const(32),
                        I64ShrU,
                        I64Xor,
                        I32WrapI64,
                    ]);
                    return Ok(vec![ValType::I64]);
                }
                _ => unreachable!(),
            }
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn emit_string_entry<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match m.name {
        "utf8" => field(class, 0, 0, c),
        "stringValue" | "constantValue" => {
            field(class, 0, 0, c);
            c.push(call(UTF8_ENTRY, "stringValue", TEXT, l)?);
        }
        "equalsString" => {
            nonnull(1, l, c);
            field(class, 0, 0, c);
            c.extend([
                LocalGet(1),
                call(UTF8_ENTRY, "equalsString", "(Ljava/lang/String;)Z", l)?,
            ]);
        }
        "constantPool" => field(class, 1, 0, c),
        "index" => field(class, 2, 0, c),
        "tag" => c.push(I32Const(8)),
        "width" => c.push(I32Const(1)),
        "typeKind" => type_kind("REFERENCE", l, c),
        "equals" => {
            let expected = l.classes.load_builtin(STRING_ENTRY);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(E),
                I32Const(1),
                Return,
                End,
                LocalGet(1),
            ]);
            l.type_test(expected, c);
            c.push(If(BlockType::Result(INT)));
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                LocalGet(1),
                call(STRING_ENTRY, "stringValue", TEXT, l)?,
                Call(l.string_equals()),
                Else,
                I32Const(0),
                End,
            ]);
        }
        "hashCode" => {
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                call(STRING, "hashCode", "()I", l)?,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn emit_method_type<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match m.name {
        "descriptor" => field(class, 0, 0, c),
        "constantPool" => field(class, 1, 0, c),
        "index" => field(class, 2, 0, c),
        "tag" => c.push(I32Const(16)),
        "width" => c.push(I32Const(1)),
        "typeKind" => type_kind("REFERENCE", l, c),
        "asSymbol" => {
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                Call(static_call(
                    class,
                    METHOD,
                    "ofDescriptor",
                    "(Ljava/lang/String;)Ljava/lang/constant/MethodTypeDesc;",
                    l,
                )?),
            ]);
        }
        "matches" => {
            nonnull(1, l, c);
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                LocalGet(1),
                call(METHOD, "descriptorString", TEXT, l)?,
                Call(l.string_equals()),
            ]);
        }
        "equals" => {
            let iface = Builtin::MemberEntry(MethodTypeEntry);
            let expected = l.classes.load_builtin(iface);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(E),
                I32Const(1),
                Return,
                End,
                LocalGet(1),
            ]);
            l.type_test(expected, c);
            c.push(If(BlockType::Result(INT)));
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                LocalGet(1),
                call(iface, "descriptor", UTF, l)?,
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                Call(l.string_equals()),
                Else,
                I32Const(0),
                End,
            ]);
        }
        "hashCode" => {
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                call(STRING, "hashCode", "()I", l)?,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn emit_module_or_package<R: Read + Seek>(
    m: Method,
    class: u32,
    is_module: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let iface = Builtin::MemberEntry(if is_module { ModuleEntry } else { PackageEntry });
    match m.name {
        "name" => field(class, 0, 0, c),
        "constantPool" => field(class, 1, 0, c),
        "index" => field(class, 2, 0, c),
        "tag" => c.push(I32Const(if is_module { 19 } else { 20 })),
        "width" => c.push(I32Const(1)),
        "asSymbol" => {
            field(class, 0, 0, c);
            let (desc_ty, factory, sig) = if is_module {
                (
                    Builtin::MemberEntry(ModuleDesc),
                    "of",
                    "(Ljava/lang/String;)Ljava/lang/constant/ModuleDesc;",
                )
            } else {
                (
                    Builtin::MemberEntry(PackageDesc),
                    "ofInternalName",
                    "(Ljava/lang/String;)Ljava/lang/constant/PackageDesc;",
                )
            };
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                Call(static_call(class, desc_ty, factory, sig, l)?),
            ]);
        }
        "matches" => {
            nonnull(1, l, c);
            field(class, 0, 0, c);
            let (desc_ty, getter) = if is_module {
                (Builtin::MemberEntry(ModuleDesc), "name")
            } else {
                (Builtin::MemberEntry(PackageDesc), "internalName")
            };
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                LocalGet(1),
                call(desc_ty, getter, TEXT, l)?,
                Call(l.string_equals()),
            ]);
        }
        "equals" => {
            let expected = l.classes.load_builtin(iface);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(E),
                I32Const(1),
                Return,
                End,
                LocalGet(1),
            ]);
            l.type_test(expected, c);
            c.push(If(BlockType::Result(INT)));
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                LocalGet(1),
                call(iface, "name", UTF, l)?,
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                Call(l.string_equals()),
                Else,
                I32Const(0),
                End,
            ]);
        }
        "hashCode" => {
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                call(STRING, "hashCode", "()I", l)?,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn emit_method_handle<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let member = Builtin::MemberEntry(MemberRefEntry);
    match m.name {
        "kind" => field(class, 0, 0, c),
        "reference" => field(class, 1, 0, c),
        "constantPool" => field(class, 2, 0, c),
        "index" => field(class, 3, 0, c),
        "tag" => c.push(I32Const(15)),
        "width" => c.push(I32Const(1)),
        "typeKind" => type_kind("REFERENCE", l, c),
        "asSymbol" => {
            let iface_ref = l
                .classes
                .load_builtin(Builtin::MemberEntry(InterfaceMethodRefEntry));
            field(class, 0, 0, c);
            field(class, 1, 0, c);
            l.type_test(iface_ref, c);
            c.push(Call(static_call(
                class,
                HANDLE_KIND,
                "valueOf",
                "(IZ)Ljava/lang/constant/DirectMethodHandleDesc$Kind;",
                l,
            )?));
            field(class, 1, 0, c);
            c.extend([
                call(
                    member,
                    "owner",
                    "()Ljava/lang/classfile/constantpool/ClassEntry;",
                    l,
                )?,
                call(CLASS_ENTRY, "asSymbol", "()Ljava/lang/constant/ClassDesc;", l)?,
            ]);
            field(class, 1, 0, c);
            c.extend([
                call(member, "name", UTF, l)?,
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
            ]);
            field(class, 1, 0, c);
            c.extend([
                call(member, "type", UTF, l)?,
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                Call(static_call(
                    class,
                    Builtin::MemberEntry(MethodHandleDesc),
                    "of",
                    "(Ljava/lang/constant/DirectMethodHandleDesc$Kind;Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/constant/DirectMethodHandleDesc;",
                    l,
                )?),
            ]);
        }
        "equals" => {
            let iface = Builtin::MemberEntry(MethodHandleEntry);
            let expected = l.classes.load_builtin(iface);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(E),
                I32Const(1),
                Return,
                End,
                LocalGet(1),
            ]);
            l.type_test(expected, c);
            c.push(If(BlockType::Result(INT)));
            field(class, 0, 0, c);
            c.extend([
                LocalGet(1),
                call(iface, "kind", "()I", l)?,
                I32Eq,
                If(BlockType::Result(INT)),
            ]);
            field(class, 1, 0, c);
            c.extend([
                LocalGet(1),
                call(
                    iface,
                    "reference",
                    "()Ljava/lang/classfile/constantpool/MemberRefEntry;",
                    l,
                )?,
                call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", l)?,
                Else,
                I32Const(0),
                End,
                Else,
                I32Const(0),
                End,
            ]);
        }
        "hashCode" => {
            field(class, 0, 0, c);
            c.extend([I32Const(31), I32Mul]);
            field(class, 1, 0, c);
            c.extend([call(Builtin::Object, "hashCode", "()I", l)?, I32Add]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn emit_bsm_entry<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match m.name {
        "bootstrapMethod" => field(class, 0, 0, c),
        "arguments" => field(class, 1, 0, c),
        "constantPool" => field(class, 2, 0, c),
        "bsmIndex" => field(class, 3, 0, c),
        "equals" => {
            let iface = Builtin::MemberEntry(BootstrapMethodEntry);
            let expected = l.classes.load_builtin(iface);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(E),
                I32Const(1),
                Return,
                End,
                LocalGet(1),
            ]);
            l.type_test(expected, c);
            c.push(If(BlockType::Result(INT)));
            field(class, 0, 0, c);
            c.extend([
                LocalGet(1),
                call(
                    iface,
                    "bootstrapMethod",
                    "()Ljava/lang/classfile/constantpool/MethodHandleEntry;",
                    l,
                )?,
                call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", l)?,
                If(BlockType::Result(INT)),
            ]);
            field(class, 1, 0, c);
            c.extend([
                LocalGet(1),
                call(iface, "arguments", "()Ljava/util/List;", l)?,
                call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", l)?,
                Else,
                I32Const(0),
                End,
                Else,
                I32Const(0),
                End,
            ]);
        }
        "hashCode" => {
            field(class, 0, 0, c);
            c.extend([
                call(Builtin::Object, "hashCode", "()I", l)?,
                I32Const(31),
                I32Mul,
            ]);
            field(class, 1, 0, c);
            c.extend([call(Builtin::Object, "hashCode", "()I", l)?, I32Add]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn emit_nullable_or_unsupported<R: Read + Seek>(
    class: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Vec<ValType> {
    field(class, slot, 0, c);
    c.extend([LocalTee(1), RefIsNull, If(E)]);
    throw(Builtin::UnsupportedOperationException, l, c);
    c.extend([End, LocalGet(1)]);
    vec![PAYLOAD]
}

fn emit_dynamic_entry<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let is_const = m.owner == ParsedConstantDynamicEntry;
    let iface = Builtin::MemberEntry(if is_const {
        ConstantDynamicEntry
    } else {
        InvokeDynamicEntry
    });
    let dyn_iface = Builtin::MemberEntry(DynamicConstantPoolEntry);
    match m.name {
        "nameAndType" => field(class, 0, 0, c),
        "bootstrap" => return Ok(emit_nullable_or_unsupported(class, 1, l, c)),
        "constantPool" => return Ok(emit_nullable_or_unsupported(class, 2, l, c)),
        "bootstrapMethodIndex" => field(class, 3, 0, c),
        "index" => field(class, 4, 0, c),
        "tag" => c.push(I32Const(if is_const { 17 } else { 18 })),
        "width" => c.push(I32Const(1)),
        "equals" => {
            let expected = l.classes.load_builtin(iface);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(E),
                I32Const(1),
                Return,
                End,
                LocalGet(1),
            ]);
            l.type_test(expected, c);
            c.push(If(BlockType::Result(INT)));
            field(class, 0, 0, c);
            c.extend([
                LocalGet(1),
                call(dyn_iface, "nameAndType", NAT, l)?,
                call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", l)?,
                If(BlockType::Result(INT)),
            ]);
            field(class, 1, 0, c);
            c.extend([RefIsNull, If(BlockType::Result(INT))]);
            field(class, 3, 0, c);
            c.extend([
                LocalGet(1),
                call(dyn_iface, "bootstrapMethodIndex", "()I", l)?,
                I32Eq,
                Else,
            ]);
            field(class, 1, 0, c);
            c.extend([
                LocalGet(1),
                call(
                    dyn_iface,
                    "bootstrap",
                    "()Ljava/lang/classfile/BootstrapMethodEntry;",
                    l,
                )?,
                call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", l)?,
                End,
                Else,
                I32Const(0),
                End,
                Else,
                I32Const(0),
                End,
            ]);
        }
        "hashCode" => {
            field(class, 1, 0, c);
            c.extend([RefIsNull, If(BlockType::Result(INT))]);
            field(class, 3, 0, c);
            c.push(Else);
            field(class, 1, 0, c);
            c.extend([call(Builtin::Object, "hashCode", "()I", l)?, End]);
            c.extend([I32Const(31), I32Mul]);
            field(class, 0, 0, c);
            c.extend([call(Builtin::Object, "hashCode", "()I", l)?, I32Add]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn emit_nat_entry<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let iface = Builtin::MemberEntry(NameAndTypeEntry);
    match m.name {
        "name" => field(class, 0, 0, c),
        "type" => field(class, 1, 0, c),
        "constantPool" => return Ok(emit_nullable_or_unsupported(class, 2, l, c)),
        "index" => field(class, 3, 0, c),
        "tag" => c.push(I32Const(12)),
        "width" => c.push(I32Const(1)),
        "equals" => {
            let expected = l.classes.load_builtin(iface);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(E),
                I32Const(1),
                Return,
                End,
                LocalGet(1),
            ]);
            l.type_test(expected, c);
            c.push(If(BlockType::Result(INT)));
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                LocalGet(1),
                call(iface, "name", UTF, l)?,
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                Call(l.string_equals()),
                If(BlockType::Result(INT)),
            ]);
            field(class, 1, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                LocalGet(1),
                call(iface, "type", UTF, l)?,
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                Call(l.string_equals()),
                Else,
                I32Const(0),
                End,
                Else,
                I32Const(0),
                End,
            ]);
        }
        "hashCode" => {
            field(class, 0, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                call(STRING, "hashCode", "()I", l)?,
                I32Const(31),
                I32Mul,
            ]);
            field(class, 1, 0, c);
            c.extend([
                call(UTF8_ENTRY, "stringValue", TEXT, l)?,
                call(STRING, "hashCode", "()I", l)?,
                I32Add,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn emit_member_ref_entry<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let iface = Builtin::MemberEntry(match m.owner {
        ParsedFieldRefEntry => FieldRefEntry,
        ParsedMethodRefEntry => MethodRefEntry,
        ParsedInterfaceMethodRefEntry => InterfaceMethodRefEntry,
        _ => unreachable!(),
    });
    let member = Builtin::MemberEntry(MemberRefEntry);
    match m.name {
        "owner" => field(class, 0, 0, c),
        "nameAndType" => field(class, 1, 0, c),
        "constantPool" => return Ok(emit_nullable_or_unsupported(class, 2, l, c)),
        "index" => field(class, 3, 0, c),
        "tag" => c.push(I32Const(match m.owner {
            ParsedFieldRefEntry => 9,
            ParsedMethodRefEntry => 10,
            ParsedInterfaceMethodRefEntry => 11,
            _ => unreachable!(),
        })),
        "width" => c.push(I32Const(1)),
        "equals" => {
            let expected = l.classes.load_builtin(iface);
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(E),
                I32Const(1),
                Return,
                End,
                LocalGet(1),
            ]);
            l.type_test(expected, c);
            c.push(If(BlockType::Result(INT)));
            field(class, 0, 0, c);
            c.extend([
                call(CLASS_ENTRY, "asInternalName", TEXT, l)?,
                LocalGet(1),
                call(
                    member,
                    "owner",
                    "()Ljava/lang/classfile/constantpool/ClassEntry;",
                    l,
                )?,
                call(CLASS_ENTRY, "asInternalName", TEXT, l)?,
                Call(l.string_equals()),
                If(BlockType::Result(INT)),
            ]);
            field(class, 1, 0, c);
            c.extend([
                LocalGet(1),
                call(member, "nameAndType", NAT, l)?,
                call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", l)?,
                Else,
                I32Const(0),
                End,
                Else,
                I32Const(0),
                End,
            ]);
        }
        "hashCode" => {
            field(class, 0, 0, c);
            c.extend([
                call(CLASS_ENTRY, "asInternalName", TEXT, l)?,
                call(STRING, "hashCode", "()I", l)?,
                I32Const(31),
                I32Mul,
            ]);
            field(class, 1, 0, c);
            c.extend([call(Builtin::Object, "hashCode", "()I", l)?, I32Add]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
