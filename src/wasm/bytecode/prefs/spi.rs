//! Custom AbstractPreferences trees use virtual SPI calls and have their
//! own root. Only materialized children belong in the Java node cache.
use super::*;

pub(super) fn call<R: Read + Seek>(l: &mut Linker<R>, name: &str, desc: &str) -> Result<u32> {
    let class = l.classes.load_builtin(BASE);
    let target = MethodRef {
        class: BASE.name().into(),
        name: name.into(),
        descriptor: desc.into(),
    };
    Ok(l.virtual_call(class, &target, false)?.0)
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match m {
        Method::BaseInit => {
            nonnull(2, l, c);
            let empty = virtual_call(Builtin::String, "isEmpty", "()Z", l)?;
            let set = |slot| W::StructSet {
                struct_type_index: class,
                field_index: slot,
            };
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(2),
                W::Call(empty),
                W::I32Eqz,
            ]);
            reject_if(Builtin::IllegalArgumentException, l, c);
            c.extend([
                W::Call(word("/", l)),
                W::Else,
                W::LocalGet(2),
                W::Call(empty),
                W::LocalGet(2),
                W::I32Const(47),
                W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
                W::I32Const(0),
                W::I32GeS,
                W::I32Or,
            ]);
            reject_if(Builtin::IllegalArgumentException, l, c);
            field(class, PATH, 1, c);
            field(class, PARENT, 1, c);
            c.extend([
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(word("", l)),
                W::Else,
                W::Call(word("/", l)),
                W::End,
                W::LocalGet(2),
                W::Call(l.concatenate_strings(3)),
                W::End,
                set(PATH),
            ]);
            for (slot, local) in [(NAME, 2), (PARENT, 1)] {
                c.extend([W::LocalGet(0), cast(class), W::LocalGet(local), set(slot)]);
            }
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::StructNewDefault(OBJECT),
                set(LOCK),
            ]);
            for (slot, owner) in [
                (CHILDREN, MAP),
                (NODE_LISTENERS, LIST),
                (VALUE_LISTENERS, LIST),
            ] {
                let ty = l.builtin_instance(owner);
                let init = l
                    .construct(class, &reference(owner, "()V"), ty, ty)?
                    .unwrap();
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::StructNewDefault(ty),
                    W::LocalTee(3),
                    W::Call(init),
                    W::LocalGet(3),
                    set(slot),
                ]);
            }
            Ok(vec![PAYLOAD])
        }
        Method::Cached => {
            let array = l.classes.load("[Ljava/util/prefs/AbstractPreferences;")?;
            field(class, CHILDREN, 0, c);
            c.extend([
                W::Call(virtual_call(MAP, "values", "()Ljava/util/Collection;", l)?),
                W::I32Const(0),
                W::ArrayNewDefault(array),
                W::Call(virtual_call(
                    Builtin::Collections(Collection::Collection),
                    "toArray",
                    "([Ljava/lang/Object;)[Ljava/lang/Object;",
                    l,
                )?),
            ]);
            Ok(vec![])
        }
        Method::GetChild => {
            let array = l.classes.load("[Ljava/lang/String;")?;
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(PREFS, "childrenNames", KEYS, l)?),
                W::LocalSet(2),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(3),
                W::LocalGet(2),
                cast(array),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(2),
                cast(array),
                W::LocalGet(3),
                W::ArrayGet(array),
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::String,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(call(l, "childSpi", CHILD_SPI)?),
                W::Return,
                W::End,
                W::LocalGet(3),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(3),
                W::Br(0),
                W::End,
                W::End,
                W::RefNull(NULL_REF),
            ]);
            Ok(vec![PAYLOAD, ValType::I32])
        }
        _ => unreachable!(),
    }
}

pub(super) fn names<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
    remove: bool,
) -> Result<Vec<ValType>> {
    let array = l.classes.load("[Ljava/lang/String;")?;
    let set = Builtin::Collections(Collection::TreeSet);
    if !remove {
        let ty = l.builtin_instance(set);
        let init = l.construct(class, &reference(set, "()V"), ty, ty)?.unwrap();
        c.extend([
            W::StructNewDefault(ty),
            W::LocalTee(1),
            W::Call(init),
            W::LocalGet(1),
        ]);
        field(class, CHILDREN, 0, c);
        c.extend([
            W::Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
            W::Call(virtual_call(set, "addAll", "(Ljava/util/Collection;)Z", l)?),
            W::Drop,
        ]);
    }
    c.extend([
        W::LocalGet(0),
        W::Call(call(l, "childrenNamesSpi", KEYS)?),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(if remove { 0 } else { 1 }),
        W::LocalGet(2),
        cast(array),
        W::LocalGet(3),
        W::ArrayGet(array),
        W::Call(if remove {
            virtual_call(PREFS, "node", NODE, l)?
        } else {
            virtual_call(set, "add", "(Ljava/lang/Object;)Z", l)?
        }),
        W::Drop,
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if !remove {
        c.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::ArrayNewDefault(array),
            W::Call(virtual_call(
                set,
                "toArray",
                "([Ljava/lang/Object;)[Ljava/lang/Object;",
                l,
            )?),
        ]);
    }
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}
