//! SimpleDoc validates the declared Java representation before publishing the
//! data and caches wrappers to preserve stream position on repeated accesses.
use super::*;
pub(super) fn emit<T: Read + Seek>(
    class: u32,
    n: &str,
    l: &mut Linker<T>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match n {
        "getPrintData" => field(class, 0, 0, c),
        "getDocFlavor" => field(class, 1, 0, c),
        "getAttributes" => field(class, 2, 0, c),
        "<init>" => {
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::LocalGet(2),
                W::RefIsNull,
                W::I32Or,
                W::If(E),
            ]);
            throw(Builtin::IllegalArgumentException, l, c);
            c.push(W::End);
            c.push(W::Block(E));
            exceptions::open_catch(c);
            c.extend([
                W::LocalGet(2),
                W::Call(virtual_call(
                    B(DocFlavor),
                    "getRepresentationClassName",
                    GET,
                    l,
                )?),
                W::I32Const(0),
                NULL,
                W::Call(static_call(
                    class,
                    Builtin::Class,
                    "forName",
                    "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
                    l,
                )?),
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::Class,
                    "isInstance",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
                W::BrIf(2),
            ]);
            throw(Builtin::IllegalArgumentException, l, c);
            exceptions::close_catch(c);
            c.push(W::Drop);
            throw(Builtin::IllegalArgumentException, l, c);
            c.push(W::End);
            c.extend([W::LocalGet(3),W::RefIsNull,W::I32Eqz,W::If(E),W::LocalGet(3),W::Call(static_call(class,Builtin::by_name("javax/print/attribute/AttributeSetUtilities").unwrap(),"unmodifiableView","(Ljavax/print/attribute/DocAttributeSet;)Ljavax/print/attribute/DocAttributeSet;",l)?),W::LocalSet(3),W::End]);
            for i in 0..3 {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(i + 1),
                    put(class, i),
                ])
            }
        }
        _ => {
            let chars = n == "getReaderForText";
            let slot = if chars { 3 } else { 4 };
            field(class, slot, 0, c);
            c.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::LocalGet(1),
                W::Return,
                W::End,
            ]);
            field(class, 0, 0, c);
            c.push(W::LocalTee(1));
            let base = l.classes.load(if chars {
                "java/io/Reader"
            } else {
                "java/io/InputStream"
            })?;
            l.type_test(base, c);
            c.extend([W::If(E), W::LocalGet(1), W::Return, W::End]);
            let wrappers: &[(&str, &str, &str)] = if chars {
                &[
                    ("[C", "java/io/CharArrayReader", "([C)V"),
                    ("java/lang/String", "java/io/StringReader", INIT),
                ]
            } else {
                &[("[B", "java/io/ByteArrayInputStream", "([B)V")]
            };
            for &(arg, wrapper, desc) in wrappers {
                let ty = l.classes.load(arg)?;
                let (t, init) =
                    collections::constructor(class, Builtin::by_name(wrapper).unwrap(), desc, l)?;
                c.push(W::LocalGet(1));
                l.type_test(ty, c);
                c.extend([
                    W::If(E),
                    W::StructNewDefault(t),
                    W::LocalTee(2),
                    W::LocalGet(1),
                    W::Call(init),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(2),
                    put(class, slot),
                    W::LocalGet(2),
                    W::Return,
                    W::End,
                ]);
            }
            c.push(NULL);
            return Ok(vec![PAYLOAD; 2]);
        }
    }
    Ok(vec![])
}
