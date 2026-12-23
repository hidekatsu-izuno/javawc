//! ModuleDesc, PackageDesc, and general array-backed DynamicConstantDesc symbols.
use super::*;
use crate::wasm::bytecode::{
    Code,
    builder::TextBuilder,
    documents::cast,
    language::method_handle,
};
use W::*;

const E: BlockType = BlockType::Empty;
const RESOLVE: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;";

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match m.owner {
        ModuleDesc => emit_module_desc(l, c),
        ModuleDescImpl => emit_named_impl(class, ModuleDesc, "name", "ModuleDesc[", m.name, l, c),
        PackageDesc => emit_package_desc(m, l, c),
        PackageDescImpl => {
            emit_named_impl(class, PackageDesc, "internalName", "PackageDesc[", m.name, l, c)
        }
        DynamicConstantSymbol => emit_dynamic_constant(m.name, class, l, c),
        _ => unreachable!(),
    }
}

fn emit_module_desc<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    nonnull(0, l, c);
    let len = call(STRING, "length", "()I", l)?;
    let char_at = call(STRING, "charAt", "(I)C", l)?;
    c.extend([
        LocalGet(0),
        len,
        LocalSet(2),
        Block(E),
        Loop(E),
        LocalGet(1),
        LocalGet(2),
        I32GeU,
        BrIf(1),
        LocalGet(0),
        LocalGet(1),
        char_at,
        LocalTee(3),
        I32Const(32),
        I32LtU,
        LocalGet(3),
        I32Const(92), // '\\'
        I32Eq,
        I32Or,
        LocalGet(3),
        I32Const(58), // ':'
        I32Eq,
        I32Or,
        LocalGet(3),
        I32Const(64), // '@'
        I32Eq,
        I32Or,
        If(E),
    ]);
    throw(BAD, l, c);
    c.extend([
        End,
        LocalGet(1),
        I32Const(1),
        I32Add,
        LocalSet(1),
        Br(0),
        End,
        End,
        LocalGet(0),
        StructNew(ModuleDescImpl.ty(l)),
    ]);
    Ok(vec![INT, INT, INT])
}

fn emit_package_desc<R: Read + Seek>(
    m: Method,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    if m.name == "name" {
        c.extend([
            LocalGet(0),
            call(Builtin::MemberEntry(PackageDesc), "internalName", TEXT, l)?,
            I32Const(47), // '/'
            I32Const(46), // '.'
            call(STRING, "replace", "(CC)Ljava/lang/String;", l)?,
        ]);
        return Ok(vec![]);
    }
    let binary = m.name == "of";
    let sep = if binary { 46 } else { 47 };
    let bad_sep = if binary { 47 } else { 46 };
    nonnull(0, l, c);
    let len = call(STRING, "length", "()I", l)?;
    let char_at = call(STRING, "charAt", "(I)C", l)?;
    let impl_ty = PackageDescImpl.ty(l);
    c.extend([
        LocalGet(0),
        len,
        LocalTee(2),
        I32Eqz,
        If(E),
        LocalGet(0),
        StructNew(impl_ty),
        Return,
        End,
        I32Const(1),
        LocalSet(4),
        Block(E),
        Loop(E),
        LocalGet(1),
        LocalGet(2),
        I32GeU,
        BrIf(1),
        LocalGet(0),
        LocalGet(1),
        char_at,
        LocalTee(3),
        I32Const(bad_sep),
        I32Eq,
        LocalGet(3),
        I32Const(59), // ';'
        I32Eq,
        I32Or,
        LocalGet(3),
        I32Const(91), // '['
        I32Eq,
        I32Or,
        If(E),
    ]);
    throw(BAD, l, c);
    c.extend([
        End,
        LocalGet(3),
        I32Const(sep),
        I32Eq,
        If(E),
        LocalGet(4),
        If(E),
    ]);
    throw(BAD, l, c);
    c.extend([
        End,
        I32Const(1),
        LocalSet(4),
        Else,
        I32Const(0),
        LocalSet(4),
        End,
        LocalGet(1),
        I32Const(1),
        I32Add,
        LocalSet(1),
        Br(0),
        End,
        End,
        LocalGet(4),
        If(E),
    ]);
    throw(BAD, l, c);
    c.extend([End, LocalGet(0)]);
    if binary {
        c.extend([
            I32Const(46), // '.'
            I32Const(47), // '/'
            call(STRING, "replace", "(CC)Ljava/lang/String;", l)?,
        ]);
    }
    c.push(StructNew(impl_ty));
    Ok(vec![INT, INT, INT, INT])
}

fn emit_named_impl<R: Read + Seek>(
    class: u32,
    iface: Class,
    getter: &str,
    prefix: &str,
    method: &str,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match method {
        "name" | "internalName" => field(class, 0, 0, c),
        "hashCode" => {
            field(class, 0, 0, c);
            c.push(call(STRING, "hashCode", "()I", l)?);
        }
        "toString" => {
            c.push(Call(concat::word(prefix, l)));
            field(class, 0, 0, c);
            c.extend([
                Call(concat::word("]", l)),
                Call(l.concatenate_strings(3)),
            ]);
        }
        "equals" => {
            let expected = l.classes.load_builtin(Builtin::MemberEntry(iface));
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
                call(Builtin::MemberEntry(iface), getter, TEXT, l)?,
                Call(l.string_equals()),
                Else,
                I32Const(0),
                End,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

pub(in crate::wasm::bytecode) fn emit_dynamic_constant<R: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let args = l.classes.load("[Ljava/lang/constant/ConstantDesc;")?;
    match name {
        "toString" => {
            let direct = Builtin::MemberEntry(DirectMethodHandleDesc);
            let b = TextBuilder::start(1, l, c)?;
            b.append([Call(concat::word("DynamicConstantDesc[", l))], c);
            let mut owner = vec![];
            field(class, 2, 0, &mut owner);
            owner.extend([
                call(direct, "owner", "()Ljava/lang/constant/ClassDesc;", l)?,
                call(CLASS, "displayName", TEXT, l)?,
            ]);
            b.append(owner, c);
            b.append([Call(concat::word("::", l))], c);
            let mut method = vec![];
            field(class, 2, 0, &mut method);
            method.push(call(direct, "methodName", TEXT, l)?);
            b.append(method, c);
            b.append([Call(concat::word("(", l))], c);
            field(class, 0, 0, c);
            c.extend([
                LocalTee(2),
                Call(concat::word("_", l)),
                Call(l.string_equals()),
                I32Eqz,
                If(E),
            ]);
            b.append([LocalGet(2)], c);
            b.append([Call(concat::word("/", l))], c);
            c.push(End);
            field(class, 3, 0, c);
            c.extend([
                LocalSet(2),
                Block(E),
                Loop(E),
                LocalGet(3),
                LocalGet(2),
                cast(args),
                ArrayLen,
                I32GeU,
                BrIf(1),
                LocalGet(3),
                If(E),
            ]);
            b.append([Call(concat::word(",", l))], c);
            c.push(End);
            b.append(
                [
                    LocalGet(2),
                    cast(args),
                    LocalGet(3),
                    ArrayGet(args),
                    call(Builtin::Object, "toString", TEXT, l)?,
                ],
                c,
            );
            c.extend([
                LocalGet(3),
                I32Const(1),
                I32Add,
                LocalSet(3),
                Br(0),
                End,
                End,
            ]);
            b.append([Call(concat::word(")", l))], c);
            let mut ty = vec![];
            field(class, 1, 0, &mut ty);
            ty.push(call(CLASS, "displayName", TEXT, l)?);
            b.append(ty, c);
            b.append([Call(concat::word("]", l))], c);
            b.finish(c);
            Ok(vec![PAYLOAD, PAYLOAD, INT])
        }
        "resolveConstantDesc" => {
            const HANDLE: u32 = 2;
            const EXTRA: u32 = 3;
            const ARRAY: u32 = 4;
            const LEN: u32 = 5;
            const IDX: u32 = 6;
            nonnull(1, l, c);
            let obj_array = l.classes.load("[Ljava/lang/Object;")?;
            let desc_resolve = call(
                Builtin::ClassFileApi(class_file::Class::ConstantDesc),
                "resolveConstantDesc",
                RESOLVE,
                l,
            )?;
            field(class, 2, 0, c);
            c.extend([
                LocalGet(1),
                call(
                    Builtin::MemberEntry(MethodHandleDesc),
                    "resolveConstantDesc",
                    "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/invoke/MethodHandle;",
                    l,
                )?,
                LocalSet(HANDLE),
            ]);
            field(class, 3, 0, c);
            c.extend([
                LocalTee(EXTRA),
                cast(args),
                ArrayLen,
                LocalTee(LEN),
                I32Const(3),
                I32Add,
                ArrayNewDefault(obj_array),
                LocalSet(ARRAY),
                LocalGet(ARRAY),
                cast(obj_array),
                I32Const(0),
                LocalGet(1),
                ArraySet(obj_array),
                LocalGet(ARRAY),
                cast(obj_array),
                I32Const(1),
            ]);
            field(class, 0, 0, c);
            c.extend([
                ArraySet(obj_array),
                LocalGet(ARRAY),
                cast(obj_array),
                I32Const(2),
            ]);
            field(class, 1, 0, c);
            c.extend([
                LocalGet(1),
                desc_resolve.clone(),
                ArraySet(obj_array),
                Block(E),
                Loop(E),
                LocalGet(IDX),
                LocalGet(LEN),
                I32GeU,
                BrIf(1),
                LocalGet(ARRAY),
                cast(obj_array),
                LocalGet(IDX),
                I32Const(3),
                I32Add,
                LocalGet(EXTRA),
                cast(args),
                LocalGet(IDX),
                ArrayGet(args),
                LocalGet(1),
                desc_resolve,
                ArraySet(obj_array),
                LocalGet(IDX),
                I32Const(1),
                I32Add,
                LocalSet(IDX),
                Br(0),
                End,
                End,
                LocalGet(HANDLE),
                LocalGet(ARRAY),
                call(
                    method_handle::HANDLE,
                    "invokeWithArguments",
                    "([Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?,
            ]);
            Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, INT, INT])
        }
        _ => unreachable!(),
    }
}
