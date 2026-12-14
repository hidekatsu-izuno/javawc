//! Software MIDI endpoints belong to a device independently of its open state.
use super::*;

const RECEIVERS: u32 = 9;
const SYNTH_RECEIVERS: u32 = 4;
const TEST: &str = "(Ljava/lang/Object;)Z";

pub(super) fn acquire<T: Read + Seek>(
    synth: bool,
    n: &str,
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let tx = n.starts_with("getTransmitter");
    let slot = if synth { SYNTH_RECEIVERS } else { RECEIVERS } + u32::from(tx);
    let v = l.builtin_instance(VECTOR);
    field(id, slot, 0, c);
    c.extend([W::RefIsNull, W::If(E)]);
    set(id, slot, W::StructNewDefault(v), c);
    field(id, slot, 0, c);
    c.extend([ctor(id, v, v, VECTOR, "()V", l)?, W::End]);
    field(id, slot, 0, c);
    if n.ends_with('s') {
        // SoftSynthesizer exposes mutable copies, RealTimeSequencer read-only ones.
        c.push(vector("clone", "()Ljava/lang/Object;", l)?);
        if !synth {
            c.push(W::Call(static_call(
                id,
                Builtin::by_name("java/util/Collections").unwrap(),
                "unmodifiableList",
                "(Ljava/util/List;)Ljava/util/List;",
                l,
            )?));
        }
        return Ok(vec![]);
    }
    c.push(W::LocalGet(0));
    field(id, slot, 0, c);
    if tx {
        c.extend([
            NIL,
            W::StructNew(l.builtin_instance(B(SoftwareTransmitter))),
        ]);
    } else {
        c.extend([
            W::I32Const(i32::from(synth)),
            W::StructNew(l.builtin_instance(B(SoftwareReceiver))),
        ]);
    }
    c.extend([
        W::LocalTee(1),
        vector("add", TEST, l)?,
        W::Drop,
        W::LocalGet(1),
    ]);
    Ok(vec![R])
}

pub(super) fn disconnect<T: Read + Seek>(id: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    for slot in [RECEIVERS, RECEIVERS + 1] {
        field(id, slot, 0, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::If(E)]);
        field(id, slot, 0, c);
        c.extend([vector("clear", "()V", l)?, W::End]);
    }
    Ok(())
}

pub(super) fn endpoint<T: Read + Seek>(
    k: Class,
    n: &str,
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    // Each port retains its owner and the owner's registry. Membership controls
    // whether it can still be used, including after the device is reopened.
    match n {
        "getMidiDevice" => field(id, 0, 0, c),
        "getReceiver" => field(id, 2, 0, c),
        "close" => {
            field(id, 1, 0, c);
            c.extend([W::LocalGet(0), vector("removeElement", TEST, l)?, W::Drop]);
        }
        "send" | "setReceiver" => {
            field(id, 1, 0, c);
            c.extend([W::LocalGet(0), vector("contains", TEST, l)?]);
            if k == SoftwareTransmitter {
                c.push(W::If(E));
                set(id, 2, W::LocalGet(1), c);
            } else {
                // An unconnected sequencer ignores messages outside recording.
                // The headless synth has no output line and stays closed.
                c.push(W::I32Eqz);
                field(id, 2, 0, c);
                c.extend([W::I32Or, W::If(E)]);
                let msg = W::Call(word("Receiver is not open", l));
                super::super::exceptions::throw_new_with_message(
                    l.exception(Builtin::IllegalStateException),
                    msg,
                    c,
                );
            }
            c.push(W::End);
        }
        _ => unreachable!(),
    }
    Ok(())
}
