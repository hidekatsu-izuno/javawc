//! Java 25 Opcode declaration order and instruction layout.
//! Wide forms store the 0xc4 prefix in the upper byte.
use super::Class::*;
// Keep each JVM encoding next to its public enum name, kind, and fixed size.
// The positions below are observable through Enum.ordinal() and values().
macro_rules! kinds {
    ($($name:ident),+ $(,)?) => {
        #[allow(non_camel_case_types)]
        enum KindId { $($name),+ }
        pub(super) const KINDS: &[&str] = &[$(stringify!($name)),+];
    };
}
kinds! {
    LOAD,
    STORE,
    INCREMENT,
    BRANCH,
    LOOKUP_SWITCH,
    TABLE_SWITCH,
    RETURN,
    THROW_EXCEPTION,
    FIELD_ACCESS,
    INVOKE,
    INVOKE_DYNAMIC,
    NEW_OBJECT,
    NEW_PRIMITIVE_ARRAY,
    NEW_REF_ARRAY,
    NEW_MULTI_ARRAY,
    TYPE_CHECK,
    ARRAY_LOAD,
    ARRAY_STORE,
    STACK,
    CONVERT,
    OPERATOR,
    CONSTANT,
    MONITOR,
    NOP,
    DISCONTINUED_JSR,
    DISCONTINUED_RET,
}

macro_rules! opcodes {
    ($($code:literal => $name:ident, $kind:ident, $size:literal;)+) => {
        pub(super) const OPS: &[&str] = &[$(stringify!($name)),+];
        pub(super) const BYTECODE: &[i32; OPS.len()] = &[$($code),+];
        pub(super) const KIND: &[i32; OPS.len()] = &[$(KindId::$kind as i32),+];
        pub(super) const SIZE: &[i32; OPS.len()] = &[$($size),+];
    };
}
opcodes! {
    0x00 => NOP, NOP, 1;
    0x01 => ACONST_NULL, CONSTANT, 1;
    0x02 => ICONST_M1, CONSTANT, 1;
    0x03 => ICONST_0, CONSTANT, 1;
    0x04 => ICONST_1, CONSTANT, 1;
    0x05 => ICONST_2, CONSTANT, 1;
    0x06 => ICONST_3, CONSTANT, 1;
    0x07 => ICONST_4, CONSTANT, 1;
    0x08 => ICONST_5, CONSTANT, 1;
    0x09 => LCONST_0, CONSTANT, 1;
    0x0a => LCONST_1, CONSTANT, 1;
    0x0b => FCONST_0, CONSTANT, 1;
    0x0c => FCONST_1, CONSTANT, 1;
    0x0d => FCONST_2, CONSTANT, 1;
    0x0e => DCONST_0, CONSTANT, 1;
    0x0f => DCONST_1, CONSTANT, 1;
    0x10 => BIPUSH, CONSTANT, 2;
    0x11 => SIPUSH, CONSTANT, 3;
    0x12 => LDC, CONSTANT, 2;
    0x13 => LDC_W, CONSTANT, 3;
    0x14 => LDC2_W, CONSTANT, 3;
    0x15 => ILOAD, LOAD, 2;
    0x16 => LLOAD, LOAD, 2;
    0x17 => FLOAD, LOAD, 2;
    0x18 => DLOAD, LOAD, 2;
    0x19 => ALOAD, LOAD, 2;
    0x1a => ILOAD_0, LOAD, 1;
    0x1b => ILOAD_1, LOAD, 1;
    0x1c => ILOAD_2, LOAD, 1;
    0x1d => ILOAD_3, LOAD, 1;
    0x1e => LLOAD_0, LOAD, 1;
    0x1f => LLOAD_1, LOAD, 1;
    0x20 => LLOAD_2, LOAD, 1;
    0x21 => LLOAD_3, LOAD, 1;
    0x22 => FLOAD_0, LOAD, 1;
    0x23 => FLOAD_1, LOAD, 1;
    0x24 => FLOAD_2, LOAD, 1;
    0x25 => FLOAD_3, LOAD, 1;
    0x26 => DLOAD_0, LOAD, 1;
    0x27 => DLOAD_1, LOAD, 1;
    0x28 => DLOAD_2, LOAD, 1;
    0x29 => DLOAD_3, LOAD, 1;
    0x2a => ALOAD_0, LOAD, 1;
    0x2b => ALOAD_1, LOAD, 1;
    0x2c => ALOAD_2, LOAD, 1;
    0x2d => ALOAD_3, LOAD, 1;
    0x2e => IALOAD, ARRAY_LOAD, 1;
    0x2f => LALOAD, ARRAY_LOAD, 1;
    0x30 => FALOAD, ARRAY_LOAD, 1;
    0x31 => DALOAD, ARRAY_LOAD, 1;
    0x32 => AALOAD, ARRAY_LOAD, 1;
    0x33 => BALOAD, ARRAY_LOAD, 1;
    0x34 => CALOAD, ARRAY_LOAD, 1;
    0x35 => SALOAD, ARRAY_LOAD, 1;
    0x36 => ISTORE, STORE, 2;
    0x37 => LSTORE, STORE, 2;
    0x38 => FSTORE, STORE, 2;
    0x39 => DSTORE, STORE, 2;
    0x3a => ASTORE, STORE, 2;
    0x3b => ISTORE_0, STORE, 1;
    0x3c => ISTORE_1, STORE, 1;
    0x3d => ISTORE_2, STORE, 1;
    0x3e => ISTORE_3, STORE, 1;
    0x3f => LSTORE_0, STORE, 1;
    0x40 => LSTORE_1, STORE, 1;
    0x41 => LSTORE_2, STORE, 1;
    0x42 => LSTORE_3, STORE, 1;
    0x43 => FSTORE_0, STORE, 1;
    0x44 => FSTORE_1, STORE, 1;
    0x45 => FSTORE_2, STORE, 1;
    0x46 => FSTORE_3, STORE, 1;
    0x47 => DSTORE_0, STORE, 1;
    0x48 => DSTORE_1, STORE, 1;
    0x49 => DSTORE_2, STORE, 1;
    0x4a => DSTORE_3, STORE, 1;
    0x4b => ASTORE_0, STORE, 1;
    0x4c => ASTORE_1, STORE, 1;
    0x4d => ASTORE_2, STORE, 1;
    0x4e => ASTORE_3, STORE, 1;
    0x4f => IASTORE, ARRAY_STORE, 1;
    0x50 => LASTORE, ARRAY_STORE, 1;
    0x51 => FASTORE, ARRAY_STORE, 1;
    0x52 => DASTORE, ARRAY_STORE, 1;
    0x53 => AASTORE, ARRAY_STORE, 1;
    0x54 => BASTORE, ARRAY_STORE, 1;
    0x55 => CASTORE, ARRAY_STORE, 1;
    0x56 => SASTORE, ARRAY_STORE, 1;
    0x57 => POP, STACK, 1;
    0x58 => POP2, STACK, 1;
    0x59 => DUP, STACK, 1;
    0x5a => DUP_X1, STACK, 1;
    0x5b => DUP_X2, STACK, 1;
    0x5c => DUP2, STACK, 1;
    0x5d => DUP2_X1, STACK, 1;
    0x5e => DUP2_X2, STACK, 1;
    0x5f => SWAP, STACK, 1;
    0x60 => IADD, OPERATOR, 1;
    0x61 => LADD, OPERATOR, 1;
    0x62 => FADD, OPERATOR, 1;
    0x63 => DADD, OPERATOR, 1;
    0x64 => ISUB, OPERATOR, 1;
    0x65 => LSUB, OPERATOR, 1;
    0x66 => FSUB, OPERATOR, 1;
    0x67 => DSUB, OPERATOR, 1;
    0x68 => IMUL, OPERATOR, 1;
    0x69 => LMUL, OPERATOR, 1;
    0x6a => FMUL, OPERATOR, 1;
    0x6b => DMUL, OPERATOR, 1;
    0x6c => IDIV, OPERATOR, 1;
    0x6d => LDIV, OPERATOR, 1;
    0x6e => FDIV, OPERATOR, 1;
    0x6f => DDIV, OPERATOR, 1;
    0x70 => IREM, OPERATOR, 1;
    0x71 => LREM, OPERATOR, 1;
    0x72 => FREM, OPERATOR, 1;
    0x73 => DREM, OPERATOR, 1;
    0x74 => INEG, OPERATOR, 1;
    0x75 => LNEG, OPERATOR, 1;
    0x76 => FNEG, OPERATOR, 1;
    0x77 => DNEG, OPERATOR, 1;
    0x78 => ISHL, OPERATOR, 1;
    0x79 => LSHL, OPERATOR, 1;
    0x7a => ISHR, OPERATOR, 1;
    0x7b => LSHR, OPERATOR, 1;
    0x7c => IUSHR, OPERATOR, 1;
    0x7d => LUSHR, OPERATOR, 1;
    0x7e => IAND, OPERATOR, 1;
    0x7f => LAND, OPERATOR, 1;
    0x80 => IOR, OPERATOR, 1;
    0x81 => LOR, OPERATOR, 1;
    0x82 => IXOR, OPERATOR, 1;
    0x83 => LXOR, OPERATOR, 1;
    0x84 => IINC, INCREMENT, 3;
    0x85 => I2L, CONVERT, 1;
    0x86 => I2F, CONVERT, 1;
    0x87 => I2D, CONVERT, 1;
    0x88 => L2I, CONVERT, 1;
    0x89 => L2F, CONVERT, 1;
    0x8a => L2D, CONVERT, 1;
    0x8b => F2I, CONVERT, 1;
    0x8c => F2L, CONVERT, 1;
    0x8d => F2D, CONVERT, 1;
    0x8e => D2I, CONVERT, 1;
    0x8f => D2L, CONVERT, 1;
    0x90 => D2F, CONVERT, 1;
    0x91 => I2B, CONVERT, 1;
    0x92 => I2C, CONVERT, 1;
    0x93 => I2S, CONVERT, 1;
    0x94 => LCMP, OPERATOR, 1;
    0x95 => FCMPL, OPERATOR, 1;
    0x96 => FCMPG, OPERATOR, 1;
    0x97 => DCMPL, OPERATOR, 1;
    0x98 => DCMPG, OPERATOR, 1;
    0x99 => IFEQ, BRANCH, 3;
    0x9a => IFNE, BRANCH, 3;
    0x9b => IFLT, BRANCH, 3;
    0x9c => IFGE, BRANCH, 3;
    0x9d => IFGT, BRANCH, 3;
    0x9e => IFLE, BRANCH, 3;
    0x9f => IF_ICMPEQ, BRANCH, 3;
    0xa0 => IF_ICMPNE, BRANCH, 3;
    0xa1 => IF_ICMPLT, BRANCH, 3;
    0xa2 => IF_ICMPGE, BRANCH, 3;
    0xa3 => IF_ICMPGT, BRANCH, 3;
    0xa4 => IF_ICMPLE, BRANCH, 3;
    0xa5 => IF_ACMPEQ, BRANCH, 3;
    0xa6 => IF_ACMPNE, BRANCH, 3;
    0xa7 => GOTO, BRANCH, 3;
    0xa8 => JSR, DISCONTINUED_JSR, 3;
    0xa9 => RET, DISCONTINUED_RET, 2;
    0xaa => TABLESWITCH, TABLE_SWITCH, -1;
    0xab => LOOKUPSWITCH, LOOKUP_SWITCH, -1;
    0xac => IRETURN, RETURN, 1;
    0xad => LRETURN, RETURN, 1;
    0xae => FRETURN, RETURN, 1;
    0xaf => DRETURN, RETURN, 1;
    0xb0 => ARETURN, RETURN, 1;
    0xb1 => RETURN, RETURN, 1;
    0xb2 => GETSTATIC, FIELD_ACCESS, 3;
    0xb3 => PUTSTATIC, FIELD_ACCESS, 3;
    0xb4 => GETFIELD, FIELD_ACCESS, 3;
    0xb5 => PUTFIELD, FIELD_ACCESS, 3;
    0xb6 => INVOKEVIRTUAL, INVOKE, 3;
    0xb7 => INVOKESPECIAL, INVOKE, 3;
    0xb8 => INVOKESTATIC, INVOKE, 3;
    0xb9 => INVOKEINTERFACE, INVOKE, 5;
    0xba => INVOKEDYNAMIC, INVOKE_DYNAMIC, 5;
    0xbb => NEW, NEW_OBJECT, 3;
    0xbc => NEWARRAY, NEW_PRIMITIVE_ARRAY, 2;
    0xbd => ANEWARRAY, NEW_REF_ARRAY, 3;
    0xbe => ARRAYLENGTH, OPERATOR, 1;
    0xbf => ATHROW, THROW_EXCEPTION, 1;
    0xc0 => CHECKCAST, TYPE_CHECK, 3;
    0xc1 => INSTANCEOF, TYPE_CHECK, 3;
    0xc2 => MONITORENTER, MONITOR, 1;
    0xc3 => MONITOREXIT, MONITOR, 1;
    0xc5 => MULTIANEWARRAY, NEW_MULTI_ARRAY, 4;
    0xc6 => IFNULL, BRANCH, 3;
    0xc7 => IFNONNULL, BRANCH, 3;
    0xc8 => GOTO_W, BRANCH, 5;
    0xc9 => JSR_W, DISCONTINUED_JSR, 5;
    0xc415 => ILOAD_W, LOAD, 4;
    0xc416 => LLOAD_W, LOAD, 4;
    0xc417 => FLOAD_W, LOAD, 4;
    0xc418 => DLOAD_W, LOAD, 4;
    0xc419 => ALOAD_W, LOAD, 4;
    0xc436 => ISTORE_W, STORE, 4;
    0xc437 => LSTORE_W, STORE, 4;
    0xc438 => FSTORE_W, STORE, 4;
    0xc439 => DSTORE_W, STORE, 4;
    0xc43a => ASTORE_W, STORE, 4;
    0xc4a9 => RET_W, DISCONTINUED_RET, 4;
    0xc484 => IINC_W, INCREMENT, 6;
}

pub(super) const TYPES: &[&str] = &[
    "BOOLEAN",
    "BYTE",
    "CHAR",
    "SHORT",
    "INT",
    "LONG",
    "FLOAT",
    "DOUBLE",
    "REFERENCE",
    "VOID",
];
pub(super) fn methods(class: super::Class) -> &'static [(&'static str, &'static str)] {
    match class {
        Opcode => &[
            ("values", "()[Ljava/lang/classfile/Opcode;"),
            (
                "valueOf",
                "(Ljava/lang/String;)Ljava/lang/classfile/Opcode;",
            ),
            ("bytecode", "()I"),
            ("isWide", "()Z"),
            ("sizeIfFixed", "()I"),
            ("kind", "()Ljava/lang/classfile/Opcode$Kind;"),
        ],
        Kind => &[
            ("values", "()[Ljava/lang/classfile/Opcode$Kind;"),
            (
                "valueOf",
                "(Ljava/lang/String;)Ljava/lang/classfile/Opcode$Kind;",
            ),
        ],
        super::Class::WildcardIndicator => &[
            (
                "values",
                "()[Ljava/lang/classfile/Signature$TypeArg$Bounded$WildcardIndicator;",
            ),
            (
                "valueOf",
                "(Ljava/lang/String;)Ljava/lang/classfile/Signature$TypeArg$Bounded$WildcardIndicator;",
            ),
        ],
        TypeKind => &[
            ("values", "()[Ljava/lang/classfile/TypeKind;"),
            (
                "valueOf",
                "(Ljava/lang/String;)Ljava/lang/classfile/TypeKind;",
            ),
            ("upperBound", "()Ljava/lang/constant/ClassDesc;"),
            ("newarrayCode", "()I"),
            ("slotSize", "()I"),
            ("asLoadable", "()Ljava/lang/classfile/TypeKind;"),
            ("fromNewarrayCode", "(I)Ljava/lang/classfile/TypeKind;"),
            (
                "fromDescriptor",
                "(Ljava/lang/CharSequence;)Ljava/lang/classfile/TypeKind;",
            ),
            (
                "from",
                "(Ljava/lang/invoke/TypeDescriptor$OfField;)Ljava/lang/classfile/TypeKind;",
            ),
        ],
        other => super::options::methods(other),
    }
}
