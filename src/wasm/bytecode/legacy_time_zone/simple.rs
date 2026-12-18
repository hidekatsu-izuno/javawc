use super::*;

pub(super) fn rule<R: Read + Seek>(
    operation: i32,
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let first = if operation == op::INIT {
        nonnull(2, linker, code);
        let zone = linker.classes.load_builtin(Zone.builtin());
        put(zone, ID, 0, W::LocalGet(2), code);
        code.extend([W::LocalGet(0), cast(zone)]);
        string_chars(2, linker, code);
        code.extend([
            W::LocalGet(1),
            W::Call(linker.import(Import::SimpleZoneNew)),
            W::StructSet {
                struct_type_index: zone,
                field_index: STATE,
            },
        ]);
        if count == 0 {
            return Ok(vec![]);
        }
        3
    } else {
        1
    };

    let diagnostic = first + count;
    let chars = linker.classes.load("[C")?;
    handle(0, linker, code);
    code.push(W::I32Const(operation));
    code.extend((first..diagnostic).map(W::LocalGet));
    code.extend([
        W::ArrayNewFixed {
            array_type_index: linker.classes.load("[I")?,
            array_size: count,
        },
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::SimpleZoneRule)),
        W::LocalTee(diagnostic),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_detail(
        linker.exception(Builtin::IllegalArgumentException),
        [
            W::LocalGet(diagnostic),
            cast(chars),
            W::StructNew(linker.runtime_string()),
        ],
        code,
    );
    code.push(W::End);
    Ok(vec![PAYLOAD])
}

pub(super) fn description<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(Builtin::Class, "getName", TEXT, linker)?),
    ]);
    handle(0, linker, code);
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load("[C")?),
        W::Call(linker.import(Import::SimpleZoneText)),
        W::StructNew(linker.runtime_string()),
        W::Call(linker.concatenate_strings(2)),
    ]);
    Ok(())
}
