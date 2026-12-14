//! JVM constant instructions expose symbolic descriptors, including the null bootstrap.
use super::*;

pub(super) fn value<R: Read + Seek>(
    kind: Kind,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    match kind {
        ArgumentConstantInstruction => {
            field(class, NUM, 0, c);
            boxed(Primitive::Int, class, l, c)?;
        }
        LoadConstantInstruction => {
            field(class, REF, 0, c);
            c.push(W::Call(virtual_call(
                Builtin::ClassFileApi(class_file::Class::LoadableConstantEntry),
                "constantValue",
                "()Ljava/lang/constant/ConstantDesc;",
                l,
            )?));
        }
        IntrinsicConstantInstruction => {
            let enum_type = l.classes.load_builtin(OP);
            for code in 1..=15 {
                field(class, 0, 0, c);
                c.extend([
                    cast(enum_type),
                    W::StructGet {
                        struct_type_index: enum_type,
                        field_index: 1,
                    },
                    W::I32Const(code),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                match code {
                    1 => constant(class_file::constants::OWNER, "NULL", l, c),
                    2..=8 => {
                        c.push(W::I32Const(code - 3));
                        boxed(Primitive::Int, class, l, c)?
                    }
                    9..=10 => {
                        c.push(W::I64Const(i64::from(code - 9)));
                        boxed(Primitive::Long, class, l, c)?
                    }
                    11..=13 => {
                        c.push(W::F32Const(((code - 11) as f32).into()));
                        boxed(Primitive::Float, class, l, c)?
                    }
                    _ => {
                        c.push(W::F64Const((f64::from(code - 14)).into()));
                        boxed(Primitive::Double, class, l, c)?
                    }
                }
                c.extend([W::Return, W::End])
            }
            throw(BAD, l, c)
        }
        _ => unreachable!("not a constant instruction"),
    }
    Ok(())
}
fn boxed<R: Read + Seek>(
    p: Primitive,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let desc = format!("({})L{};", p.descriptor(), p.wrapper());
    c.push(W::Call(static_call(
        class,
        Builtin::Wrapper(p),
        "valueOf",
        &desc,
        l,
    )?));
    Ok(())
}
