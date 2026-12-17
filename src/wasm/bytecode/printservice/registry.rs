//! Per-deployment registrations complement the configured WASI IPP destination.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as C},
    exceptions,
};
use W::*;
const LIST: Builtin = Builtin::Collections(C::ArrayList);
const GET: &str = "(I)Ljava/lang/Object;";
const TEST: &str = "(Ljava/lang/Object;)Z";
const FLAVOR: &str = "(Ljavax/print/DocFlavor;)Z";
const FILTER: &str = "(Ljavax/print/DocFlavor;Ljavax/print/attribute/AttributeSet;)Ljavax/print/attribute/AttributeSet;";
fn list<T: Read + Seek>(tmp: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    let owner = l.classes.load_builtin(B(PrintServiceLookup));
    let (ty, init) = collections::constructor(owner, LIST, "()V", l)?;
    c.extend([StructNewDefault(ty), LocalTee(tmp), Call(init)]);
    Ok(())
}
fn items<T: Read + Seek>(
    slot: u32,
    index: u32,
    value: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        GlobalGet(slot),
        RefIsNull,
        I32Eqz,
        If(E),
        I32Const(0),
        LocalSet(index),
        Block(E),
        Loop(E),
        LocalGet(index),
        GlobalGet(slot),
        Call(call(LIST, "size", "()I", l)?),
        I32GeU,
        BrIf(1),
        GlobalGet(slot),
        LocalGet(index),
        Call(call(LIST, "get", GET, l)?),
        LocalSet(value),
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
    ]);
    Ok(())
}
pub(super) fn register<T: Read + Seek>(
    provider: bool,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let slot = l.print_registry()[provider as usize];
    c.extend([LocalGet(0), RefIsNull, If(E), I32Const(0), Return, End]);
    if !provider {
        let stream = l.classes.load_builtin(B(StreamPrintService));
        c.push(LocalGet(0));
        l.type_test(stream, c);
        c.extend([If(E), I32Const(0), Return, End]);
    }
    c.extend([GlobalGet(slot), RefIsNull, If(E)]);
    list(1, l, c)?;
    c.extend([LocalGet(1), GlobalSet(slot), End]);
    if provider {
        items(slot, 2, 1, l, c)?;
        let class = call(Builtin::Object, "getClass", "()Ljava/lang/Class;", l)?;
        c.extend([
            LocalGet(1),
            Call(class),
            LocalGet(0),
            Call(class),
            RefEq,
            If(E),
            I32Const(0),
            Return,
            End,
            Br(0),
            End,
            End,
            End,
        ]);
    } else {
        c.extend([
            GlobalGet(slot),
            LocalGet(0),
            Call(call(LIST, "contains", TEST, l)?),
            If(E),
            I32Const(0),
            Return,
            End,
        ]);
    }
    c.extend([
        GlobalGet(slot),
        LocalGet(0),
        Call(call(LIST, "add", TEST, l)?),
    ]);
    Ok(vec![R, I])
}

pub(super) fn lookup<T: Read + Seek>(
    n: &str,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let [services, providers] = l.print_registry();
    let lookup = B(PrintServiceLookup);
    if n == "lookupDefaultPrintService" {
        default_service(l, c)?;
        c.extend([
            LocalTee(0),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(0),
            Return,
            End,
        ]);
        items(providers, 1, 0, l, c)?;
        c.push(Block(E));
        exceptions::open_catch(c);
        c.extend([
            LocalGet(0),
            Call(call(
                lookup,
                "getDefaultPrintService",
                "()Ljavax/print/PrintService;",
                l,
            )?),
            LocalTee(0),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(0),
            Return,
            End,
            Br(2),
        ]);
        exceptions::close_catch(c);
        c.extend([Drop, End, Br(0), End, End, End, NIL]);
        return Ok(vec![R, I]);
    }
    let multi = n == "lookupMultiDocPrintServices";
    let array = l.classes.load(if multi {
        "[Ljavax/print/MultiDocPrintService;"
    } else {
        "[Ljavax/print/PrintService;"
    })?;
    let add = call(LIST, "add", TEST, l)?;
    let supports = call(B(PrintService), "isDocFlavorSupported", FLAVOR, l)?;
    let unsupported = call(B(PrintService), "getUnsupportedAttributes", FILTER, l)?;
    list(2, l, c)?;
    if !multi {
        default_service(l, c)?;
        c.extend([
            LocalTee(3),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(0),
            RefIsNull,
            If(BlockType::Result(I)),
            I32Const(1),
            Else,
            LocalGet(3),
            LocalGet(0),
            Call(supports),
            End,
            If(E),
            LocalGet(2),
            LocalGet(3),
            Call(add),
            Drop,
            End,
            End,
        ]);
    }
    items(providers, 4, 3, l, c)?;
    c.push(Block(E));
    exceptions::open_catch(c);
    if multi {
        c.extend([LocalGet(3),LocalGet(0),LocalGet(1),Call(call(lookup,"getMultiDocPrintServices","([Ljavax/print/DocFlavor;Ljavax/print/attribute/AttributeSet;)[Ljavax/print/MultiDocPrintService;",l)?)]);
    } else {
        c.extend([LocalGet(0),RefIsNull,LocalGet(1),RefIsNull,I32And,If(BlockType::Result(R)),LocalGet(3),Call(call(lookup,"getPrintServices","()[Ljavax/print/PrintService;",l)?),Else,LocalGet(3),LocalGet(0),LocalGet(1),Call(call(lookup,"getPrintServices","(Ljavax/print/DocFlavor;Ljavax/print/attribute/AttributeSet;)[Ljavax/print/PrintService;",l)?),End]);
    }
    c.extend([
        LocalTee(5),
        RefIsNull,
        BrIf(2),
        I32Const(0),
        LocalSet(6),
        Block(E),
        Loop(E),
        LocalGet(6),
        LocalGet(5),
        cast(array),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(2),
        LocalGet(5),
        cast(array),
        LocalGet(6),
        ArrayGet(array),
        Call(add),
        Drop,
        LocalGet(6),
        I32Const(1),
        I32Add,
        LocalSet(6),
        Br(0),
        End,
        End,
        Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([Drop, End, Br(0), End, End, End]);
    items(services, 4, 3, l, c)?;
    c.extend([
        LocalGet(2),
        LocalGet(3),
        Call(call(LIST, "contains", TEST, l)?),
        BrIf(0),
    ]);
    if multi {
        let ty = l.classes.load_builtin(B(MultiDocPrintService));
        c.push(LocalGet(3));
        l.type_test(ty, c);
        c.extend([I32Eqz, BrIf(0)]);
        let flavors = l.classes.load("[Ljavax/print/DocFlavor;")?;
        c.extend([
            LocalGet(0),
            RefIsNull,
            I32Eqz,
            If(E),
            I32Const(0),
            LocalSet(6),
            Block(E),
            Loop(E),
            LocalGet(6),
            LocalGet(0),
            cast(flavors),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(3),
            LocalGet(0),
            cast(flavors),
            LocalGet(6),
            ArrayGet(flavors),
            LocalTee(5),
            Call(supports),
            I32Eqz,
            BrIf(3),
            LocalGet(3),
            LocalGet(5),
            LocalGet(1),
            Call(unsupported),
            RefIsNull,
            I32Eqz,
            BrIf(3),
            LocalGet(6),
            I32Const(1),
            I32Add,
            LocalSet(6),
            Br(0),
            End,
            End,
            End,
        ]);
    } else {
        c.extend([
            LocalGet(0),
            RefIsNull,
            I32Eqz,
            If(E),
            LocalGet(3),
            LocalGet(0),
            Call(supports),
            I32Eqz,
            BrIf(1),
            End,
            LocalGet(0),
            RefIsNull,
            LocalGet(1),
            RefIsNull,
            I32And,
            I32Eqz,
            If(E),
            LocalGet(3),
            LocalGet(0),
            LocalGet(1),
            Call(unsupported),
            RefIsNull,
            I32Eqz,
            BrIf(1),
            End,
        ]);
    }
    c.extend([
        LocalGet(2),
        LocalGet(3),
        Call(add),
        Drop,
        Br(0),
        End,
        End,
        End,
        LocalGet(2),
        I32Const(0),
        ArrayNewDefault(array),
        Call(call(
            LIST,
            "toArray",
            "([Ljava/lang/Object;)[Ljava/lang/Object;",
            l,
        )?),
    ]);
    Ok(vec![R, R, I, R, I])
}
