use super::*;

pub(super) fn iterator<R: Read + Seek>(
    layout: Layout,
    indexed: Option<bool>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = if indexed.is_some() {
        VectorListIterator
    } else {
        VectorIterator
    };
    let iterator = linker.builtin_instance(Builtin::Collections(class));
    let mut locals = Vec::new();
    let cursor = if indexed == Some(true) {
        check(layout, 1, Bounds::Iterator, 2, linker, code)?;
        locals.push(PAYLOAD);
        W::LocalGet(1)
    } else {
        W::I32Const(0)
    };
    code.extend([W::LocalGet(0), cursor, W::I32Const(-1)]);
    code.extend(get(layout.class, MOD_COUNT, 0));
    code.push(W::StructNew(iterator));
    Ok(locals)
}

pub(super) fn enumerate<R: Read + Seek>(
    class: u32,
    next: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let vector = linker.classes.load_builtin(Builtin::Collections(Vector));
    let layout = Layout {
        class: vector,
        array: arrays(linker)?,
    };
    const OWNER: u32 = 1;
    const CURSOR: u32 = 2;
    code.extend(get(class, 0, 0));
    code.push(W::LocalSet(OWNER));
    code.extend(get(class, 1, 0));
    code.push(W::LocalTee(CURSOR));
    code.extend(get(vector, SIZE, OWNER));
    code.push(W::I32LtS);
    if next {
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        code.push(W::Call(concat::word("Vector Enumeration", linker)));
        throw_message(Builtin::NoSuchElementException, 3, linker, code);
        code.extend([
            W::End,
            W::LocalGet(0),
            cast(class),
            W::LocalGet(CURSOR),
            W::I32Const(1),
            W::I32Add,
            set(class, 1),
        ]);
        layout.element(OWNER, CURSOR, code);
        Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
    } else {
        Ok(vec![PAYLOAD, ValType::I32])
    }
}
