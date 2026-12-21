//! Big-endian BufWriter with a growable guest byte array. The length is
//! separate from capacity so reserveSpace and patchInt do not append data.
use super::*;
pub(in crate::wasm::bytecode::class_file) const FIELDS: [ValType; 3] = [PAYLOAD, PAYLOAD, INT];
pub(super) const BYTES: u32 = 1;
pub(super) const SIZE: u32 = 2;
const DIRECT: &str = "(Ljava/lang/classfile/constantpool/ConstantPool;)Z";
const INT_BYTES: &str = "(IJ)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Pool,
    Direct,
    Reserve,
    Number(u32, bool),
    Bytes(bool),
    Patch,
    Bits,
    Index(bool),
    AnnotationNode,
    TypeAnnotation,
    Size,
}

fn fail_if<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Code) {
    c.push(If(E));
    throw(error, l, c);
    c.push(End);
}

impl Op {
    pub(in crate::wasm::bytecode::class_file) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let bytes = l.classes.load("[B")?;
        match self {
            Self::TypeAnnotation => return super::annotation_writer::type_use(l, c),
            Self::AnnotationNode => return super::annotation_writer::node(l, c),
            Self::Pool => field(id, 0, 0, c),
            Self::Size => field(id, SIZE, 0, c),
            Self::Direct => {
                field(id, 0, 0, c);
                c.extend([LocalGet(1), call(CPB, "canWriteDirect", DIRECT, l)?]);
            }
            Self::Reserve => {
                field(id, SIZE, 0, c);
                c.extend([LocalGet(1), I32Add, LocalTee(2), I32Const(0), I32LtS]);
                fail_if(Builtin::OutOfMemoryError, l, c);
                field(id, BYTES, 0, c);
                c.extend([
                    cast(bytes),
                    ArrayLen,
                    LocalTee(3),
                    LocalGet(2),
                    I32LtU,
                    If(E),
                    LocalGet(0),
                    cast(id),
                ]);
                field(id, BYTES, 0, c);
                c.extend([
                    LocalGet(3),
                    I32Const(1),
                    I32Shl,
                    LocalTee(3),
                    LocalGet(2),
                    LocalGet(3),
                    LocalGet(2),
                    I32GtS,
                    Select,
                    Call(static_call(
                        id,
                        Builtin::Streams(crate::wasm::bytecode::streams::Class::Arrays),
                        "copyOf",
                        "([BI)[B",
                        l,
                    )?),
                    put(id, BYTES),
                    End,
                ]);
                return Ok(vec![INT, INT]);
            }
            Self::Number(width, float) => {
                c.extend([LocalGet(0), I32Const(width as i32), LocalGet(1)]);
                if float {
                    use crate::wasm::bytecode::boxing::Primitive;
                    let (kind, name, desc) = if width == 8 {
                        (Primitive::Double, "doubleToLongBits", "(D)J")
                    } else {
                        (Primitive::Float, "floatToIntBits", "(F)I")
                    };
                    c.push(Call(l.call(
                        id,
                        &crate::java::classfile::MethodRef {
                            class: kind.wrapper().into(),
                            name: name.into(),
                            descriptor: desc.into(),
                        },
                        false,
                    )?));
                }
                if width != 8 {
                    c.push(I64ExtendI32U);
                }
                c.push(call(Buffer.builtin(), "writeIntBytes", INT_BYTES, l)?);
            }
            Self::Bits => {
                c.extend([
                    LocalGet(1),
                    I32Const(0),
                    I32LeS,
                    If(E),
                    Return,
                    End,
                    LocalGet(0),
                    LocalGet(1),
                    call(Buffer.builtin(), "reserveSpace", "(I)V", l)?,
                ]);
                field(id, SIZE, 0, c);
                c.push(LocalSet(3));
                code::start(4, 1, c);
                field(id, BYTES, 0, c);
                c.extend([
                    cast(bytes),
                    LocalGet(3),
                    LocalGet(4),
                    I32Add,
                    LocalGet(2),
                    LocalGet(1),
                    LocalGet(4),
                    I32Sub,
                    I32Const(1),
                    I32Sub,
                    I32Const(3),
                    I32Shl,
                    I64ExtendI32U,
                    I64ShrU,
                    I32WrapI64,
                    ArraySet(bytes),
                ]);
                code::end(4, c);
                c.extend([
                    LocalGet(0),
                    cast(id),
                    LocalGet(3),
                    LocalGet(1),
                    I32Add,
                    put(id, SIZE),
                ]);
                return Ok(vec![INT, INT]);
            }
            Self::Patch => {
                c.extend([LocalGet(1), I32Const(0), I32LtS]);
                fail_if(Builtin::ArrayIndexOutOfBoundsException, l, c);
                field(id, SIZE, 0, c);
                c.extend([
                    LocalSet(4),
                    LocalGet(0),
                    cast(id),
                    LocalGet(1),
                    put(id, SIZE),
                    LocalGet(0),
                    LocalGet(2),
                    LocalGet(3),
                    I64ExtendI32S,
                    call(Buffer.builtin(), "writeIntBytes", INT_BYTES, l)?,
                    LocalGet(0),
                    cast(id),
                    LocalGet(4),
                    put(id, SIZE),
                ]);
                return Ok(vec![INT]);
            }
            Self::Bytes(false) => {
                nonnull(1, l, c);
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    I32Const(0),
                    LocalGet(1),
                    cast(bytes),
                    ArrayLen,
                    call(Buffer.builtin(), "writeBytes", "([BII)V", l)?,
                ]);
            }
            Self::Bytes(true) => {
                nonnull(1, l, c);
                c.extend([
                    LocalGet(2),
                    LocalGet(1),
                    cast(bytes),
                    ArrayLen,
                    I32GtU,
                    LocalGet(3),
                    LocalGet(1),
                    cast(bytes),
                    ArrayLen,
                    LocalGet(2),
                    I32Sub,
                    I32GtU,
                    I32Or,
                ]);
                fail_if(Builtin::ArrayIndexOutOfBoundsException, l, c);
                c.extend([
                    LocalGet(0),
                    LocalGet(3),
                    call(Buffer.builtin(), "reserveSpace", "(I)V", l)?,
                ]);
                field(id, BYTES, 0, c);
                c.push(cast(bytes));
                field(id, SIZE, 0, c);
                c.extend([
                    LocalGet(1),
                    cast(bytes),
                    LocalGet(2),
                    LocalGet(3),
                    ArrayCopy {
                        array_type_index_dst: bytes,
                        array_type_index_src: bytes,
                    },
                    LocalGet(0),
                    cast(id),
                ]);
                field(id, SIZE, 0, c);
                c.extend([LocalGet(3), I32Add, put(id, SIZE)]);
            }
            Self::Index(nullable) => {
                if nullable {
                    c.extend([
                        LocalGet(1),
                        RefIsNull,
                        If(E),
                        LocalGet(0),
                        I32Const(0),
                        call(Buffer.builtin(), "writeU2", "(I)V", l)?,
                        Return,
                        End,
                    ]);
                }
                nonnull(1, l, c);
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    call(
                        PoolEntry.builtin(),
                        "constantPool",
                        "()Ljava/lang/classfile/constantpool/ConstantPool;",
                        l,
                    )?,
                    call(Buffer.builtin(), "canWriteDirect", DIRECT, l)?,
                    I32Eqz,
                    If(E),
                ]);
                // Import the original operands, never the source indices. Pool
                // factories recursively intern dependencies in the target pool.
                c.extend([
                    Block(E),
                    LocalGet(1),
                    call(PoolEntry.builtin(), "tag", "()I", l)?,
                    LocalSet(2),
                ]);
                for &(tag, kind) in parsed_pool::TYPES {
                    let (factory, desc, slots): (&str, &str, &[u32]) = match tag {
                        1 => ("utf8Entry", UTF_FACTORY, &[0]),
                        3 => (
                            "intEntry",
                            "(I)Ljava/lang/classfile/constantpool/IntegerEntry;",
                            &[0],
                        ),
                        4 => (
                            "floatEntry",
                            "(F)Ljava/lang/classfile/constantpool/FloatEntry;",
                            &[0],
                        ),
                        5 => (
                            "longEntry",
                            "(J)Ljava/lang/classfile/constantpool/LongEntry;",
                            &[0],
                        ),
                        6 => (
                            "doubleEntry",
                            "(D)Ljava/lang/classfile/constantpool/DoubleEntry;",
                            &[0],
                        ),
                        7 => ("classEntry", CLASS_UTF, &[0]),
                        8 => (
                            "stringEntry",
                            "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/StringEntry;",
                            &[0],
                        ),
                        9 => (
                            "fieldRefEntry",
                            "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/FieldRefEntry;",
                            &[0, 1],
                        ),
                        10 => (
                            "methodRefEntry",
                            "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/MethodRefEntry;",
                            &[0, 1],
                        ),
                        11 => (
                            "interfaceMethodRefEntry",
                            "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/InterfaceMethodRefEntry;",
                            &[0, 1],
                        ),
                        12 => (
                            "nameAndTypeEntry",
                            "(Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/NameAndTypeEntry;",
                            &[0, 1],
                        ),
                        15 => (
                            "methodHandleEntry",
                            "(ILjava/lang/classfile/constantpool/MemberRefEntry;)Ljava/lang/classfile/constantpool/MethodHandleEntry;",
                            &[0, 1],
                        ),
                        16 => (
                            "methodTypeEntry",
                            "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/MethodTypeEntry;",
                            &[0],
                        ),
                        17 => (
                            "constantDynamicEntry",
                            "(Ljava/lang/classfile/BootstrapMethodEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/ConstantDynamicEntry;",
                            &[1, 0],
                        ),
                        18 => (
                            "invokeDynamicEntry",
                            "(Ljava/lang/classfile/BootstrapMethodEntry;Ljava/lang/classfile/constantpool/NameAndTypeEntry;)Ljava/lang/classfile/constantpool/InvokeDynamicEntry;",
                            &[1, 0],
                        ),
                        19 => (
                            "moduleEntry",
                            "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/ModuleEntry;",
                            &[0],
                        ),
                        20 => (
                            "packageEntry",
                            "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/PackageEntry;",
                            &[0],
                        ),
                        _ => continue,
                    };
                    c.extend([LocalGet(2), I32Const(tag), I32Eq, If(E)]);
                    field(id, 0, 0, c);
                    let ty = l.classes.load_builtin(Builtin::MemberEntry(kind));
                    for &slot in slots {
                        field(ty, slot, 1, c);
                    }
                    c.extend([call(CPB, factory, desc, l)?, LocalSet(1), Br(1), End]);
                }
                throw(Builtin::UnsupportedOperationException, l, c);
                c.extend([
                    End,
                    End,
                    LocalGet(0),
                    LocalGet(1),
                    call(PoolEntry.builtin(), "index", "()I", l)?,
                    call(Buffer.builtin(), "writeU2", "(I)V", l)?,
                ]);
                return Ok(vec![INT]);
            }
        }
        Ok(vec![])
    }
}
