//! Direct symbolic handles keep the original lookup type, distinct from
//! the invocation type which may include a receiver or a constructor result.
use super::*;
use crate::wasm::bytecode::class_file::handles::KIND;
use crate::wasm::bytecode::language::{lookup, method_handle as mh};
use W::*;
use crate::wasm::bytecode::Code;
const E: BlockType = BlockType::Empty;
const R: BlockType = BlockType::Result(PAYLOAD);
const HANDLE: Builtin = Builtin::MemberEntry(MethodHandleDesc);
const KIND_SLOT: u32 = 0;
const OWNER: u32 = 1;
const NAME: u32 = 2;
const LOOKUP: u32 = 3;
const INVOKE: u32 = 4;
const CLASS_ARRAY: &str = "[Ljava/lang/constant/ClassDesc;";
pub(super) const FIELD: &str = "(Ljava/lang/constant/DirectMethodHandleDesc$Kind;Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/DirectMethodHandleDesc;";
pub(in crate::wasm::bytecode) const METHOD_FACTORY: &str = "(Ljava/lang/constant/DirectMethodHandleDesc$Kind;Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/constant/DirectMethodHandleDesc;";
const TYPE_FACTORY: &str = "(Ljava/lang/constant/ClassDesc;[Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/MethodTypeDesc;";
const RESOLVE: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;";
const OBJECT_EQ: &str = "(Ljava/lang/Object;)Z";

fn kind_field<Rd: Read + Seek>(n: u32, l: &mut Linker<Rd>, c: &mut Code) {
    c.extend([
        RefCastNonNull(wasm_encoder::HeapType::Concrete(
            l.classes.load_builtin(KIND),
        )),
        StructGet {
            struct_type_index: l.classes.load_builtin(KIND),
            field_index: n,
        },
    ]);
}
fn constant<Rd: Read + Seek>(ty: Builtin, name: &str, l: &mut Linker<Rd>, c: &mut Code) {
    let owner = l.classes.load_builtin(ty);
    c.extend([
        Call(l.initialize(owner)),
        GlobalGet(l.object_constant(ty, name).index),
    ]);
}
fn reject<Rd: Read + Seek>(l: &mut Linker<Rd>, c: &mut Code) {
    c.push(If(E));
    throw(BAD, l, c);
    c.push(End);
}
pub(super) fn check_name<Rd: Read + Seek>(
    slot: u32,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<()> {
    nonnull(slot, l, c);
    c.extend([LocalGet(slot), call(STRING, "isEmpty", "()Z", l)?]);
    reject(l, c);
    let index = virtual_call(STRING, "indexOf", "(I)I", l)?;
    for ch in ".;[/".bytes() {
        c.extend([
            LocalGet(slot),
            I32Const(i32::from(ch)),
            Call(index),
            I32Const(0),
            I32GeS,
        ]);
        reject(l, c);
    }
    for ch in "<>".bytes() {
        c.extend([
            LocalGet(slot),
            I32Const(i32::from(ch)),
            Call(index),
            I32Const(0),
            I32GeS,
            If(E),
        ]);
        for name in ["<init>", "<clinit>"] {
            c.extend([
                LocalGet(slot),
                Call(concat::word(name, l)),
                Call(l.string_equals()),
                I32Eqz,
            ]);
        }
        c.push(I32And);
        reject(l, c);
        c.push(End);
    }
    Ok(())
}

fn factory<Rd: Read + Seek>(
    m: Method,
    id: u32,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let classes = l.classes.load(CLASS_ARRAY)?;
    let void = Builtin::ClassFileApi(class_file::Class::ConstantDescs);
    nonnull(0, l, c);
    if m.name == "ofConstructor" {
        constant(KIND, "CONSTRUCTOR", l, c);
        c.extend([LocalGet(0), Call(concat::word("<init>", l))]);
        constant(void, "CD_void", l, c);
        c.extend([
            LocalGet(1),
            Call(static_call(id, METHOD, "of", TYPE_FACTORY, l)?),
            Call(static_call(id, HANDLE, "ofMethod", METHOD_FACTORY, l)?),
        ]);
        return Ok(vec![]);
    }
    const REF: u32 = 4;
    c.push(LocalGet(0));
    kind_field(2, l, c);
    c.push(LocalSet(REF));
    let is_field = || [LocalGet(REF), I32Const(4), I32LeU];
    if m.name == "of" {
        c.extend(is_field());
        c.push(If(R));
        for (owner, descriptor, name, factory) in [
            (
                CLASS,
                "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
                "ofField",
                FIELD,
            ),
            (
                METHOD,
                "(Ljava/lang/String;)Ljava/lang/constant/MethodTypeDesc;",
                "ofMethod",
                METHOD_FACTORY,
            ),
        ] {
            if owner == METHOD {
                c.push(Else);
            }
            c.extend((0..4).map(LocalGet));
            c.extend([
                Call(static_call(id, owner, "ofDescriptor", descriptor, l)?),
                Call(static_call(id, HANDLE, name, factory, l)?),
            ]);
        }
        c.push(End);
        return Ok(vec![INT]);
    }
    let field_kind = m.name == "ofField";
    c.extend(is_field());
    if field_kind {
        c.push(I32Eqz);
    }
    reject(l, c);
    nonnull(1, l, c);
    c.extend([
        LocalGet(1),
        call(CLASS, "isClassOrInterface", "()Z", l)?,
        I32Eqz,
    ]);
    reject(l, c);
    if !field_kind {
        c.extend([
            LocalGet(REF),
            I32Const(8),
            I32Eq,
            If(E),
            Call(concat::word("<init>", l)),
            LocalSet(NAME),
            End,
        ]);
    }
    check_name(NAME, l, c)?;
    nonnull(LOOKUP, l, c);
    let is_void = |c: &mut Code, l: &mut Linker<Rd>| -> Result<()> {
        c.extend([
            call(CLASS, "descriptorString", TEXT, l)?,
            Call(concat::word("V", l)),
            Call(l.string_equals()),
        ]);
        Ok(())
    };
    c.extend((0..4).map(LocalGet));
    if field_kind {
        c.push(LocalGet(3));
        is_void(c, l)?;
        reject(l, c);
        // Getter and setter signatures differ in both result and parameters.
        for reference in 1..=4 {
            c.extend([LocalGet(REF), I32Const(reference), I32Eq, If(R)]);
            let setter = reference >= 3;
            let instance = reference % 2 == 1;
            if setter {
                constant(void, "CD_void", l, c);
            } else {
                c.push(LocalGet(3));
            }
            if instance {
                c.push(LocalGet(1));
            }
            if setter {
                c.push(LocalGet(3));
            }
            c.extend([
                ArrayNewFixed {
                    array_type_index: classes,
                    array_size: u32::from(instance) + u32::from(setter),
                },
                Call(static_call(id, METHOD, "of", TYPE_FACTORY, l)?),
                Else,
            ]);
        }
        c.extend([Unreachable, End, End, End, End]);
    } else {
        c.extend([
            LocalGet(REF),
            I32Const(6),
            I32Eq,
            If(R),
            LocalGet(3),
            Else,
            LocalGet(REF),
            I32Const(8),
            I32Eq,
            If(R),
            LocalGet(3),
            call(METHOD, "returnType", "()Ljava/lang/constant/ClassDesc;", l)?,
        ]);
        is_void(c, l)?;
        c.push(I32Eqz);
        reject(l, c);
        c.extend([
            LocalGet(3),
            LocalGet(1),
            call(
                METHOD,
                "changeReturnType",
                "(Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/MethodTypeDesc;",
                l,
            )?,
            Else,
            LocalGet(3),
            I32Const(0),
            LocalGet(1),
            ArrayNewFixed {
                array_type_index: classes,
                array_size: 1,
            },
            call(
                METHOD,
                "insertParameterTypes",
                "(I[Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/MethodTypeDesc;",
                l,
            )?,
            End,
            End,
        ]);
    }
    c.push(StructNew(HandleSymbol.ty(l)));
    Ok(vec![INT])
}

fn resolve<Rd: Read + Seek>(id: u32, l: &mut Linker<Rd>, c: &mut Code) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    let lookup = lookup::BUILTIN;
    let symbol = |s| Builtin::ClassFileApi(s);
    let class_symbol = symbol(class_file::Class::ClassSymbol);
    let method_symbol = symbol(class_file::Class::MethodSymbol);
    field(id, OWNER, 0, c);
    c.extend([
        LocalGet(1),
        call(class_symbol, "resolveConstantDesc", RESOLVE, l)?,
        LocalSet(2),
    ]);
    field(id, KIND_SLOT, 0, c);
    kind_field(2, l, c);
    c.push(LocalSet(3));
    for (idx, (name, desc)) in [
        ("findGetter", mh::fields::FIND),
        ("findStaticGetter", mh::fields::FIND),
        ("findSetter", mh::fields::FIND),
        ("findStaticSetter", mh::fields::FIND),
        ("findVirtual", mh::member::FIND),
        ("findStatic", mh::member::FIND),
        ("findSpecial", mh::special::FIND),
        ("findConstructor", mh::member::FIND_CONSTRUCTOR),
        ("findVirtual", mh::member::FIND),
    ]
    .into_iter()
    .enumerate()
    {
        let reference = idx as i32 + 1;
        c.extend([
            LocalGet(3),
            I32Const(reference),
            I32Eq,
            If(E),
            LocalGet(1),
            LocalGet(2),
        ]);
        if reference != 8 {
            field(id, NAME, 0, c);
        }
        field(id, LOOKUP, 0, c);
        c.extend([
            LocalGet(1),
            call(
                if reference <= 4 {
                    class_symbol
                } else {
                    method_symbol
                },
                "resolveConstantDesc",
                RESOLVE,
                l,
            )?,
        ]);
        if reference == 7 {
            c.extend([
                LocalGet(1),
                call(lookup, "lookupClass", "()Ljava/lang/Class;", l)?,
            ]);
        }
        c.extend([call(lookup, name, desc, l)?, Return, End]);
    }
    c.push(Unreachable);
    Ok(vec![PAYLOAD, INT])
}
pub(super) fn emit<Rd: Read + Seek>(
    m: Method,
    id: u32,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    if m.owner == AsTypeSymbol || m.name == "asType" {
        return adapt(m, id, l, c);
    }
    match m.name {
        "of" | "ofMethod" | "ofField" | "ofConstructor" => return factory(m, id, l, c),
        "resolveConstantDesc" => return resolve(id, l, c),
        "kind" => field(id, KIND_SLOT, 0, c),
        "owner" => field(id, OWNER, 0, c),
        "methodName" => field(id, NAME, 0, c),
        "invocationType" => field(id, INVOKE, 0, c),
        "refKind" | "isOwnerInterface" => {
            field(id, KIND_SLOT, 0, c);
            kind_field(if m.name == "refKind" { 2 } else { 3 }, l, c);
        }
        "lookupDescriptor" => {
            field(id, LOOKUP, 0, c);
            c.push(call(
                contract("java/lang/invoke/TypeDescriptor"),
                "descriptorString",
                TEXT,
                l,
            )?);
        }
        "toString" => {
            c.push(Call(concat::word("MethodHandleDesc[", l)));
            field(id, KIND_SLOT, 0, c);
            c.extend([
                call(Builtin::Enum, "name", TEXT, l)?,
                Call(concat::word("/", l)),
            ]);
            field(id, OWNER, 0, c);
            c.extend([
                call(CLASS, "displayName", TEXT, l)?,
                Call(concat::word("::", l)),
            ]);
            field(id, NAME, 0, c);
            field(id, INVOKE, 0, c);
            c.extend([
                call(METHOD, "displayDescriptor", TEXT, l)?,
                Call(concat::word("]", l)),
                Call(l.concatenate_strings(8)),
            ]);
        }
        "equals" => {
            let dmhd_ty = l.classes.load_builtin(DIRECT);
            c.push(LocalGet(1));
            l.type_test(dmhd_ty, c);
            c.extend([I32Eqz, If(E), I32Const(0), Return, End]);
            for (slot, owner, getter, desc) in [
                (
                    KIND_SLOT,
                    KIND,
                    "kind",
                    "()Ljava/lang/constant/DirectMethodHandleDesc$Kind;",
                ),
                (OWNER, CLASS, "owner", "()Ljava/lang/constant/ClassDesc;"),
                (NAME, STRING, "methodName", TEXT),
                (
                    INVOKE,
                    METHOD,
                    "invocationType",
                    "()Ljava/lang/constant/MethodTypeDesc;",
                ),
            ] {
                field(id, slot, 0, c);
                c.extend([LocalGet(1), call(DIRECT, getter, desc, l)?]);
                c.push(if slot == KIND_SLOT {
                    RefEq
                } else {
                    call(owner, "equals", OBJECT_EQ, l)?
                });
                if slot != KIND_SLOT {
                    c.push(I32And);
                }
            }
        }
        "hashCode" => {
            c.push(I32Const(1));
            let hash = virtual_call(Builtin::Object, "hashCode", "()I", l)?;
            for slot in [KIND_SLOT, OWNER, NAME, INVOKE] {
                c.extend([I32Const(31), I32Mul]);
                field(id, slot, 0, c);
                c.extend([Call(hash), I32Add]);
            }
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

// Keep the symbolic operands in the bootstrap argument array itself. Resolution
// is lookup-dependent and must not run while constructing the descriptor.
fn adapt<Rd: Read + Seek>(
    m: Method,
    id: u32,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::documents::cast;
    use class_file::constants::{ARRAY_ARGUMENTS, OWNER as DESCS};
    let args = l.classes.load("[Ljava/lang/constant/ConstantDesc;")?;
    let operand = |index, c: &mut Code| {
        field(id, 3, 0, c);
        c.extend([cast(args), I32Const(index), ArrayGet(args)]);
    };
    match m.name {
        "asType" => {
            nonnull(1, l, c);
            c.extend([
                LocalGet(0),
                call(
                    HANDLE,
                    "invocationType",
                    "()Ljava/lang/constant/MethodTypeDesc;",
                    l,
                )?,
                LocalGet(1),
                call(Builtin::Object, "equals", OBJECT_EQ, l)?,
                If(E),
                LocalGet(0),
                Return,
                End,
                Call(concat::word("_", l)),
            ]);
            constant(DESCS, "CD_MethodHandle", l, c);
            constant(DESCS, "BSM_INVOKE", l, c);
            constant(KIND, "VIRTUAL", l, c);
            constant(DESCS, "CD_MethodHandle", l, c);
            c.push(Call(concat::word("asType", l)));
            constant(DESCS, "CD_MethodHandle", l, c);
            constant(DESCS, "CD_MethodType", l, c);
            c.extend([
                ArrayNewFixed {
                    array_type_index: l.classes.load(CLASS_ARRAY)?,
                    array_size: 1,
                },
                Call(static_call(id, METHOD, "of", TYPE_FACTORY, l)?),
                Call(static_call(id, HANDLE, "ofMethod", METHOD_FACTORY, l)?),
                LocalGet(0),
                LocalGet(1),
                ArrayNewFixed {
                    array_type_index: args,
                    array_size: 3,
                },
                I32Const(ARRAY_ARGUMENTS),
                StructNew(AsTypeSymbol.ty(l)),
            ]);
        }
        "invocationType" => operand(2, c),
        "toString" => {
            operand(1, c);
            c.extend([
                call(Builtin::Object, "toString", TEXT, l)?,
                Call(concat::word(".asType", l)),
            ]);
            operand(2, c);
            c.extend([
                call(METHOD, "displayDescriptor", TEXT, l)?,
                Call(l.concatenate_strings(3)),
            ]);
        }
        "resolveConstantDesc" => {
            for index in [1, 2] {
                operand(index, c);
                c.extend([
                    LocalGet(1),
                    call(
                        contract("java/lang/constant/ConstantDesc"),
                        "resolveConstantDesc",
                        RESOLVE,
                        l,
                    )?,
                ]);
            }
            c.push(call(
                contract("java/lang/invoke/MethodHandle"),
                "asType",
                "(Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;",
                l,
            )?);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
