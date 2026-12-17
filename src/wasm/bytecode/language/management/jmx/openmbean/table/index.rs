use super::*;

pub(super) fn lookup<R: Read + Seek>(
    name: &str,
    map: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let objects = l.classes.load(OBJECTS)?;
    let contains = name == "containsKey";
    if map {
        c.push(W::LocalGet(1));
        if contains {
            l.type_test(objects, c);
            composite::reject(c);
            c.push(W::LocalGet(1));
        } else {
            l.checked_cast(objects, 1, c);
        }
        c.push(W::LocalSet(1));
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(
                SELF,
                name,
                if contains { HAS } else { FIND },
                l,
            )?),
        ]);
        return Ok(vec![]);
    }
    if contains {
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    } else {
        let storage = l.classes.reference_array().expect("Object array storage");
        validate(class, storage, l, c)?;
    }
    field(class, CONTENTS, 0, c);
    c.extend([
        W::LocalGet(1),
        W::Call(as_list(class, l)?),
        W::Call(virtual_call(
            MAP,
            name,
            if contains { TEST } else { GET },
            l,
        )?),
    ]);
    if !contains {
        let row = l.classes.load_builtin(ROW);
        l.checked_cast(row, 2, c);
    }
    Ok(if contains {
        vec![]
    } else {
        vec![PAYLOAD, PAYLOAD, PAYLOAD, INT]
    })
}

fn validate<R: Read + Seek>(
    class: u32,
    objects: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const N: u32 = 2;
    const KEY: u32 = 3;
    const TY: u32 = 4;
    const I: u32 = 5;
    let names = l.classes.load(STRINGS)?;
    let number = number(class, l)?;
    let len = |local, ty| [W::LocalGet(local), cast(ty), W::ArrayLen];
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(INT)),
        W::I32Const(1),
        W::Else,
    ]);
    c.extend(len(1, objects));
    c.extend([W::I32Eqz, W::End]);
    data::fail(
        Builtin::NullPointerException,
        "Argument key cannot be null or empty.",
        l,
        c,
    );
    field(class, NAMES, 0, c);
    c.push(W::LocalSet(N));
    c.extend(len(1, objects));
    c.extend(len(N, names));
    c.extend([
        W::I32Ne,
        W::If(BlockType::Empty),
        W::Call(word("Argument key's length=", l)),
    ]);
    c.extend(len(1, objects));
    c.extend([
        W::Call(number),
        W::Call(word(
            " is different from the number of item values, which is ",
            l,
        )),
    ]);
    c.extend(len(N, names));
    c.extend([
        W::Call(number),
        W::Call(word(
            ", specified for the indexing rows in this TabularData instance.",
            l,
        )),
    ]);
    error(InvalidKeyException, 5, KEY, l, c);
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
    ]);
    c.extend(len(N, names));
    c.extend([W::I32GeU, W::BrIf(1)]);
    row_type(class, l, c)?;
    c.extend([W::LocalGet(N),cast(names),W::LocalGet(I),W::ArrayGet(names),W::LocalTee(KEY),W::Call(virtual_call(builtin(CompositeType),"getType","(Ljava/lang/String;)Ljavax/management/openmbean/OpenType;",l)?),W::LocalSet(TY),
 W::LocalGet(1),cast(objects),W::LocalGet(I),W::ArrayGet(objects),W::RefIsNull,W::I32Eqz,W::If(BlockType::Empty),
 W::LocalGet(TY),W::LocalGet(1),cast(objects),W::LocalGet(I),W::ArrayGet(objects),W::Call(virtual_call(builtin(OpenType),"isValue",TEST,l)?),W::I32Eqz,W::If(BlockType::Empty),
 W::Call(word("Argument element key[",l)),W::LocalGet(I),W::Call(number),
 W::Call(word("] is not a value for the open type expected for this element of the index, whose name is \"",l)),W::LocalGet(KEY),W::Call(word("\" and whose open type is ",l)),W::LocalGet(TY),W::Call(virtual_call(builtin(OpenType),"toString",TEXT,l)?)]);
    error(InvalidKeyException, 6, KEY, l, c);
    c.extend([
        W::End,
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
