use super::*;

fn empty<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(slot),
        W::RefIsNull,
        W::If(BlockType::Result(INT)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(slot),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        W::End,
    ]);
    Ok(())
}
fn invalid<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    fail(FIND, W::Call(word("Descriptor Type is invalid", l)), l, c);
}
pub(super) fn get<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend([W::LocalGet(1), W::RefIsNull]);
    reject(INVALID, "Descriptor is invalid", l, c);
    matches_kind("mbean", l, c)?;
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(THIS, "getDescriptor", READ, l)?),
        W::Return,
        W::End,
    ]);
    // Unlike bulk enumeration, a lookup without a type tries operations
    // before constructors, and never falls back to the bean descriptor.
    for i in [0, 2, 1, 3] {
        let f = FEATURES[i];
        matches_kind(f.tag, l, c)?;
        c.extend([
            W::LocalGet(KIND),
            W::RefIsNull,
            W::I32Or,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(
                THIS,
                f.method,
                signature(ModelMBeanInfoSupport, f.method),
                l,
            )?),
            W::LocalTee(3),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(KIND),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            NULL,
            W::Return,
            W::End,
            W::Else,
            W::LocalGet(3),
            W::Call(virtual_call(builtin(f.kind), "getDescriptor", READ, l)?),
            W::Return,
            W::End,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(KIND),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    invalid(l, c);
    c.extend([W::End, NULL]);
    Ok(vec![PAYLOAD])
}

pub(super) fn all<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let out = l.classes.load(ARRAY)?;
    const SELECT: u32 = 8;
    const COUNT: u32 = 9;
    c.extend([W::LocalGet(1), W::LocalSet(KIND)]);
    empty(KIND, l, c)?;
    matches_kind("all", l, c)?;
    c.extend([
        W::I32Or,
        W::If(BlockType::Empty),
        W::I32Const(0b11111),
        W::LocalSet(SELECT),
        W::Else,
    ]);
    for (i, tag) in FEATURES.iter().map(|f| f.tag).chain(["mbean"]).enumerate() {
        matches_kind(tag, l, c)?;
        c.extend([
            W::If(BlockType::Empty),
            W::I32Const(1 << i),
            W::LocalSet(SELECT),
            W::End,
        ]);
    }
    c.extend([W::LocalGet(SELECT), W::I32Eqz, W::If(BlockType::Empty)]);
    invalid(l, c);
    c.extend([W::End, W::End]);
    let selected = |mask, c: &mut Vec<W<'static>>| {
        c.extend([
            W::LocalGet(SELECT),
            W::I32Const(mask),
            W::I32And,
            W::If(BlockType::Empty),
        ])
    };
    selected(16, c);
    c.extend([W::I32Const(1), W::LocalSet(COUNT), W::End]);
    for (i, f) in FEATURES.into_iter().enumerate() {
        selected(1 << i, c);
        field(class, f.slot, 0, c);
        c.extend([
            W::LocalTee(LIST),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(COUNT),
            W::LocalGet(LIST),
            cast(reference_array(l)?),
            W::ArrayLen,
            W::I32Add,
            W::LocalSet(COUNT),
            W::End,
            W::End,
        ]);
    }
    c.extend([W::LocalGet(COUNT), W::ArrayNewDefault(out), W::LocalSet(5)]);
    for (i, f) in FEATURES.into_iter().enumerate() {
        selected(1 << i, c);
        scan(f, class, Action::Collect(out), l, c)?;
        c.push(W::End);
    }
    // OpenJDK exposes the stored MBean descriptor in this array, while
    // getMBeanDescriptor() and all feature descriptors are defensive copies.
    selected(16, c);
    c.extend([W::LocalGet(5), cast(out), W::LocalGet(FOUND)]);
    field(class, BEAN, 0, c);
    c.extend([W::ArraySet(out), W::End, W::LocalGet(5)]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, INT, INT, INT])
}

pub(super) fn set<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (ty, init) = collections::constructor(class, builtin(DescriptorSupport), "()V", l)?;
    let get = virtual_call(
        DESC,
        "getFieldValue",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        l,
    )?;
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(1),
        W::Call(init),
        W::End,
    ]);
    empty(KIND, l, c)?;
    c.push(W::If(BlockType::Empty));
    for (key, slot) in [("descriptorType", KIND), ("name", NAME)] {
        c.extend([
            W::LocalGet(1),
            W::Call(word(key, l)),
            W::Call(get),
            W::LocalTee(slot),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        if slot == KIND {
            c.push(W::Call(word("mbean", l)));
        } else {
            field(class, 0, 0, c);
        }
        c.extend([W::LocalSet(slot), W::Else, W::LocalGet(slot)]);
        let string = l.classes.load_builtin(Builtin::String);
        l.type_test(string, c);
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        c.extend(exceptions::throw_new(
            l.exception(Builtin::ClassCastException),
        ));
        c.extend([W::End, W::End]);
        if slot == KIND {
            c.push(W::End);
        }
    }
    matches_kind("mbean", l, c)?;
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(THIS, "setMBeanDescriptor", SET, l)?),
        W::Return,
        W::End,
    ]);
    for f in FEATURES {
        matches_kind(f.tag, l, c)?;
        c.push(W::If(BlockType::Empty));
        scan(f, class, Action::Set, l, c)?;
        c.extend([
            W::LocalGet(FOUND),
            W::If(BlockType::Empty),
            W::Return,
            W::End,
            W::Call(word("Descriptor name is invalid: type=", l)),
            W::LocalGet(KIND),
            W::Call(word("; name=", l)),
            W::LocalGet(NAME),
            W::Call(l.concatenate_strings(4)),
            W::LocalSet(ITEM),
        ]);
        fail(CHANGE, W::LocalGet(ITEM), l, c);
        c.push(W::End);
    }
    c.extend([
        W::Call(word("Invalid descriptor type: ", l)),
        W::LocalGet(KIND),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(ITEM),
    ]);
    fail(CHANGE, W::LocalGet(ITEM), l, c);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, INT, INT])
}

pub(super) fn batch<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = reference_array(l)?;
    c.extend([W::LocalGet(1), W::RefIsNull]);
    reject(INVALID, "Descriptor list is invalid", l, c);
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(2),
        W::ArrayGet(array),
        NULL,
        W::Call(virtual_call(THIS, "setDescriptor", WRITE, l)?),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(2),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![INT])
}
