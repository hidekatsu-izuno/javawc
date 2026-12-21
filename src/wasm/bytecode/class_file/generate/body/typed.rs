//! TypeKind dispatch shares the concrete opcode methods so that generic and
//! named forms use identical slot widths, stack effects and compact encodings.
use super::*;

// Reuse the builder's pool indexing and operand stack accounting when
// allocation instructions arrive as CodeElements.
pub(super) fn with<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    const ENTRY: &str = "()Ljava/lang/classfile/constantpool/ClassEntry;";
    const SINGLE: &str =
        "(Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/CodeBuilder;";
    let check = Builtin::by_name("java/lang/classfile/instruction/TypeCheckInstruction").unwrap();
    let ty = l.classes.load_builtin(check);
    c.push(LocalGet(1));
    l.type_test(ty, c);
    c.extend([
        If(E),
        LocalGet(1),
        call(
            Builtin::by_name("java/lang/classfile/Instruction").unwrap(),
            "opcode",
            "()Ljava/lang/classfile/Opcode;",
            l,
        )?,
        call(
            Builtin::Opcodes(opcodes::Class::Opcode),
            "bytecode",
            "()I",
            l,
        )?,
        I32Const(192),
        I32Eq,
        If(BlockType::Result(PAYLOAD)),
    ]);
    for method in ["checkcast", "instanceOf"] {
        if method == "instanceOf" {
            c.push(Else);
        }
        c.extend([
            LocalGet(0),
            LocalGet(1),
            call(check, "type", ENTRY, l)?,
            call(CodeBuilder.builtin(), method, SINGLE, l)?,
        ]);
    }
    c.extend([End, Return, End]);
    for (name, getter, result, method, desc) in [
        (
            "java/lang/classfile/instruction/NewObjectInstruction",
            "className",
            ENTRY,
            "new_",
            SINGLE,
        ),
        (
            "java/lang/classfile/instruction/NewReferenceArrayInstruction",
            "componentType",
            ENTRY,
            "anewarray",
            SINGLE,
        ),
        (
            "java/lang/classfile/instruction/NewPrimitiveArrayInstruction",
            "typeKind",
            "()Ljava/lang/classfile/TypeKind;",
            "newarray",
            "(Ljava/lang/classfile/TypeKind;)Ljava/lang/classfile/CodeBuilder;",
        ),
        (
            "java/lang/classfile/instruction/NewMultiArrayInstruction",
            "arrayType",
            ENTRY,
            "multianewarray",
            "(Ljava/lang/classfile/constantpool/ClassEntry;I)Ljava/lang/classfile/CodeBuilder;",
        ),
    ] {
        let owner = Builtin::by_name(name).unwrap();
        let ty = l.classes.load_builtin(owner);
        c.push(LocalGet(1));
        l.type_test(ty, c);
        c.extend([
            If(E),
            LocalGet(0),
            LocalGet(1),
            call(owner, getter, result, l)?,
        ]);
        if method == "multianewarray" {
            c.extend([LocalGet(1), call(owner, "dimensions", "()I", l)?]);
        }
        c.extend([call(CodeBuilder.builtin(), method, desc, l)?, Return, End]);
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Typed {
    Local(bool),
    Array(bool),
    Return,
    Convert,
    NewArray,
    Multi(bool),
}
const NO_ARGS: &str = "()Ljava/lang/classfile/CodeBuilder;";
const SLOT: &str = "(I)Ljava/lang/classfile/CodeBuilder;";
const BAD: Builtin = Builtin::IllegalArgumentException;

impl Typed {
    pub(super) fn emit<R: Read + Seek>(
        self,
        b: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        nonnull(1, l, c);
        let cb = CodeBuilder.builtin();
        let tk = l.builtin_instance(TK);
        match self {
            Self::Multi(symbol) => {
                c.extend([LocalGet(2), I32Const(1), I32Sub, I32Const(254), I32GtU]);
                reject(BAD, l, c);
                if symbol {
                    field(b, 0, 0, c);
                    c.extend([
                        LocalGet(1),
                        call(CPB, "classEntry", CLASS_DESC, l)?,
                        LocalSet(1),
                    ]);
                }
                adjust(b, LocalGet(2), I32Const(1), false, l, c);
                byte(b, I32Const(197), l, c)?;
                field(b, BUF, 0, c);
                c.extend([
                    LocalGet(1),
                    call(
                        Buffer.builtin(),
                        "writeIndex",
                        "(Ljava/lang/classfile/constantpool/PoolEntry;)V",
                        l,
                    )?,
                ]);
                byte(b, LocalGet(2), l, c)?;
            }
            Self::NewArray => {
                field(tk, 1, 1, c);
                c.extend([I32Const(8), I32GeU]);
                reject(BAD, l, c);
                stack(b, 1, 1, false, l, c);
                byte(b, I32Const(188), l, c)?;
                field(b, BUF, 0, c);
                c.extend([
                    LocalGet(1),
                    call(TK, "newarrayCode", "()I", l)?,
                    call(Buffer.builtin(), "writeU1", "(I)V", l)?,
                ]);
            }
            Self::Convert => {
                nonnull(2, l, c);
                // Narrow integer kinds first use the JVM int representation.
                for local in [1, 2] {
                    c.extend([
                        LocalGet(local),
                        call(TK, "asLoadable", "()Ljava/lang/classfile/TypeKind;", l)?,
                        LocalSet(local + 2),
                    ]);
                }
                c.extend([LocalGet(3), LocalGet(4), RefEq, I32Eqz, If(E), Block(E)]);
                for (from, row) in [
                    ["", "i2l", "i2f", "i2d"],
                    ["l2i", "", "l2f", "l2d"],
                    ["f2i", "f2l", "", "f2d"],
                    ["d2i", "d2l", "d2f", ""],
                ]
                .iter()
                .enumerate()
                {
                    for (to, name) in row.iter().enumerate() {
                        if name.is_empty() {
                            continue;
                        }
                        field(tk, 1, 3, c);
                        c.extend([I32Const(4 + from as i32), I32Eq]);
                        field(tk, 1, 4, c);
                        c.extend([
                            I32Const(4 + to as i32),
                            I32Eq,
                            I32And,
                            If(E),
                            LocalGet(0),
                            call(cb, name, NO_ARGS, l)?,
                            Drop,
                            Br(1),
                            End,
                        ]);
                    }
                }
                // OpenJDK's conversion switch has no operation for a nonnumeric
                // destination. A nonnumeric source cannot convert to a number.
                field(tk, 1, 4, c);
                c.extend([I32Const(8), I32LtU]);
                reject(BAD, l, c);
                c.extend([End, End]);
                for (i, name) in ["iand", "i2b", "i2c", "i2s"].iter().enumerate() {
                    field(tk, 1, 2, c);
                    c.extend([I32Const(i as i32), I32Eq, If(E), LocalGet(0)]);
                    if i == 0 {
                        c.push(call(cb, "iconst_1", NO_ARGS, l)?);
                    }
                    c.extend([call(cb, name, NO_ARGS, l)?, Return, End]);
                }
                c.push(LocalGet(0));
                return Ok(vec![PAYLOAD, PAYLOAD]);
            }
            _ => {
                let names: &[&str] = match self {
                    Self::Local(false) => &["iload", "lload", "fload", "dload", "aload"],
                    Self::Local(true) => &["istore", "lstore", "fstore", "dstore", "astore"],
                    Self::Return => &[
                        "ireturn", "lreturn", "freturn", "dreturn", "areturn", "return_",
                    ],
                    Self::Array(false) => &[
                        "baload", "baload", "caload", "saload", "iaload", "laload", "faload",
                        "daload", "aaload",
                    ],
                    Self::Array(true) => &[
                        "bastore", "bastore", "castore", "sastore", "iastore", "lastore",
                        "fastore", "dastore", "aastore",
                    ],
                    _ => unreachable!(),
                };
                let base = if matches!(self, Self::Array(_)) {
                    0
                } else {
                    c.extend([
                        LocalGet(1),
                        call(TK, "asLoadable", "()Ljava/lang/classfile/TypeKind;", l)?,
                        LocalSet(1),
                    ]);
                    4
                };
                for (i, name) in names.iter().enumerate() {
                    field(tk, 1, 1, c);
                    c.extend([I32Const(base + i as i32), I32Eq, If(E), LocalGet(0)]);
                    let desc = if matches!(self, Self::Local(_)) {
                        c.push(LocalGet(2));
                        SLOT
                    } else {
                        NO_ARGS
                    };
                    c.extend([call(cb, name, desc, l)?, Return, End]);
                }
                throw(BAD, l, c);
            }
        }
        c.push(LocalGet(0));
        Ok(vec![])
    }
}
