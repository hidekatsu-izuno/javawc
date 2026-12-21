//! Verification types at control-flow joins. Tags 10..265 identify method
//! parameters. Higher tags intern inferred types in the builder, leaving the
//! constant pool untouched until a stack map actually needs the class.
use super::*;
const TYPES: u32 = 36;
const BASE: i32 = 266;
const LIST_T: Builtin = Builtin::Collections(Collection::ArrayList);
const GET: &str = "(I)Ljava/lang/Object;";
const DESC: &str = "()Ljava/lang/constant/ClassDesc;";
const COMMON: &str =
    "(Ljava/lang/constant/ClassDesc;Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/ClassDesc;";

pub(super) fn descriptor<R: Read + Seek>(
    b: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    c.extend([LocalGet(1), I32Const(9), I32Eq, If(E)]);
    field(b, CLASS_BUILDER, 0, c);
    c.extend([
        cast(l.builtin_instance(DirectBuilder.builtin())),
        StructGet {
            struct_type_index: l.builtin_instance(DirectBuilder.builtin()),
            field_index: 10,
        },
        call(ClassEntry.builtin(), "asSymbol", DESC, l)?,
        Return,
        End,
    ]);
    c.extend([LocalGet(1), I32Const(BASE), I32GeS, If(E)]);
    field(b, TYPES, 0, c);
    c.extend([
        LocalGet(1),
        I32Const(BASE),
        I32Sub,
        call(LIST_T, "get", GET, l)?,
        Return,
        End,
    ]);
    field(b, SIGNATURE, 0, c);
    c.extend([
        LocalGet(1),
        I32Const(10),
        I32Sub,
        call(
            MethodTypeDesc.builtin(),
            "parameterType",
            "(I)Ljava/lang/constant/ClassDesc;",
            l,
        )?,
    ]);
    Ok(vec![])
}

pub(super) fn tag<R: Read + Seek>(b: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    // 1 and 2 are tags, 3 the merged descriptor, 4 its table index.
    c.extend([
        LocalGet(1),
        LocalGet(2),
        I32Eq,
        If(E),
        LocalGet(1),
        Return,
        End,
    ]);
    for (a, d) in [(1, 2), (2, 1)] {
        c.extend([
            LocalGet(a),
            I32Const(5),
            I32Eq,
            LocalGet(d),
            I32Const(9),
            I32GeS,
            I32And,
            If(E),
            LocalGet(d),
            Return,
            End,
        ]);
    }
    c.extend([
        LocalGet(1),
        I32Const(9),
        I32LtS,
        LocalGet(2),
        I32Const(9),
        I32LtS,
        I32Or,
        If(E),
        I32Const(0),
        Return,
        End,
    ]);
    let cb = DirectCodeBuilder.builtin();
    let desc = call(cb, "$tagDesc", "(I)Ljava/lang/constant/ClassDesc;", l)?;
    c.extend([
        LocalGet(0),
        LocalGet(0),
        LocalGet(1),
        desc.clone(),
        LocalGet(0),
        LocalGet(2),
        desc.clone(),
        call(cb, "$commonType", COMMON, l)?,
        LocalSet(3),
    ]);
    for i in [1, 2] {
        c.extend([
            LocalGet(3),
            LocalGet(0),
            LocalGet(i),
            desc.clone(),
            call(ClassDesc.builtin(), "equals", "(Ljava/lang/Object;)Z", l)?,
            If(E),
            LocalGet(i),
            Return,
            End,
        ]);
    }
    let (list, init) = collections::constructor(b, LIST_T, "()V", l)?;
    field(b, TYPES, 0, c);
    c.extend([
        RefIsNull,
        If(E),
        LocalGet(0),
        cast(b),
        StructNewDefault(list),
        put(b, TYPES),
    ]);
    field(b, TYPES, 0, c);
    c.extend([Call(init), End]);
    field(b, TYPES, 0, c);
    c.extend([
        LocalGet(3),
        call(LIST_T, "indexOf", "(Ljava/lang/Object;)I", l)?,
        LocalTee(4),
        I32Const(0),
        I32LtS,
        If(E),
    ]);
    field(b, TYPES, 0, c);
    c.extend([call(LIST_T, "size", "()I", l)?, LocalSet(4)]);
    field(b, TYPES, 0, c);
    c.extend([
        LocalGet(3),
        call(LIST_T, "add", "(Ljava/lang/Object;)Z", l)?,
        Drop,
        End,
        LocalGet(4),
        I32Const(BASE),
        I32Add,
    ]);
    Ok(vec![PAYLOAD, INT])
}

fn object<R: Read + Seek>(b: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        Call(word("java.lang.Object", l)),
        Call(static_call(
            b,
            ClassDesc.builtin(),
            "of",
            "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
            l,
        )?),
    ]);
    Ok(())
}

pub(super) fn common<R: Read + Seek>(
    b: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let d = ClassDesc.builtin();
    let eq = call(d, "equals", "(Ljava/lang/Object;)Z", l)?;
    c.extend([
        LocalGet(1),
        LocalGet(2),
        eq,
        If(E),
        LocalGet(1),
        Return,
        End,
    ]);
    for i in [1, 2] {
        c.extend([LocalGet(i), call(d, "isArray", "()Z", l)?]);
    }
    c.extend([I32And, If(E)]);
    for i in [1, 2] {
        c.extend([
            LocalGet(i),
            call(d, "componentType", DESC, l)?,
            LocalTee(i),
            call(d, "isPrimitive", "()Z", l)?,
        ]);
    }
    c.extend([
        I32Or,
        I32Eqz,
        If(E),
        LocalGet(0),
        LocalGet(1),
        LocalGet(2),
        call(DirectCodeBuilder.builtin(), "$commonType", COMMON, l)?,
        call(d, "arrayType", DESC, l)?,
        Return,
        End,
    ]);
    object(b, l, c)?;
    c.extend([Return, End]);
    // Arrays only merge recursively when both operands are arrays.
    c.extend([LocalGet(1), call(d, "isArray", "()Z", l)?, If(E)]);
    object(b, l, c)?;
    c.extend([Return, End, LocalGet(1)]);
    object(b, l, c)?;
    c.extend([
        call(d, "equals", "(Ljava/lang/Object;)Z", l)?,
        If(E),
        LocalGet(1),
        Return,
        End,
    ]);

    // Resolve lazily so methods without reference joins need no class loader.
    let resolver = ClassHierarchyResolver.builtin();
    let class = l.builtin_instance(DirectBuilder.builtin());
    let (list, init) = collections::constructor(b, LIST_T, "()V", l)?;
    field(b, RESOLVER, 0, c);
    c.extend([LocalTee(3), RefIsNull, If(E)]);
    field(b, CLASS_BUILDER, 0, c);
    c.push(LocalSet(4));
    field(class, 11, 4, c);
    c.extend([
        LocalTee(4),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        Call(static_call(
            b,
            resolver,
            "defaultResolver",
            "()Ljava/lang/classfile/ClassHierarchyResolver;",
            l,
        )?),
        Else,
        LocalGet(4),
        call(
            ClassHierarchyResolverOption.builtin(),
            "classHierarchyResolver",
            "()Ljava/lang/classfile/ClassHierarchyResolver;",
            l,
        )?,
        End,
        call(
            resolver,
            "cached",
            "()Ljava/lang/classfile/ClassHierarchyResolver;",
            l,
        )?,
        LocalSet(3),
        LocalGet(0),
        cast(b),
        LocalGet(3),
        put(b, RESOLVER),
        End,
        StructNewDefault(list),
        LocalTee(4),
        Call(init),
    ]);
    // Collect ancestors of the first class, then walk the other chain.
    let info = l.builtin_instance(HierarchyInfo.builtin());
    for i in [1, 2] {
        c.extend([
            I32Const(0),
            LocalSet(6),
            Block(E),
            Loop(E),
            LocalGet(4),
            LocalGet(i),
            call(LIST_T, "contains", "(Ljava/lang/Object;)Z", l)?,
        ]);
        if i == 1 {
            c.extend([
                BrIf(1),
                LocalGet(4),
                LocalGet(i),
                call(LIST_T, "add", "(Ljava/lang/Object;)Z", l)?,
                Drop,
            ]);
        } else {
            c.extend([If(E), LocalGet(i), Return, End]);
        }
        c.extend([LocalGet(3), LocalGet(i),
            call(resolver,"getClassInfo","(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/ClassHierarchyResolver$ClassHierarchyInfo;",l)?,
            LocalTee(5),RefIsNull]);
        reject(Builtin::IllegalArgumentException, l, c);
        if i == 1 {
            // The incoming value can be stored as the target interface.
            field(info, 0, 5, c);
            c.extend([
                LocalGet(6),
                I32Eqz,
                I32And,
                If(E),
                LocalGet(2),
                call(d, "isArray", "()Z", l)?,
                I32Eqz,
            ]);
            for name in ["Ljava/lang/Cloneable;", "Ljava/io/Serializable;"] {
                c.extend([
                    LocalGet(1),
                    call(d, "descriptorString", TEXT, l)?,
                    Call(word(name, l)),
                    Call(l.string_equals()),
                    I32Or,
                ]);
            }
            c.extend([
                If(E),
                LocalGet(1),
                Return,
                End,
                End,
                LocalGet(2),
                call(d, "isArray", "()Z", l)?,
                If(E),
            ]);
            object(b, l, c)?;
            c.extend([Return, End]);
        }
        field(info, 1, 5, c);
        c.extend([
            LocalTee(i),
            RefIsNull,
            BrIf(1),
            LocalGet(6),
            I32Const(1),
            I32Add,
            LocalTee(6),
            I32Const(65535),
            I32LtU,
            BrIf(0),
            End,
            End,
        ]);
    }
    object(b, l, c)?;
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, INT])
}

pub(super) fn locals<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    // Physical slots are immutable after publication to a label.
    let a = l.classes.load("[I")?;
    for i in [1, 2] {
        c.extend([
            LocalGet(i),
            RefIsNull,
            If(E),
            RefNull(NULL_REF),
            Return,
            End,
        ]);
    }
    c.extend([
        LocalGet(1),
        LocalGet(2),
        RefEq,
        If(E),
        LocalGet(1),
        Return,
        End,
    ]);
    for i in [1, 2] {
        c.extend([LocalGet(i), cast(a), ArrayLen, LocalSet(i + 2)]);
    }
    c.extend([
        LocalGet(3),
        LocalGet(4),
        LocalGet(3),
        LocalGet(4),
        I32LtU,
        Select,
        LocalTee(3),
        ArrayNewDefault(a),
        LocalSet(5),
    ]);
    code::start(4, 3, c);
    c.push(LocalGet(0));
    for i in [1, 2] {
        c.extend([LocalGet(i), cast(a), LocalGet(4), ArrayGet(a)]);
    }
    c.extend([
        call(DirectCodeBuilder.builtin(), "$joinTag", "(II)I", l)?,
        LocalTee(6),
        I32Const(8),
        I32Eq,
        LocalGet(7),
        I32Eqz,
        I32And,
        If(E),
        I32Const(0),
        LocalSet(6),
        End,
        LocalGet(5),
        cast(a),
        LocalGet(4),
        LocalGet(6),
        ArraySet(a),
        LocalGet(6),
        LocalSet(7),
    ]);
    code::end(4, c);
    c.push(LocalGet(5));
    Ok(vec![INT, INT, PAYLOAD, INT, INT])
}
