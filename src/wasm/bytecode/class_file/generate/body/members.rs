//! Opcode-selected field and method operations use the same encoders as
//! their named counterparts, including invokeinterface's argument word count.
use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Member {
    Field,
    FieldSymbol,
    Invoke,
    InvokeSymbol,
}

const FIELD: &str = "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/constantpool/FieldRefEntry;)Ljava/lang/classfile/CodeBuilder;";
const INVOKE: &str = "(Ljava/lang/classfile/Opcode;Ljava/lang/classfile/constantpool/MemberRefEntry;)Ljava/lang/classfile/CodeBuilder;";
const BAD: Builtin = Builtin::IllegalArgumentException;

impl Member {
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        nonnull(1, l, c);
        nonnull(2, l, c);
        let cb = CodeBuilder.builtin();
        let method = matches!(self, Self::Invoke | Self::InvokeSymbol);
        let symbolic = matches!(self, Self::FieldSymbol | Self::InvokeSymbol);
        let slot = match self {
            Self::Field | Self::Invoke => 3,
            Self::FieldSymbol => 5,
            Self::InvokeSymbol => 6,
        };
        if symbolic {
            nonnull(3, l, c);
            nonnull(4, l, c);
        }
        c.extend([
            LocalGet(1),
            call(
                Builtin::Opcodes(opcodes::Class::Opcode),
                "bytecode",
                "()I",
                l,
            )?,
            LocalSet(slot),
        ]);
        let names = if method {
            [
                "invokevirtual",
                "invokespecial",
                "invokestatic",
                "invokeinterface",
            ]
        } else {
            ["getstatic", "putstatic", "getfield", "putfield"]
        };
        for (index, name) in names.iter().enumerate() {
            let op = if method { 182 } else { 178 } + index as i32;
            c.extend([LocalGet(slot), I32Const(op), I32Eq, If(E)]);
            if symbolic {
                if op == 182 || op == 185 {
                    c.extend([LocalGet(5), I32Const(i32::from(op == 185)), I32Ne]);
                    reject(BAD, l, c);
                }
                c.extend([LocalGet(0), LocalGet(2), LocalGet(3), LocalGet(4)]);
                let desc = match op {
                    178..=181 => {
                        "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/CodeBuilder;"
                    }
                    183 | 184 => {
                        c.push(LocalGet(5));
                        "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;Z)Ljava/lang/classfile/CodeBuilder;"
                    }
                    _ => {
                        "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/MethodTypeDesc;)Ljava/lang/classfile/CodeBuilder;"
                    }
                };
                c.extend([call(cb, name, desc, l)?, Return]);
            } else if method {
                for (entry, desc) in [
                    (
                        M::MethodRefEntry,
                        "(Ljava/lang/classfile/constantpool/MethodRefEntry;)Ljava/lang/classfile/CodeBuilder;",
                    ),
                    (
                        M::InterfaceMethodRefEntry,
                        "(Ljava/lang/classfile/constantpool/InterfaceMethodRefEntry;)Ljava/lang/classfile/CodeBuilder;",
                    ),
                ] {
                    if matches!(
                        (op, entry),
                        (182, M::InterfaceMethodRefEntry) | (185, M::MethodRefEntry)
                    ) {
                        continue;
                    }
                    let ty = l.classes.load_builtin(Builtin::MemberEntry(entry));
                    c.push(LocalGet(2));
                    l.type_test(ty, c);
                    c.extend([
                        If(E),
                        LocalGet(0),
                        LocalGet(2),
                        call(cb, name, desc, l)?,
                        Return,
                        End,
                    ]);
                }
                throw(BAD, l, c);
            } else {
                c.extend([LocalGet(0),LocalGet(2),call(cb,name,"(Ljava/lang/classfile/constantpool/FieldRefEntry;)Ljava/lang/classfile/CodeBuilder;",l)?,Return]);
            }
            c.push(End);
        }
        throw(BAD, l, c);
        Ok(vec![INT])
    }
}

pub(super) fn with<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let ins = Builtin::by_name("java/lang/classfile/Instruction").unwrap();
    for (class, getter, result, name, desc) in [
        (
            "java/lang/classfile/instruction/FieldInstruction",
            "field",
            "()Ljava/lang/classfile/constantpool/FieldRefEntry;",
            "fieldAccess",
            FIELD,
        ),
        (
            "java/lang/classfile/instruction/InvokeInstruction",
            "method",
            "()Ljava/lang/classfile/constantpool/MemberRefEntry;",
            "invoke",
            INVOKE,
        ),
        (
            "java/lang/classfile/instruction/InvokeDynamicInstruction",
            "invokedynamic",
            "()Ljava/lang/classfile/constantpool/InvokeDynamicEntry;",
            "invokedynamic",
            "(Ljava/lang/classfile/constantpool/InvokeDynamicEntry;)Ljava/lang/classfile/CodeBuilder;",
        ),
    ] {
        let owner = Builtin::by_name(class).unwrap();
        let ty = l.classes.load_builtin(owner);
        c.push(LocalGet(1));
        l.type_test(ty, c);
        c.extend([If(E), LocalGet(0)]);
        if name != "invokedynamic" {
            c.extend([
                LocalGet(1),
                call(ins, "opcode", "()Ljava/lang/classfile/Opcode;", l)?,
            ]);
        }
        c.extend([
            LocalGet(1),
            call(owner, getter, result, l)?,
            call(CodeBuilder.builtin(), name, desc, l)?,
            Return,
            End,
        ]);
    }
    Ok(())
}
