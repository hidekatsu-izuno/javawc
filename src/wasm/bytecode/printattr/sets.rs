use super::*;
const ATTR: Builtin = B(Attribute);
const SET: Builtin = B(AttributeSet);
const ARRAY: &str = "()[Ljavax/print/attribute/Attribute;";
const ADD: &str = "(Ljavax/print/attribute/Attribute;)Z";
const VERIFY: &str = "(Ljava/lang/Object;Ljava/lang/Class;)Ljava/lang/Class;";
const MAP_GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const ARRAY_LOCAL: u32 = 3;
const INDEX: u32 = 4;
const RESULT: u32 = 5;
fn map<R: Read + Seek>(n: &str, d: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    call(contract("java/util/HashMap"), n, d, l)
}
fn array<R: Read + Seek>(l: &mut Linker<R>) -> Result<u32> {
    l.classes.load(&ARRAY[2..])?;
    Ok(l.classes.reference_array().expect("reference array"))
}
fn view<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if matches!(m.name, "add" | "remove" | "addAll" | "clear") {
        field(class, 1, 0, c);
        check(Builtin::UnmodifiableSetException, l, c)
    }
    field(class, 0, 0, c);
    if !m.desc.starts_with("()") {
        c.push(W::LocalGet(1))
    }
    c.push(call(SET, m.name, m.desc, l)?);
    Ok(())
}
fn util<R: Read + Seek>(m: Method, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(0, l, c);
    match m.name {
        "verifyAttributeCategory" => {
            c.push(W::LocalGet(0));
            let cls = l.classes.load_builtin(Builtin::Class);
            l.type_test(cls, c);
            c.push(W::I32Eqz);
            check(Builtin::ClassCastException, l, c);
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(1),
                W::LocalGet(0),
                call(
                    Builtin::Class,
                    "isAssignableFrom",
                    "(Ljava/lang/Class;)Z",
                    l,
                )?,
                W::I32Eqz,
            ]);
            check(Builtin::ClassCastException, l, c);
            c.push(W::LocalGet(0))
        }
        "verifyAttributeValue" => {
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(1),
                W::LocalGet(0),
                call(Builtin::Class, "isInstance", EQUALS, l)?,
                W::I32Eqz,
            ]);
            check(Builtin::ClassCastException, l, c);
            c.push(W::LocalGet(0));
            let attr = l.classes.load_builtin(ATTR);
            l.type_test(attr, c);
            c.push(W::I32Eqz);
            check(Builtin::ClassCastException, l, c);
            c.push(W::LocalGet(0))
        }
        "verifyCategoryForValue" => {
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                call(ATTR, "getCategory", CLASS, l)?,
                W::RefEq,
                W::I32Eqz,
            ]);
            check(Builtin::IllegalArgumentException, l, c)
        }
        _ => {
            let kind = if m.desc.contains("/PrintService") {
                PrintServiceAttributeSetView
            } else if m.desc.contains("/PrintJob") {
                PrintJobAttributeSetView
            } else if m.desc.contains("/PrintRequest") {
                PrintRequestAttributeSetView
            } else if m.desc.contains("/Doc") {
                DocAttributeSetView
            } else {
                AttributeSetView
            };
            c.extend([
                W::LocalGet(0),
                W::I32Const((m.name == "unmodifiableView") as i32),
                W::StructNew(l.builtin_instance(B(kind))),
            ])
        }
    }
    Ok(())
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if m.owner == AttributeSetUtilities {
        util(m, l, c)?;
        return Ok(vec![]);
    }
    if m.owner.name().contains("Utilities$") {
        view(m, class, l, c)?;
        return Ok(vec![]);
    }
    let count = l.signature(m.desc)?.params.len();
    let mut locals = vec![PAYLOAD; 2 - count];
    locals.extend([PAYLOAD, INT, INT]);
    match m.name {
        "<init>" => {
            let category = match m.owner {
                HashPrintRequestAttributeSet => PrintRequestAttribute,
                HashDocAttributeSet => DocAttribute,
                HashPrintJobAttributeSet => PrintJobAttribute,
                HashPrintServiceAttributeSet => PrintServiceAttribute,
                _ => Attribute,
            };
            if m.desc.contains("Ljava/lang/Class;") {
                nonnull(count as u32, l, c);
                put(class, 1, W::LocalGet(count as u32), c)
            } else {
                put(class, 1, mirror(category, l), c)
            }
            let hash = contract("java/util/HashMap");
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::StructNewDefault(l.builtin_instance(hash)),
                W::LocalTee(3),
                init(class, hash, "()V", l)?,
                W::LocalGet(3),
                store(class, 0),
            ]);
            if m.desc.starts_with("([") {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(E),
                    W::LocalGet(1),
                    W::LocalSet(ARRAY_LOCAL),
                ]);
                iterate(m, l, c)?;
                c.push(W::End)
            } else if m.desc.contains("AttributeSet;") {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(E),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    call(SET, "addAll", "(Ljavax/print/attribute/AttributeSet;)Z", l)?,
                    W::Drop,
                    W::End,
                ])
            } else if m.desc.contains("Attribute;") {
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    call(SET, "add", ADD, l)?,
                    W::Drop,
                ])
            }
        }
        "get" | "remove" | "containsKey" | "containsValue" => {
            if m.name != "get" {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(E),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ])
            }
            if m.name == "containsValue" {
                c.push(W::LocalGet(1))
            }
            field(class, 0, 0, c);
            c.push(W::LocalGet(1));
            if m.desc.contains("Ljava/lang/Class;") {
                c.extend([
                    mirror(Attribute, l),
                    W::Call(static_call(
                        class,
                        B(AttributeSetUtilities),
                        "verifyAttributeCategory",
                        VERIFY,
                        l,
                    )?),
                ])
            } else {
                c.push(call(ATTR, "getCategory", CLASS, l)?)
            }
            c.push(map(
                if m.name == "remove" { "remove" } else { "get" },
                MAP_GET,
                l,
            )?);
            match m.name {
                "get" => {}
                "containsValue" => c.push(call(Builtin::Object, "equals", EQUALS, l)?),
                _ => c.extend([W::RefIsNull, W::I32Eqz]),
            }
        }
        "add" => {
            nonnull(1, l, c);
            c.push(W::LocalGet(1));
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(1),
                call(ATTR, "getCategory", CLASS, l)?,
                W::LocalGet(1),
            ]);
            field(class, 1, 0, c);
            c.extend([
                W::Call(static_call(
                    class,
                    B(AttributeSetUtilities),
                    "verifyAttributeValue",
                    "(Ljava/lang/Object;Ljava/lang/Class;)Ljavax/print/attribute/Attribute;",
                    l,
                )?),
                map(
                    "put",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?,
                call(Builtin::Object, "equals", EQUALS, l)?,
                W::I32Eqz,
            ])
        }
        "size" | "clear" | "isEmpty" => {
            field(class, 0, 0, c);
            c.push(map(m.name, m.desc, l)?)
        }
        "toArray" => {
            field(class, 0, 0, c);
            c.extend([
                map("values", "()Ljava/util/Collection;", l)?,
                W::I32Const(0),
                W::ArrayNewDefault(l.classes.load(&ARRAY[2..])?),
                call(
                    contract("java/util/Collection"),
                    "toArray",
                    "([Ljava/lang/Object;)[Ljava/lang/Object;",
                    l,
                )?,
            ])
        }
        "equals" | "hashCode" | "addAll" => {
            if m.name == "equals" {
                c.push(W::LocalGet(1));
                let ty = l.classes.load_builtin(SET);
                l.type_test(ty, c);
                c.extend([
                    W::I32Eqz,
                    W::If(E),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    call(SET, "size", "()I", l)?,
                    W::LocalGet(0),
                    call(SET, "size", "()I", l)?,
                    W::I32Ne,
                    W::If(E),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::I32Const(1),
                    W::LocalSet(RESULT),
                ])
            }
            if m.name == "addAll" {
                nonnull(1, l, c)
            }
            c.extend([
                W::LocalGet(if m.name == "addAll" { 1 } else { 0 }),
                call(SET, "toArray", ARRAY, l)?,
                W::LocalSet(ARRAY_LOCAL),
            ]);
            iterate(m, l, c)?;
            c.push(W::LocalGet(RESULT))
        }
        _ => unreachable!(),
    }
    Ok(locals)
}
fn iterate<R: Read + Seek>(m: Method, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let a = array(l)?;
    c.extend([
        W::Block(E),
        W::Loop(E),
        W::LocalGet(INDEX),
        W::LocalGet(ARRAY_LOCAL),
        cast(a),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(RESULT),
    ]);
    if m.name != "hashCode" {
        c.push(W::LocalGet((m.name == "equals") as u32))
    }
    c.extend([
        W::LocalGet(ARRAY_LOCAL),
        cast(a),
        W::LocalGet(INDEX),
        W::ArrayGet(a),
    ]);
    match m.name {
        "hashCode" => c.extend([call(Builtin::Object, "hashCode", "()I", l)?, W::I32Add]),
        "equals" => c.extend([call(SET, "containsValue", ADD, l)?, W::I32And]),
        _ => c.extend([call(SET, "add", ADD, l)?, W::I32Or]),
    }
    c.extend([
        W::LocalSet(RESULT),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
