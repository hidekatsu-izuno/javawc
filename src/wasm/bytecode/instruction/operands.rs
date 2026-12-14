use super::*;
pub(super) fn emit<R: Read + Seek>(
    k: Kind,
    name: &str,
    d: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match name {
        "opcode" => field(class, 0, 0, c),
        "sizeInBytes" => {
            field(class, 0, 0, c);
            c.push(W::Call(virtual_call(OP, "sizeIfFixed", "()I", l)?));
        }
        "constantValue" => constants::value(k, class, l, c)?,
        "typeKind" if k == NewPrimitiveArrayInstruction => field(class, REF, 0, c),
        "typeKind" if k == ArgumentConstantInstruction => constant(TYPE, "INT", l, c),
        "typeKind" if k == LoadConstantInstruction => {
            field(class, REF, 0, c);
            c.push(W::Call(virtual_call(
                contract("java/lang/classfile/constantpool/LoadableConstantEntry"),
                "typeKind",
                "()Ljava/lang/classfile/TypeKind;",
                l,
            )?))
        }
        "fromType" | "toType" | "typeKind" => {
            for op in factory::variants(k) {
                field(class, 0, 0, c);
                constant(OP, op, l, c);
                c.extend([W::RefEq, W::If(BlockType::Empty)]);
                let ch = op.as_bytes()[if name == "toType" { 2 } else { 0 }];
                constant(TYPE, factory::letter(ch), l, c);
                c.extend([W::Return, W::End]);
            }
            c.push(W::Unreachable)
        }
        _ if matches!(
            k,
            InvokeInstruction | FieldInstruction | InvokeDynamicInstruction
        ) || matches!(name, "typeSymbol" | "signatureSymbol") =>
        {
            return members::get(k, name, d, class, l, c);
        }
        _ => {
            let slot = match name {
                "slot" | "caseValue" | "line" | "lowValue" => NUM,
                "dimensions" | "constant" | "highValue" => NUM + 1,
                "characterRangeStart" => NUM + 2,
                "characterRangeEnd" => NUM + 3,
                "flags" => NUM + 4,
                "target" if k == SwitchCase => REF + 1,
                "target" | "label" | "handler" | "constantEntry" | "className"
                | "componentType" | "arrayType" => REF,
                "tryStart" | "name" => REF + 1,
                "tryEnd" | "signature" => REF + 2,
                "type" if k == TypeCheckInstruction => REF,
                "type" => REF + 2,
                "startScope" if k == CharacterRange => REF,
                "endScope" if k == CharacterRange => REF + 1,
                "startScope" | "catchType" => REF + 3,
                "endScope" => REF + 4,
                "defaultTarget" if k == TableSwitchInstruction => REF + 2,
                "cases" if k == TableSwitchInstruction => REF + 3,
                "defaultTarget" => REF,
                "cases" => REF + 1,
                _ => anyhow::bail!("unknown instruction accessor {}.{name}{d}", k.name()),
            };
            field(class, slot, 0, c)
        }
    }
    Ok(vec![])
}
