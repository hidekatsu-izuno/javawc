//! Coerce descriptor values while retaining the original descriptor. Direct
//! constructor arguments never pass through this conversion.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, crypto, documents::nonnull};
const COLLECTION: Builtin = Builtin::Collections(Coll::Collection);
const OBJECT_NAME: Builtin = super::super::super::super::super::NAME;

pub(super) fn read<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let get = virtual_call(
        jmx(Jmx::Descriptor),
        "getFieldValue",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        l,
    )?;
    for (name, slot) in [
        ("defaultValue", DEFAULT),
        ("legalValues", LEGAL),
        ("minValue", MIN),
        ("maxValue", MAX),
    ] {
        c.extend([
            W::LocalGet(DESC),
            W::Call(word(name, l)),
            W::Call(get),
            W::LocalTee(slot),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        if slot == LEGAL {
            values(class, l, c)?;
        } else {
            c.push(W::Block(BlockType::Empty));
            exceptions::open_catch(c);
            convert(slot, l, c)?;
            c.push(W::Br(2));
            exceptions::close_catch(c);
            c.push(W::LocalTee(CAUSE));
            let ex = l.classes.load_builtin(Builtin::Exception);
            l.type_test(ex, c);
            c.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(CAUSE),
                W::Throw(exceptions::TAG),
                W::End,
                W::Call(word(
                    &format!("Cannot convert descriptor field {name}  to "),
                    l,
                )),
                W::LocalGet(3),
                W::Call(virtual_call(TYPE, "getTypeName", TEXT, l)?),
                W::Call(l.concatenate_strings(2)),
                W::LocalSet(TEMP),
            ]);
            c.extend(exceptions::new_throwable(
                l.exception(INVALID),
                W::LocalGet(CAUSE),
                W::LocalGet(TEMP),
                true,
            ));
            c.extend([W::Throw(exceptions::TAG), W::End]);
            if slot == MIN || slot == MAX {
                let cmp = l.classes.load_builtin(CMP);
                c.push(W::LocalGet(slot));
                l.type_test(cmp, c);
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Call(word(&format!("Descriptor field {name} with value "), l)),
                    W::LocalGet(slot),
                    W::Call(show(class, l)?),
                    W::Call(word(" is not Comparable", l)),
                ]);
                fail(3, l, c);
            }
        }
        c.push(W::End);
    }
    Ok(())
}
fn fail<R: Read + Seek>(count: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::Call(l.concatenate_strings(count)), W::LocalSet(TEMP)]);
    exceptions::throw_new_with_message(l.exception(INVALID), W::LocalGet(TEMP), c);
    c.push(W::End);
}
fn values<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let set = l.classes.load_builtin(SET);
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let iterator = virtual_call(COLLECTION, "iterator", "()Ljava/util/Iterator;", l)?;
    let has_next = virtual_call(ITER, "hasNext", "()Z", l)?;
    let next = virtual_call(ITER, "next", OBJECT, l)?;
    // A Set whose elements need no conversion is returned unchanged.
    c.extend([W::Block(BlockType::Empty), W::LocalGet(LEGAL)]);
    l.type_test(set, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(LEGAL),
        W::Call(iterator),
        W::LocalSet(CURSOR),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(2),
        W::LocalGet(3),
        W::LocalGet(CURSOR),
        W::Call(next),
        W::Call(virtual_call(TYPE, "isValue", TEST, l)?),
        W::BrIf(0),
        W::End,
        W::Else,
        W::LocalGet(LEGAL),
    ]);
    l.type_test(array, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word(
            "Descriptor value for legalValues must be a Set or an array: ",
            l,
        )),
        W::LocalGet(LEGAL),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
    ]);
    fail(2, l, c);
    let (ty, new) = collections::constructor(class, HASH_SET, "()V", l)?;
    c.extend([
        W::LocalGet(LEGAL),
        W::Call(static_call(
            class,
            ARRAYS,
            "asList",
            "([Ljava/lang/Object;)Ljava/util/List;",
            l,
        )?),
        W::LocalSet(LEGAL),
        W::End,
        W::LocalGet(LEGAL),
        W::Call(iterator),
        W::LocalSet(CURSOR),
        W::StructNewDefault(ty),
        W::LocalTee(LEGAL),
        W::Call(new),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURSOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(CURSOR),
        W::Call(next),
        W::LocalSet(ITEM),
    ]);
    convert(ITEM, l, c)?;
    c.extend([
        W::LocalGet(LEGAL),
        W::LocalGet(ITEM),
        W::Call(virtual_call(HASH_SET, "add", TEST, l)?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn convert<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let owner = builtin(OpenMBeanAttributeInfoSupport);
    let caller = l.classes.load_builtin(owner);
    c.extend([
        W::LocalGet(3),
        W::LocalGet(slot),
        W::Call(virtual_call(TYPE, "isValue", TEST, l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(slot),
        W::LocalGet(3),
        W::Call(static_call(
            caller,
            owner,
            "convertFromStrings",
            "(Ljava/lang/Object;Ljavax/management/openmbean/OpenType;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(slot),
        W::End,
    ]);
    Ok(())
}

// Emit one conversion body for all constraint fields. Call the known Java
// factories directly but preserve the exception chain of reflective invocation.
pub(in crate::wasm::bytecode::language::management::jmx::openmbean::info) fn strings<
    R: Read + Seek,
>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NAME: u32 = 2;
    const DETAIL: u32 = 3;
    const EX: u32 = 4;
    let array = l.classes.load_builtin(builtin(ArrayType));
    c.push(W::LocalGet(1));
    l.type_test(array, c);
    c.push(W::If(BlockType::Empty));
    array_values(class, l, c)?;
    c.push(W::End);
    let string = l.classes.load_builtin(Builtin::String);
    nonnull(0, l, c);
    c.push(W::LocalGet(0));
    l.type_test(string, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("Cannot convert value ", l)),
        W::LocalGet(0),
        W::Call(show(class, l)?),
        W::Call(word(" of type ", l)),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
        W::Call(word(" to type ", l)),
        W::LocalGet(1),
        W::Call(virtual_call(TYPE, "getTypeName", TEXT, l)?),
        W::Call(l.concatenate_strings(6)),
        W::LocalSet(DETAIL),
    ]);
    exceptions::throw_new_with_message(l.exception(INVALID), W::LocalGet(DETAIL), c);
    c.extend([
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(TYPE, "getClassName", TEXT, l)?),
        W::LocalSet(NAME),
    ]);
    exceptions::open_catch(c);
    for p in Primitive::VALUES {
        if p == Primitive::Char {
            continue;
        }
        let name = p.wrapper().replace('/', ".");
        let factory = static_call(
            class,
            Builtin::Wrapper(p),
            "valueOf",
            &format!("(Ljava/lang/String;)L{};", p.wrapper()),
            l,
        )?;
        let throws = if p == Primitive::Boolean {
            ""
        } else {
            " throws java.lang.NumberFormatException"
        };
        let detail = format!(
            "\" using method: public static {name} {name}.valueOf(java.lang.String){throws}"
        );
        c.extend([
            W::LocalGet(NAME),
            W::Call(word(&name, l)),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::Call(word(&detail, l)),
            W::LocalSet(DETAIL),
            W::LocalGet(0),
            W::Call(factory),
            W::Return,
            W::End,
        ]);
    }
    for ty in [
        Builtin::Crypto(crypto::Class::BigInteger),
        Builtin::Crypto(crypto::Class::BigDecimal),
        OBJECT_NAME,
        Builtin::Date,
    ] {
        let name = ty.name().replace('/', ".");
        let (id, new) = collections::constructor(class, ty, "(Ljava/lang/String;)V", l)?;
        let throws = if ty == OBJECT_NAME {
            " throws javax.management.MalformedObjectNameException"
        } else {
            ""
        };
        let detail = format!("\" using constructor: public {name}(java.lang.String){throws}");
        c.extend([
            W::LocalGet(NAME),
            W::Call(word(&name, l)),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::Call(word(&detail, l)),
            W::LocalSet(DETAIL),
            W::StructNewDefault(id),
            W::LocalTee(NAME),
            W::LocalGet(0),
            W::Call(new),
            W::LocalGet(NAME),
            W::Return,
            W::End,
        ]);
    }
    c.extend([
        W::Call(word("Don't know how to convert string to ", l)),
        W::LocalGet(1),
        W::Call(virtual_call(TYPE, "getTypeName", TEXT, l)?),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(NAME),
    ]);
    exceptions::throw_new_with_message(l.exception(INVALID), W::LocalGet(NAME), c);
    exceptions::close_catch(c);
    c.extend([
        W::LocalSet(EX),
        W::LocalGet(DETAIL),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(EX),
        W::Throw(exceptions::TAG),
        W::End,
        W::Call(word("Could not convert \"", l)),
        W::LocalGet(0),
        W::LocalGet(DETAIL),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(DETAIL),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::InvocationTargetException),
        W::LocalGet(EX),
        NULL,
        true,
    ));
    c.push(W::LocalSet(EX));
    c.extend(exceptions::new_throwable(
        l.exception(INVALID),
        W::LocalGet(EX),
        W::LocalGet(DETAIL),
        true,
    ));
    c.push(W::Throw(exceptions::TAG));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

// Conversion precedes validation, even when the constraint itself will be
// rejected. A malformed element must therefore report the conversion failure.
fn array_values<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const LEAF: u32 = 2;
    const COMPONENT: u32 = 3;
    const OUT: u32 = 4;
    const NEXT: u32 = 5;
    const DIM: u32 = 6;
    const I: u32 = 7;
    const LENGTH: u32 = 8;
    let array = builtin(ArrayType);
    let reflect = Builtin::ReflectArray;
    let string = l.classes.load_builtin(Builtin::String);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            array,
            "getElementOpenType",
            "()Ljavax/management/openmbean/OpenType;",
            l,
        )?),
        W::LocalSet(LEAF),
        W::LocalGet(1),
        W::Call(virtual_call(array, "getDimension", "()I", l)?),
        W::LocalSet(DIM),
        W::Call(l.class_mirror(string).1),
        W::LocalSet(COMPONENT),
        W::Loop(BlockType::Empty),
        W::LocalGet(COMPONENT),
        W::Call(l.array_class()),
        W::LocalSet(COMPONENT),
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(I),
        W::LocalGet(DIM),
        W::I32LtS,
        W::BrIf(0),
        W::End,
        W::LocalGet(COMPONENT),
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Class, "isInstance", TEST, l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word("Value for ", l)),
        W::LocalGet(DIM),
        W::Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(word("-dimensional array of ", l)),
        W::LocalGet(LEAF),
        W::Call(virtual_call(TYPE, "getTypeName", TEXT, l)?),
        W::Call(word(
            " must be same type or a String array with same dimensions",
            l,
        )),
        W::Call(l.concatenate_strings(5)),
        W::LocalSet(OUT),
    ]);
    exceptions::throw_new_with_message(l.exception(INVALID), W::LocalGet(OUT), c);
    let (id, new) =
        collections::constructor(class, array, "(ILjavax/management/openmbean/OpenType;)V", l)?;
    c.extend([
        W::End,
        W::LocalGet(DIM),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(LEAF),
        W::LocalSet(NEXT),
        W::Else,
        W::StructNewDefault(id),
        W::LocalTee(NEXT),
        W::LocalGet(DIM),
        W::I32Const(1),
        W::I32Sub,
        W::LocalGet(LEAF),
        W::Call(new),
        W::End,
        W::LocalGet(NEXT),
        W::Call(virtual_call(TYPE, "getClassName", TEXT, l)?),
        W::Call(static_call(
            class,
            Builtin::Class,
            "forName",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            l,
        )?),
        W::LocalGet(0),
        W::Call(static_call(
            class,
            reflect,
            "getLength",
            "(Ljava/lang/Object;)I",
            l,
        )?),
        W::LocalTee(LENGTH),
        W::Call(static_call(
            class,
            reflect,
            "newInstance",
            "(Ljava/lang/Class;I)Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(OUT),
        W::I32Const(0),
        W::LocalSet(I),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(OUT),
        W::LocalGet(I),
        W::LocalGet(0),
        W::LocalGet(I),
        W::Call(static_call(
            class,
            reflect,
            "get",
            "(Ljava/lang/Object;I)Ljava/lang/Object;",
            l,
        )?),
        W::LocalGet(NEXT),
        W::Call(static_call(
            class,
            builtin(OpenMBeanAttributeInfoSupport),
            "convertFromStrings",
            "(Ljava/lang/Object;Ljavax/management/openmbean/OpenType;)Ljava/lang/Object;",
            l,
        )?),
        W::Call(static_call(
            class,
            reflect,
            "set",
            "(Ljava/lang/Object;ILjava/lang/Object;)V",
            l,
        )?),
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OUT),
        W::Return,
    ]);
    Ok(())
}
