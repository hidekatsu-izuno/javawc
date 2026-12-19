//! Standard mutable state attributes and live severity-filtered reason views.
use super::*;
use crate::wasm::bytecode::exceptions;
use W::*;
use crate::wasm::bytecode::Code;
const ITER: &str = "()Ljava/util/Iterator;";
const GET_OBJECT: &str = "()Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const ADD: &str = "(Ljava/lang/Object;)Z";
const TYPED_PUT: &str = "(Ljavax/print/attribute/standard/PrinterStateReason;Ljavax/print/attribute/standard/Severity;)Ljavax/print/attribute/standard/Severity;";
const BRIDGE: u16 = crate::java::classfile::BRIDGE | crate::java::classfile::SYNTHETIC | 1;
pub(super) fn methods(kind: Class) -> &'static [(&'static str, &'static str, u16)] {
    match kind {
        DialogOwner => &[
            ("<init>", "()V", 1),
            ("<init>", "(Ljava/awt/Window;)V", 1),
            ("getOwner", "()Ljava/awt/Window;", 1),
            ("getCategory", CLASS, 17),
            ("getName", TEXT, 17),
        ],
        JobStateReasons => &[
            ("<init>", "()V", 1),
            ("<init>", "(I)V", 1),
            ("<init>", "(IF)V", 1),
            ("<init>", "(Ljava/util/Collection;)V", 1),
            (
                "add",
                "(Ljavax/print/attribute/standard/JobStateReason;)Z",
                1,
            ),
            ("add", ADD, BRIDGE),
            ("getCategory", CLASS, 17),
            ("getName", TEXT, 17),
        ],
        PrinterStateReasons => &[
            ("<init>", "()V", 1),
            ("<init>", "(I)V", 1),
            ("<init>", "(IF)V", 1),
            ("<init>", "(Ljava/util/Map;)V", 1),
            ("put", TYPED_PUT, 1),
            ("put", PUT, BRIDGE),
            ("getCategory", CLASS, 17),
            ("getName", TEXT, 17),
            (
                "printerStateReasonSet",
                "(Ljavax/print/attribute/standard/Severity;)Ljava/util/Set;",
                1,
            ),
        ],
        ReasonSet => &[("size", "()I", 1), ("iterator", ITER, 1)],
        ReasonIterator => &[
            ("hasNext", "()Z", 1),
            ("next", GET_OBJECT, 1),
            ("remove", "()V", 1),
        ],
        _ => unreachable!(),
    }
}
fn required<R: Read + Seek>(arg: u32, text: &str, l: &mut Linker<R>, c: &mut Code) {
    c.extend([LocalGet(arg), RefIsNull, If(E)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::NullPointerException),
        word(text, l),
        c,
    );
    c.push(End);
}
fn advance<R: Read + Seek>(
    id: u32,
    local: u32,
    item: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let iter = contract("java/util/Iterator");
    let entry = contract("java/util/Map$Entry");
    c.extend([
        LocalGet(local),
        cast(id),
        RefNull(NULL_REF),
        store(id, 2),
        Block(E),
        Loop(E),
    ]);
    field(id, 1, local, c);
    c.extend([call(iter, "hasNext", "()Z", l)?, I32Eqz, BrIf(1)]);
    field(id, 1, local, c);
    c.extend([
        call(iter, "next", GET_OBJECT, l)?,
        LocalTee(item),
        call(entry, "getValue", GET_OBJECT, l)?,
    ]);
    field(id, 0, local, c);
    c.extend([
        RefEq,
        I32Eqz,
        BrIf(0),
        LocalGet(local),
        cast(id),
        LocalGet(item),
        store(id, 2),
        End,
        End,
    ]);
    Ok(())
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let iter = contract("java/util/Iterator");
    let entry = contract("java/util/Map$Entry");
    let map = contract("java/util/Map");
    let collection = contract("java/util/Collection");
    match (m.owner, m.name) {
        (DialogOwner, "<init>") => {
            if m.desc != "()V" {
                put(id, 0, LocalGet(1), c)
            }
        }
        (DialogOwner, "getOwner") => field(id, 0, 0, c),
        (JobStateReasons | PrinterStateReasons, "<init>") => {
            let copy = m.desc.starts_with("(L");
            c.push(LocalGet(0));
            if !copy && m.desc != "()V" {
                c.push(LocalGet(1));
                if m.desc == "(IF)V" {
                    c.push(LocalGet(2));
                }
            }
            c.push(init(
                id,
                m.owner.parent(),
                if copy { "()V" } else { m.desc },
                l,
            )?);
            if copy {
                nonnull(1, l, c);
                c.push(LocalGet(1));
                if m.owner == PrinterStateReasons {
                    c.push(call(map, "entrySet", "()Ljava/util/Set;", l)?);
                }
                c.extend([
                    call(collection, "iterator", ITER, l)?,
                    LocalSet(2),
                    Block(E),
                    Loop(E),
                    LocalGet(2),
                    call(iter, "hasNext", "()Z", l)?,
                    I32Eqz,
                    BrIf(1),
                    LocalGet(0),
                    LocalGet(2),
                    call(iter, "next", GET_OBJECT, l)?,
                ]);
                if m.owner == PrinterStateReasons {
                    c.extend([
                        LocalTee(3),
                        call(entry, "getKey", GET_OBJECT, l)?,
                        LocalGet(3),
                        call(entry, "getValue", GET_OBJECT, l)?,
                        call(B(m.owner), "put", PUT, l)?,
                    ]);
                } else {
                    c.push(call(B(m.owner), "add", ADD, l)?);
                }
                c.extend([Drop, Br(0), End, End]);
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        (JobStateReasons, "add") | (PrinterStateReasons, "put") => {
            let set = m.owner == JobStateReasons;
            if m.flags & crate::java::classfile::BRIDGE != 0 {
                for (arg, kind) in if set {
                    &[(1, JobStateReason)][..]
                } else {
                    &[(1, PrinterStateReason), (2, Severity)][..]
                } {
                    c.push(LocalGet(*arg));
                    let target = l.classes.load_builtin(B(*kind));
                    l.checked_cast(target, *arg, c);
                    c.push(Drop);
                }
            }
            if set {
                nonnull(1, l, c);
            } else {
                required(1, "reason is null", l, c);
                required(2, "severity is null", l, c);
            }
            c.extend([LocalGet(0), LocalGet(1)]);
            if !set {
                c.push(LocalGet(2));
            }
            let target = MethodRef {
                class: m.owner.parent().name().into(),
                name: m.name.into(),
                descriptor: if set { ADD } else { PUT }.into(),
            };
            c.push(Call(l.special_call(id, &target, false)?.0));
        }
        (PrinterStateReasons, "printerStateReasonSet") => {
            required(1, "severity is null", l, c);
            c.extend([
                LocalGet(1),
                LocalGet(0),
                call(map, "entrySet", "()Ljava/util/Set;", l)?,
                StructNew(l.builtin_instance(B(ReasonSet))),
            ]);
        }
        (ReasonSet, "iterator") => {
            let ty = l.builtin_instance(B(ReasonIterator));
            field(id, 0, 0, c);
            field(id, 1, 0, c);
            c.extend([
                call(collection, "iterator", ITER, l)?,
                RefNull(NULL_REF),
                StructNew(ty),
                LocalSet(1),
            ]);
            advance(ty, 1, 2, l, c)?;
            c.push(LocalGet(1));
            return Ok(vec![PAYLOAD; 2]);
        }
        (ReasonSet, "size") => {
            c.extend([
                LocalGet(0),
                call(contract("java/util/Set"), "iterator", ITER, l)?,
                LocalSet(1),
                Block(E),
                Loop(E),
                LocalGet(1),
                call(iter, "hasNext", "()Z", l)?,
                I32Eqz,
                BrIf(1),
                LocalGet(1),
                call(iter, "next", GET_OBJECT, l)?,
                Drop,
                LocalGet(2),
                I32Const(1),
                I32Add,
                LocalSet(2),
                Br(0),
                End,
                End,
                LocalGet(2),
            ]);
            return Ok(vec![PAYLOAD, INT]);
        }
        (ReasonIterator, "hasNext") => {
            field(id, 2, 0, c);
            c.extend([RefIsNull, I32Eqz]);
        }
        (ReasonIterator, "next") => {
            field(id, 2, 0, c);
            c.extend([LocalTee(1), RefIsNull]);
            check(Builtin::NoSuchElementException, l, c);
            advance(id, 0, 2, l, c)?;
            c.extend([LocalGet(1), call(entry, "getKey", GET_OBJECT, l)?]);
            return Ok(vec![PAYLOAD; 2]);
        }
        (ReasonIterator, "remove") => throw(Builtin::UnsupportedOperationException, l, c),
        _ => unreachable!(),
    }
    Ok(vec![])
}
