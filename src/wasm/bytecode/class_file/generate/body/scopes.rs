//! Keep scoped debug elements until the end label has a bytecode offset.
//! Attribute order is independent of the order the three kinds were submitted.
use super::*;
use crate::wasm::bytecode::instruction;
const LIST_T: Builtin = Builtin::Collections(Collection::List);
const DATA: u32 = 30;
pub(super) const COUNT: u32 = 31;
const INDEX: &str = "(Ljava/lang/classfile/constantpool/PoolEntry;)V";
#[derive(Clone, Copy, PartialEq)]
pub(in crate::wasm::bytecode) enum Scope {
    Range,
    Variable,
    Generic,
}
const KINDS: [Scope; 3] = [Scope::Range, Scope::Variable, Scope::Generic];

impl Scope {
    fn slot(self) -> u32 {
        27 + self as u32
    }
    fn name(self) -> &'static str {
        match self {
            Self::Range => "CharacterRange",
            Self::Variable => "LocalVariable",
            Self::Generic => "LocalVariableType",
        }
    }
    fn owner(self) -> Builtin {
        Builtin::by_name(&format!("java/lang/classfile/instruction/{}", self.name())).unwrap()
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        b: u32,
        symbol: bool,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let desc = match self {
            Self::Range => {
                "(Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;III)Ljava/lang/classfile/instruction/CharacterRange;"
            }
            Self::Variable => {
                "(ILjava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;)Ljava/lang/classfile/instruction/LocalVariable;"
            }
            Self::Generic => {
                "(ILjava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/Label;Ljava/lang/classfile/Label;)Ljava/lang/classfile/instruction/LocalVariableType;"
            }
        };
        c.extend([LocalGet(0), LocalGet(1)]);
        if symbol {
            field(b, 0, 0, c);
            c.extend([LocalGet(2), call(CPB, "utf8Entry", UTF_FACTORY, l)?]);
            field(b, 0, 0, c);
            c.push(LocalGet(3));
            if self == Self::Generic {
                let sig = Builtin::by_name("java/lang/classfile/Signature").unwrap();
                c.extend([
                    call(sig, "signatureString", TEXT, l)?,
                    call(CPB, "utf8Entry", UTF_FACTORY, l)?,
                ]);
            } else {
                c.push(call(
                    CPB,
                    "utf8Entry",
                    "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/Utf8Entry;",
                    l,
                )?);
            }
        } else {
            c.extend([LocalGet(2), LocalGet(3)]);
        }
        c.extend([
            LocalGet(4),
            LocalGet(5),
            Call(static_call(id, self.owner(), "of", desc, l)?),
            call(DirectCodeBuilder.builtin(), "with", WITH, l)?,
        ]);
        Ok(vec![])
    }
}

pub(super) fn with<R: Read + Seek>(id: u32, b: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let (list, ctor) =
        collections::constructor(id, Builtin::Collections(Collection::ArrayList), "()V", l)?;
    for kind in KINDS {
        let slot = kind.slot();
        let ty = l.classes.load_builtin(kind.owner());
        c.push(LocalGet(1));
        l.type_test(ty, c);
        c.push(If(E));
        field(b, slot, 0, c);
        c.extend([
            RefIsNull,
            If(E),
            LocalGet(0),
            cast(b),
            StructNewDefault(list),
            put(b, slot),
        ]);
        field(b, slot, 0, c);
        c.extend([Call(ctor), End]);
        field(b, slot, 0, c);
        c.extend([
            LocalGet(1),
            call(LIST_T, "add", "(Ljava/lang/Object;)Z", l)?,
            Drop,
            LocalGet(0),
            Return,
            End,
        ]);
    }
    Ok(())
}

// Type annotations and debug tables share the Code attribute buffer.
pub(super) fn begin_attribute<R: Read + Seek>(
    b: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let bytes = l.classes.load("[B")?;
    let w = Buffer.builtin();
    field(b, DATA, 8, c);
    c.extend([RefIsNull, If(E), LocalGet(8), cast(b)]);
    field(b, 0, 8, c);
    c.extend([
        I32Const(64),
        ArrayNewDefault(bytes),
        I32Const(0),
        StructNew(l.builtin_instance(w)),
        put(b, DATA),
        End,
    ]);
    field(b, DATA, 8, c);
    c.extend([LocalSet(3), LocalGet(8), cast(b)]);
    field(b, COUNT, 8, c);
    c.extend([I32Const(1), I32Add, put(b, COUNT)]);
    Ok(())
}

// $finish locals 2 and 3 hold the element and output, 4..7 are
// the row index, row count and resolved start and end offsets.
pub(super) fn finish<R: Read + Seek>(b: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let label = instruction::label_type(l);
    let w = Buffer.builtin();
    let u2 = call(w, "writeU2", "(I)V", l)?;
    let int = call(w, "writeInt", "(I)V", l)?;
    let index = call(w, "writeIndex", INDEX, l)?;
    // OpenJDK retains explicit lineNumber calls even when line numbers
    // from a parsed method would be dropped during traversal.
    c.push(LocalGet(10));
    c.extend([I32Const(abi::DROP_DEBUG), I32And, I32Eqz, If(E)]);
    for kind in KINDS {
        let slot = kind.slot();
        let owner = kind.owner();
        let range = kind == Scope::Range;
        field(b, slot, 8, c);
        c.extend([RefIsNull, I32Eqz, If(E)]);
        begin_attribute(b, l, c)?;
        field(b, slot, 8, c);
        c.extend([call(LIST_T, "size", "()I", l)?, LocalSet(5)]);
        c.push(LocalGet(3));
        field(b, 0, 8, c);
        let name = match kind {
            Scope::Range => "CharacterRangeTable",
            Scope::Variable => "LocalVariableTable",
            Scope::Generic => "LocalVariableTypeTable",
        };
        c.extend([
            Call(word(name, l)),
            call(CPB, "utf8Entry", UTF_FACTORY, l)?,
            index.clone(),
            // Reserve length and count until all live ranges have been emitted.
            LocalGet(3),
            call(w, "size", "()I", l)?,
            LocalSet(11),
            LocalGet(3),
            I32Const(0),
            int.clone(),
            LocalGet(3),
            I32Const(0),
            u2.clone(),
            I32Const(0),
            LocalSet(12),
        ]);
        code::start(4, 5, c);
        field(b, slot, 8, c);
        c.extend([
            LocalGet(4),
            call(LIST_T, "get", "(I)Ljava/lang/Object;", l)?,
            LocalSet(2),
        ]);
        for (method, local) in [("startScope", 6), ("endScope", 7)] {
            c.extend([
                LocalGet(8),
                LocalGet(2),
                call(owner, method, "()Ljava/lang/classfile/Label;", l)?,
                branches::mapping(l)?,
                cast(label),
                StructGet {
                    struct_type_index: label,
                    field_index: branches::OWNER,
                },
                LocalGet(8),
                RefEq,
                I32Eqz,
            ]);
            reject(Builtin::IllegalArgumentException, l, c);
            c.extend([
                LocalGet(8),
                LocalGet(2),
                call(owner, method, "()Ljava/lang/classfile/Label;", l)?,
                branches::mapping(l)?,
                cast(label),
                StructGet {
                    struct_type_index: label,
                    field_index: branches::BCI,
                },
                LocalSet(local),
            ]);
        }
        c.extend([
            LocalGet(6),
            LocalGet(7),
            I32Or,
            I32Const(0),
            I32LtS,
            If(E),
            LocalGet(10),
            I32Const(options::DROP_DEAD_LABELS),
            I32And,
            I32Eqz,
        ]);
        reject(Builtin::IllegalArgumentException, l, c);
        c.extend([Else, LocalGet(12), I32Const(1), I32Add, LocalSet(12)]);
        c.extend([
            LocalGet(3),
            LocalGet(6),
            u2.clone(),
            LocalGet(3),
            LocalGet(7),
            if range { I32Const(1) } else { LocalGet(6) },
            I32Sub,
            u2.clone(),
        ]);
        if range {
            for method in ["characterRangeStart", "characterRangeEnd"] {
                c.extend([
                    LocalGet(3),
                    LocalGet(2),
                    call(owner, method, "()I", l)?,
                    int.clone(),
                ]);
            }
        } else {
            for method in [
                "name",
                if kind == Scope::Generic {
                    "signature"
                } else {
                    "type"
                },
            ] {
                c.extend([
                    LocalGet(3),
                    LocalGet(2),
                    call(owner, method, UTF8, l)?,
                    index.clone(),
                ]);
            }
        }
        c.extend([
            LocalGet(3),
            LocalGet(2),
            call(owner, if range { "flags" } else { "slot" }, "()I", l)?,
            u2.clone(),
        ]);
        c.push(End);
        code::end(4, c);
        c.extend([LocalGet(12), I32Const(65535), I32GtU]);
        reject(Builtin::IllegalArgumentException, l, c);
        let patch = call(w, "patchInt", "(III)V", l)?;
        c.extend([
            LocalGet(3),
            LocalGet(11),
            I32Const(4),
            LocalGet(12),
            I32Const(if range { 14 } else { 10 }),
            I32Mul,
            I32Const(2),
            I32Add,
            patch.clone(),
            LocalGet(3),
            LocalGet(11),
            I32Const(4),
            I32Add,
            I32Const(2),
            LocalGet(12),
            patch,
        ]);
        c.push(End);
    }
    c.push(End);
    Ok(())
}

pub(super) fn size<R: Read + Seek>(
    b: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    field(b, COUNT, tmp, c);
    c.push(If(BlockType::Result(INT)));
    field(b, DATA, tmp, c);
    c.extend([
        call(Buffer.builtin(), "size", "()I", l)?,
        Else,
        I32Const(0),
        End,
        I32Add,
    ]);
    Ok(())
}

pub(super) fn write<R: Read + Seek>(
    b: u32,
    tmp: u32,
    tail: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let w = Buffer.builtin();
    field(b, COUNT, tmp, c);
    c.extend([If(E), LocalGet(tail)]);
    field(b, DATA, tmp, c);
    let buf = l.builtin_instance(w);
    c.extend([
        cast(buf),
        StructGet {
            struct_type_index: buf,
            field_index: writer::BYTES,
        },
        I32Const(0),
    ]);
    field(b, DATA, tmp, c);
    c.extend([
        call(w, "size", "()I", l)?,
        call(w, "writeBytes", "([BII)V", l)?,
        End,
    ]);
    Ok(())
}
