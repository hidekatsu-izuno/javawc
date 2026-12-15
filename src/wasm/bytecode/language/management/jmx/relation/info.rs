//! Degree -1 denotes unbounded cardinality, including in a degree check.
use super::*;
const DECIMAL: &str = "(I)Ljava/lang/String;";
pub(super) fn init<R: Read + Seek>(
    n: u32,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    required(1, INVALID, l, c);
    if n != 1 {
        required(2, INVALID, l, c);
    }
    if n == 7 {
        let invalid = l.exception(builtin(InvalidRoleInfoException));
        let decimal = static_call(class, Builtin::String, "valueOf", DECIMAL, l)?;
        c.extend([
            W::LocalGet(6),
            W::I32Const(-1),
            W::I32Ne,
            W::LocalGet(5),
            W::I32Const(-1),
            W::I32Eq,
            W::LocalGet(5),
            W::LocalGet(6),
            W::I32GtS,
            W::I32Or,
            W::I32And,
            W::If(BlockType::Empty),
            W::Call(word("Minimum degree ", l)),
            W::LocalGet(5),
            W::Call(decimal),
            W::Call(word(" is greater than maximum degree ", l)),
            W::LocalGet(6),
            W::Call(decimal),
            W::Call(l.concatenate_strings(4)),
            W::LocalSet(8),
        ]);
        exceptions::throw_new_with_message(invalid, W::LocalGet(8), c);
        c.extend([
            W::End,
            W::LocalGet(5),
            W::I32Const(-1),
            W::I32LtS,
            W::LocalGet(6),
            W::I32Const(-1),
            W::I32LtS,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            invalid,
            W::Call(word(
                "Minimum or maximum degree has an illegal value, must be [0, ROLE_CARDINALITY_INFINITY].",
                l,
            )),
            c,
        );
        c.push(W::End);
    }
    for index in 0..7 {
        c.extend([W::LocalGet(0), cast(class)]);
        if n == 1 {
            let (name, desc) = [
                ("getName", STR),
                ("getRefMBeanClassName", STR),
                ("isReadable", "()Z"),
                ("isWritable", "()Z"),
                ("getMinDegree", "()I"),
                ("getMaxDegree", "()I"),
                ("getDescription", STR),
            ][index as usize];
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(builtin(RoleInfo), name, desc, l)?),
            ]);
        } else if index < n {
            c.push(W::LocalGet(index + 1));
        } else if index == 6 {
            c.push(W::RefNull(NULL_REF));
        } else {
            c.push(W::I32Const(1));
        }
        c.push(W::StructSet {
            struct_type_index: class,
            field_index: index,
        });
    }
    Ok(if n == 7 { vec![PAYLOAD] } else { vec![] })
}
pub(super) fn check(min: bool, class: u32, c: &mut Vec<W<'static>>) {
    let slot = if min { 4 } else { 5 };
    c.extend([W::LocalGet(1), W::I32Const(-1), W::I32GeS]);
    field(class, slot, 0, c);
    c.extend([W::I32Const(-1), W::I32Eq, W::LocalGet(1)]);
    field(class, slot, 0, c);
    c.push(if min { W::I32GeS } else { W::I32LeS });
    if !min {
        c.extend([W::LocalGet(1), W::I32Const(-1), W::I32Ne, W::I32And]);
    }
    c.extend([W::I32Or, W::I32And]);
}
pub(super) fn text<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for (index, label) in [
        (0, "role info name: "),
        (2, "; isReadable: "),
        (3, "; isWritable: "),
        (6, "; description: "),
        (4, "; minimum degree: "),
        (5, "; maximum degree: "),
        (1, "; MBean class: "),
    ] {
        c.push(W::Call(word(label, l)));
        field(class, index, 0, c);
        let desc = match index {
            2 | 3 => "(Z)Ljava/lang/String;",
            4 | 5 => DECIMAL,
            _ => "(Ljava/lang/Object;)Ljava/lang/String;",
        };
        c.push(W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            desc,
            l,
        )?));
        if index != 0 {
            c.push(W::Call(l.concatenate_strings(3)));
        } else {
            c.push(W::Call(l.concatenate_strings(2)));
        }
    }
    Ok(())
}
