use super::*;
const MAP: Builtin = Builtin::Collections(Coll::HashMap);
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

pub(super) fn emit<R: Read + Seek>(
    attr: bool,
    form: Form,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let first = if attr { 7 } else { 4 };
    let args = match form {
        Form::Plain => 0,
        Form::Descriptor | Form::Default => 1,
        Form::Legal => 2,
        Form::Range => 3,
    };
    let descriptor = matches!(form, Form::Plain | Form::Descriptor);
    if descriptor {
        c.push(if form == Form::Plain {
            NULL
        } else {
            W::LocalGet(first)
        });
        init::descriptor(class, 3, TEMP, l, c)?;
        c.push(W::LocalSet(DESC));
    } else {
        c.extend([W::LocalGet(first), W::LocalSet(DEFAULT)]);
        if form == Form::Legal {
            present(first + 1, c);
            c.push(W::If(BlockType::Empty));
            let (set, new) =
                collections::constructor(class, HASH_SET, "(Ljava/util/Collection;)V", l)?;
            c.extend([
                W::StructNewDefault(set),
                W::LocalTee(TEMP),
                W::LocalGet(first + 1),
                W::Call(static_call(
                    class,
                    ARRAYS,
                    "asList",
                    "([Ljava/lang/Object;)Ljava/util/List;",
                    l,
                )?),
                W::Call(new),
                W::LocalGet(TEMP),
                W::Call(static_call(
                    class,
                    Builtin::Collections(Coll::Collections),
                    "unmodifiableSet",
                    "(Ljava/util/Set;)Ljava/util/Set;",
                    l,
                )?),
                W::LocalSet(LEGAL),
                W::End,
            ]);
        } else if form == Form::Range {
            c.extend([
                W::LocalGet(first + 1),
                W::LocalSet(MIN),
                W::LocalGet(first + 2),
                W::LocalSet(MAX),
            ]);
        }
        make_descriptor(class, l, c)?;
    }
    let (owner, signature) = if attr {
        (
            Jmx::AttributeInfo,
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZZZLjavax/management/Descriptor;)V",
        )
    } else {
        (
            Jmx::ParameterInfo,
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljavax/management/Descriptor;)V",
        )
    };
    let (_, new) = collections::constructor(class, jmx(owner), signature, l)?;
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(3),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL,
        W::Else,
        W::LocalGet(3),
        W::Call(virtual_call(TYPE, "getClassName", TEXT, l)?),
        W::End,
        W::LocalGet(2),
    ]);
    if attr {
        c.extend((4..7).map(W::LocalGet));
    }
    c.extend([W::LocalGet(DESC), W::Call(new)]);
    if form == Form::Descriptor {
        convert::read(class, l, c)?;
    }
    for (i, slot) in [3, DEFAULT, LEGAL, MIN, MAX].into_iter().enumerate() {
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(slot),
            W::StructSet {
                struct_type_index: class,
                field_index: base(attr) + i as u32,
            },
        ]);
    }
    if form == Form::Descriptor {
        c.push(W::Block(BlockType::Empty));
        exceptions::open_catch(c);
    }
    check::emit(form, class, l, c)?;
    if form == Form::Descriptor {
        c.push(W::Br(2));
        exceptions::close_catch(c);
        c.push(W::LocalTee(CAUSE));
        let err = l.classes.load_builtin(ERROR);
        l.type_test(err, c);
        c.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(CAUSE),
            W::Throw(exceptions::TAG),
            W::End,
            W::LocalGet(CAUSE),
            W::Call(virtual_call(Builtin::Throwable, "getMessage", TEXT, l)?),
            W::LocalSet(TEMP),
        ]);
        c.extend(exceptions::new_throwable(
            l.exception(INVALID),
            W::LocalGet(CAUSE),
            W::LocalGet(TEMP),
            true,
        ));
        c.extend([W::Throw(exceptions::TAG), W::End]);
    }
    Ok(vec![PAYLOAD; (CAUSE + 1 - first - args) as usize])
}

fn make_descriptor<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (map, init) = collections::constructor(class, MAP, "()V", l)?;
    c.extend([W::StructNewDefault(map), W::LocalTee(TEMP), W::Call(init)]);
    for (name, slot) in [
        ("defaultValue", DEFAULT),
        ("legalValues", LEGAL),
        ("minValue", MIN),
        ("maxValue", MAX),
    ] {
        present(slot, c);
        c.extend([
            W::If(BlockType::Empty),
            W::LocalGet(TEMP),
            W::Call(word(name, l)),
            W::LocalGet(slot),
            W::Call(virtual_call(MAP, "put", PUT, l)?),
            W::Drop,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(TEMP),
        W::Call(virtual_call(MAP, "isEmpty", "()Z", l)?),
        W::If(BlockType::Empty),
    ]);
    crate::wasm::bytecode::documents::nonnull(3, l, c);
    c.extend([
        W::End,
        W::LocalGet(TEMP),
        W::Call(word("openType", l)),
        W::LocalGet(3),
        W::Call(virtual_call(MAP, "put", PUT, l)?),
        W::Drop,
    ]);
    let (ty, new) = collections::constructor(class, IMMUTABLE_DESCRIPTOR, "(Ljava/util/Map;)V", l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(DESC),
        W::LocalGet(TEMP),
        W::Call(new),
    ]);
    Ok(())
}

// Reuse the descriptor constructor so a legacy stream undergoes the same
// constraint checks as a current Java caller supplying a descriptor.
pub(in crate::wasm::bytecode::language::management::jmx::openmbean::info) fn resolve<
    R: Read + Seek,
>(
    kind: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let attr = kind == OpenMBeanAttributeInfoSupport;
    for (i, local) in [3, DEFAULT, LEGAL, MIN, MAX].into_iter().enumerate() {
        field(class, base(attr) + i as u32, 0, c);
        c.push(W::LocalSet(local));
    }
    make_descriptor(class, l, c)?;
    let signature = if attr {
        "(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/OpenType;ZZZLjavax/management/Descriptor;)V"
    } else {
        "(Ljava/lang/String;Ljava/lang/String;Ljavax/management/openmbean/OpenType;Ljavax/management/Descriptor;)V"
    };
    let (_, init) = collections::constructor(class, builtin(kind), signature, l)?;
    c.extend([W::StructNewDefault(class), W::LocalTee(TEMP)]);
    field(class, 0, 0, c);
    field(class, 1, 0, c);
    c.push(W::LocalGet(3));
    if attr {
        for slot in 4..=6 {
            field(class, slot, 0, c);
        }
    }
    c.extend([W::LocalGet(DESC), W::Call(init), W::LocalGet(TEMP)]);
    Ok(vec![PAYLOAD; TEMP as usize])
}
