//! Preserve XPath result types for x:set, even with a Java 8 target.
//! JAXP's public API and its release gates remain independent of JSTL.
use super::*;

pub(super) fn compile<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(1, l, c);
    c.push(W::Block(BlockType::Result(EXT)));
    c.extend(standard::text(1, l.runtime_string(), l.classes.load("[C")?));
    // Same operator and group limits as a default XPathFactory.
    c.extend([
        W::I32Const(100),
        W::I32Const(10),
        W::Call(l.import(Import::XPathCompile)),
        W::BrOnNonNull(0),
    ]);
    throw(Builtin::Xpath(ExpressionError), l, c);
    c.push(W::End);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let list = Builtin::Document(D::NodeList);
    match name {
        "<init>" => c.extend([W::LocalGet(0), cast(class), W::LocalGet(1), set(class, 0)]),
        "resolveVariable" => {
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::Document(D::XmlQualifiedName),
                    "getLocalPart",
                    "()Ljava/lang/String;",
                    l,
                )?),
                W::Call(virtual_call(
                    Builtin::Collections(super::super::collections::Class::Map),
                    "get",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?),
            ]);
        }
        "getLength" | "size" => {
            field(class, 1, 0, c);
            c.push(W::Call(virtual_call(list, "getLength", "()I", l)?));
        }
        "get" | "item" => {
            field(class, 1, 0, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(list, "item", "(I)Lorg/w3c/dom/Node;", l)?),
            ]);
            if name == "get" {
                c.extend([W::LocalTee(0), W::RefIsNull, W::If(BlockType::Empty)]);
                throw(Builtin::IndexOutOfBoundsException, l, c);
                c.extend([W::End, W::LocalGet(0)]);
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}
