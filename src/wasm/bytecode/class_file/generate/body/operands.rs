//! Replay decoded operands via the regular emitters so max_locals, stack
//! effects and wide encodings follow the same rules as newly generated code.
use super::*;
use crate::wasm::bytecode::boxing::Primitive;

pub(super) fn with<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let cb = CodeBuilder.builtin();
    for (name, method) in [
        ("LoadInstruction", "loadLocal"),
        ("StoreInstruction", "storeLocal"),
        ("IncrementInstruction", "iinc"),
        ("ConstantInstruction$ArgumentConstantInstruction", "push"),
        ("ConstantInstruction$LoadConstantInstruction", "ldc"),
    ] {
        let owner = Builtin::by_name(&format!("java/lang/classfile/instruction/{name}")).unwrap();
        let ty = l.classes.load_builtin(owner);
        c.push(LocalGet(1));
        l.type_test(ty, c);
        c.push(If(E));
        match method {
            "loadLocal" | "storeLocal" => {
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    call(owner, "typeKind", "()Ljava/lang/classfile/TypeKind;", l)?,
                    LocalGet(1),
                    call(owner, "slot", "()I", l)?,
                    call(
                        cb,
                        method,
                        "(Ljava/lang/classfile/TypeKind;I)Ljava/lang/classfile/CodeBuilder;",
                        l,
                    )?,
                ]);
            }
            "iinc" => {
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    call(owner, "slot", "()I", l)?,
                    LocalGet(1),
                    call(owner, "constant", "()I", l)?,
                    call(cb, method, "(II)Ljava/lang/classfile/CodeBuilder;", l)?,
                ]);
            }
            "push" => {
                c.extend([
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
                    I32Const(16),
                    I32Eq,
                    If(BlockType::Result(PAYLOAD)),
                ]);
                for push in ["bipush", "sipush"] {
                    if push == "sipush" {
                        c.push(Else);
                    }
                    c.extend([
                        LocalGet(0),
                        LocalGet(1),
                        call(owner, "constantValue", "()Ljava/lang/Integer;", l)?,
                        call(Builtin::Wrapper(Primitive::Int), "intValue", "()I", l)?,
                        call(cb, push, "(I)Ljava/lang/classfile/CodeBuilder;", l)?,
                    ]);
                }
                c.push(End);
            }
            "ldc" => {
                c.extend([
LocalGet(0),LocalGet(1),
call(owner,"constantEntry","()Ljava/lang/classfile/constantpool/LoadableConstantEntry;",l)?,
call(cb,"ldc","(Ljava/lang/classfile/constantpool/LoadableConstantEntry;)Ljava/lang/classfile/CodeBuilder;",l)?]);
            }
            _ => unreachable!(),
        }
        c.extend([Return, End]);
    }
    Ok(())
}
