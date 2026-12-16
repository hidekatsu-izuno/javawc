//! Request application-supplied schemas without retaining a guest callback
//! across parser operations or sharing a cursor between compilations.
use super::*;

const PENDING: u32 = 5;
const STATE: u32 = 8;
const SOURCE: u32 = 10;
const SYSTEM: u32 = 11;
const INPUT: u32 = 12;

fn request<R: Read + Seek>(key: i32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(STATE),
        W::RefAsNonNull,
        W::I32Const(key),
        W::I32Const(0),
        W::ArrayNewDefault(l.classes.load("[C")?),
        W::Call(l.import(Import::XmlSchemaRequest)),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NONE,
        W::Else,
        W::LocalGet(2),
        W::StructNew(l.runtime_string()),
        W::End,
    ]);
    Ok(())
}

pub(super) fn add<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::I32Const(0),
        W::LocalSet(PENDING),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(STATE),
        W::LocalGet(SOURCE),
    ]);
    transform::chars(SYSTEM, true, l, c)?;
    c.extend([
        W::LocalGet(PENDING),
        W::Call(l.import(Import::XmlSchemaStage)),
        W::LocalSet(PENDING),
        W::LocalTee(STATE),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    report(class, 0, None, l, c)?;
    c.extend([W::End, W::LocalGet(PENDING), W::I32Eqz, W::BrIf(1)]);
    field(class, 1, 0, c);
    c.extend([W::LocalTee(INPUT), W::RefIsNull, W::If(BlockType::Empty)]);
    report(class, 0, None, l, c)?;
    c.extend([W::End, W::LocalGet(INPUT), literal(XSD, l)]);
    request(0, l, c)?;
    c.push(NONE);
    request(1, l, c)?;
    request(2, l, c)?;
    c.extend([
        resolve_resource(l)?,
        W::LocalTee(INPUT),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    report(class, 0, None, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(INPUT),
        W::Call(virtual_call(
            Builtin::Document(LSInput),
            "getSystemId",
            "()Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(SYSTEM),
    ]);
    // Use the ordinary LS parser for the LSInput's character stream, byte
    // stream, encoding and string data. Resolver exceptions propagate as-is.
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::StructNewDefault(instance(DomProvider, l)),
        W::I32Const(1),
        NONE,
        W::Call(virtual_call(
            Builtin::Document(DOMImplementationLS),
            "createLSParser",
            "(SLjava/lang/String;)Lorg/w3c/dom/ls/LSParser;",
            l,
        )?),
        W::LocalGet(INPUT),
        W::Call(virtual_call(
            Builtin::Document(LSParser),
            "parse",
            "(Lorg/w3c/dom/ls/LSInput;)Lorg/w3c/dom/Document;",
            l,
        )?),
        W::LocalSet(2),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(2),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::Document(LSException)),
        )),
        W::If(BlockType::Empty),
    ]);
    report(class, 0, None, l, c)?;
    c.extend([W::End, W::LocalGet(2), W::Throw(exceptions::TAG), W::End]);
    streams::handle(instance(DocumentImpl, l), 2, c);
    c.extend([W::LocalSet(SOURCE), W::Br(0), W::End, W::End]);
    Ok(())
}
