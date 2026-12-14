//! Collect into a mutable container and take a null-rejecting snapshot at finish.
use super::*;
use crate::wasm::bytecode::concat;

pub(super) fn factory<R: Read + Seek>(
    finisher: Class,
    parameters: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if finisher == MapCopyFinisher {
        let require = static_method(
            "java/util/Objects",
            "requireNonNull",
            "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/Object;",
            linker,
        )?;
        for (i, name) in ["keyMapper", "valueMapper", "mergeFunction"]
            .iter()
            .take(parameters as usize)
            .enumerate()
        {
            code.extend([
                W::LocalGet(i as u32),
                W::Call(concat::word(name, linker)),
                W::Call(require),
                W::Drop,
            ]);
        }
        to_map::components(parameters, GroupMapSupplier, linker, code);
    } else {
        code.extend([
            W::I32Const(i32::from(finisher == SetCopyFinisher)),
            W::StructNew(instance(CollectionSupplier, linker)),
            W::StructNewDefault(instance(CollectionAccumulator, linker)),
            W::StructNewDefault(instance(CollectionCombiner, linker)),
        ]);
    }
    code.push(W::StructNewDefault(instance(finisher, linker)));
    if finisher == SetCopyFinisher {
        characteristic("UNORDERED", linker, code);
        code.push(W::Call(static_method(
            "java/util/Collections",
            "singleton",
            "(Ljava/lang/Object;)Ljava/util/Set;",
            linker,
        )?));
    } else {
        code.push(W::Call(empty_set(linker)?));
    }
    code.push(W::StructNew(instance(CollectorImpl, linker)));
    Ok(())
}

pub(super) fn finish<R: Read + Seek>(
    class: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (container, owner, descriptor) = match class {
        ListCopyFinisher => (
            "java/util/ArrayList",
            "java/util/List",
            "(Ljava/util/Collection;)Ljava/util/List;",
        ),
        SetCopyFinisher => (
            "java/util/Set",
            "java/util/Set",
            "(Ljava/util/Collection;)Ljava/util/Set;",
        ),
        MapCopyFinisher => (
            "java/util/Map",
            "java/util/Map",
            "(Ljava/util/Map;)Ljava/util/Map;",
        ),
        _ => unreachable!(),
    };
    let ty = linker.classes.load(container)?;
    code.push(W::LocalGet(1));
    linker.checked_cast(ty, 2, code);
    let copy = linker.call(
        0,
        &MethodRef {
            class: owner.into(),
            name: "copyOf".into(),
            descriptor: descriptor.into(),
        },
        true,
    )?;
    code.push(W::Call(copy));
    Ok(vec![PAYLOAD])
}
