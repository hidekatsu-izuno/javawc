use super::*;
const DOC: Builtin = Builtin::PrintDoc(printdoc::Class::Doc);
const FLAVOR: Builtin = Builtin::PrintDoc(printdoc::Class::DocFlavor);
const LIST: Builtin = Builtin::Collections(super::super::collections::Class::ArrayList);

pub(super) fn emit<T: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match name {
        "getPrintService" => field(class, 0, 0, c),
        "addPrintJobListener" | "removePrintJobListener" => {
            let id = l.builtin_instance(LIST);
            c.extend([W::LocalGet(1), W::RefIsNull, W::If(E), W::Return, W::End]);
            field(class, 2, 0, c);
            c.extend([W::RefIsNull, W::If(E)]);
            if name.starts_with("remove") {
                c.push(W::Return);
            } else {
                set(class, 2, W::StructNewDefault(id), c);
                field(class, 2, 0, c);
                c.push(ctor(class, id, id, LIST, "()V", l)?);
            }
            c.push(W::End);
            field(class, 2, 0, c);
            c.extend([
                W::LocalGet(1),
                W::Call(call(
                    LIST,
                    if name.starts_with("remove") {
                        "remove"
                    } else {
                        "add"
                    },
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
                W::Drop,
            ]);
        }
        "print" => {
            // locals 3 flavor, 4 stream, 5 bytes, 6 title, 7 copies, 8 status, 9 category, 10 listener snapshot, 11 index
            nonnull(1, l, c);
            field(class, 1, 0, c);
            c.push(W::If(E));
            throw(B(PrintException), l, c);
            c.push(W::End);
            set(class, 1, W::I32Const(1), c);
            c.extend([
                W::LocalGet(1),
                W::Call(call(DOC, "getDocFlavor", "()Ljavax/print/DocFlavor;", l)?),
                W::LocalSet(3),
            ]);
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(3),
                W::Call(call(
                    B(PrintService),
                    "isDocFlavorSupported",
                    "(Ljavax/print/DocFlavor;)Z",
                    l,
                )?),
                W::I32Eqz,
                W::If(E),
            ]);
            failed(class, l, c)?;
            c.push(W::End);
            c.extend([
                W::LocalGet(1),
                W::Call(call(
                    DOC,
                    "getStreamForBytes",
                    "()Ljava/io/InputStream;",
                    l,
                )?),
                W::LocalTee(4),
                W::RefIsNull,
                W::If(E),
            ]);
            failed(class, l, c)?;
            c.push(W::End);
            let stream = Builtin::by_name("java/io/InputStream").unwrap();
            super::super::documents::read_stream(4, 12, false, l, c)?;
            c.extend([
                W::LocalGet(12),
                cast(l.classes.load("[B")?),
                W::Call(l.import(Import::StreamBufferBytes)),
                W::LocalSet(5),
                W::LocalGet(4),
                W::Call(call(stream, "close", "()V", l)?),
                W::Call(word("Java Printing", l)),
                W::LocalSet(6),
                W::I32Const(1),
                W::LocalSet(7),
            ]);
            for (kind, base, desc, index) in [
                (
                    printattr::Class::JobName,
                    printattr::Class::TextSyntax,
                    TEXT,
                    6,
                ),
                (
                    printattr::Class::Copies,
                    printattr::Class::IntegerSyntax,
                    "()I",
                    7,
                ),
            ] {
                printattr::request_attribute(kind, 2, l, c)?;
                c.extend([
                    W::LocalTee(9),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(E),
                    W::LocalGet(9),
                    W::Call(call(Builtin::PrintAttr(base), "getValue", desc, l)?),
                    W::LocalSet(index),
                    W::End,
                ]);
            }
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(6),
                W::LocalGet(3),
                W::Call(call(FLAVOR, "getMimeType", TEXT, l)?),
                W::LocalGet(5),
                W::LocalGet(7),
            ]);
            submit_copies(l, c)?;
            c.extend([W::LocalTee(8), W::I32Const(255), W::I32GtU, W::If(E)]);
            failed(class, l, c)?;
            c.push(W::End);
            notify(class, 106, "printDataTransferCompleted", l, c)?;
            // A queued IPP job has been transferred but has not finished.
            c.extend([W::LocalGet(8), W::I32Eqz, W::If(E)]);
            notify(class, 102, "printJobCompleted", l, c)?;
            c.push(W::End);
            notify(class, 105, "printJobNoMoreEvents", l, c)?;
            return Ok(vec![
                R,
                R,
                R,
                R,
                I,
                I,
                R,
                R,
                I,
                R,
                ValType::Ref(wasm_encoder::RefType::EXTERNREF),
                I,
            ]);
        }
        "addPrintJobAttributeListener" | "removePrintJobAttributeListener" => {}
        _ => unreachable!(),
    }
    Ok(vec![])
}
fn failed<T: Read + Seek>(class: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    notify(class, 103, "printJobFailed", l, c)?;
    notify(class, 105, "printJobNoMoreEvents", l, c)?;
    throw(B(PrintException), l, c);
    Ok(())
}
fn notify<T: Read + Seek>(
    class: u32,
    id: i32,
    method: &str,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let event = l.builtin_instance(B(PrintJobEvent));
    field(class, 2, 0, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(E)]);
    field(class, 2, 0, c);
    c.extend([
        W::Call(call(LIST, "toArray", "()[Ljava/lang/Object;", l)?),
        W::LocalSet(10),
        W::I32Const(0),
        W::LocalSet(11),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(11),
        W::LocalGet(10),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(10),
        cast(array),
        W::LocalGet(11),
        W::ArrayGet(array),
        W::LocalGet(0),
        W::I32Const(id),
        W::StructNew(event),
        W::Call(call(
            B(PrintJobListener),
            method,
            "(Ljavax/print/event/PrintJobEvent;)V",
            l,
        )?),
        W::LocalGet(11),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(11),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}
