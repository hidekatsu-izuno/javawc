//! Lock acquisition sites used by management thread snapshots.

use super::*;

const SAVED: u32 = 1;
pub(super) const HEIGHT: u32 = 0;
pub(super) const OLDER: u32 = 1;
pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[ValType::I32, PAYLOAD];

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Action {
    Enter(bool),
    Save,
    Restore,
}

impl Action {
    pub(super) fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> (Signature, Body) {
        match self {
            Self::Enter(synchronized_method) => enter(synchronized_method, linker),
            Self::Save | Self::Restore => records(self, linker),
        }
    }
}

fn enter<R: Read + Seek>(synchronized_method: bool, linker: &mut Linker<R>) -> (Signature, Body) {
    let entry = linker.builtin_instance(Builtin::MonitorEntry);
    let acquisition = linker.builtin_instance(Builtin::MonitorAcquisition);
    let mut code = vec![
        W::LocalGet(0),
        W::Call(linker.monitor(Operation::Enter)),
        W::Call(linker.monitor_acquisition_depth()),
        W::LocalTee(1),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ];
    find(entry, 0, 2, linker, &mut code);
    code.extend([W::LocalGet(2), cast(entry), W::LocalGet(1)]);
    if synchronized_method {
        code.extend([W::I32Const(1), W::I32Add]);
    }
    get(entry, 2, ACQUISITIONS, &mut code);
    code.extend([W::StructNew(acquisition), set(entry, ACQUISITIONS), W::End]);
    (
        signature(None, false),
        Body::new([ValType::I32, PAYLOAD], code),
    )
}

fn records<R: Read + Seek>(action: Action, linker: &mut Linker<R>) -> (Signature, Body) {
    let restore = action == Action::Restore;
    let entry = linker.builtin_instance(Builtin::MonitorEntry);
    let found = 1 + u32::from(restore);
    let mut code = Vec::new();
    find(entry, 0, found, linker, &mut code);
    match action {
        Action::Save => {
            get(entry, found, ACQUISITIONS, &mut code);
            code.push(W::End);
            (
                signature(Some(Value::Ref(OBJECT)), false),
                Body::new([PAYLOAD], code),
            )
        }
        Action::Restore => {
            code.extend([
                W::LocalGet(found),
                cast(entry),
                W::LocalGet(SAVED),
                set(entry, ACQUISITIONS),
                W::End,
            ]);
            (signature(None, true), Body::new([PAYLOAD], code))
        }
        Action::Enter(_) => unreachable!("entry recording uses the acquisition site"),
    }
}

fn signature(result: Option<Value>, restore: bool) -> Signature {
    Signature {
        params: vec![Value::Ref(OBJECT); 1 + usize::from(restore)],
        result,
    }
}

fn find<R: Read + Seek>(
    class: u32,
    object: u32,
    entry: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(object, linker, code);
    code.extend([
        W::GlobalGet(linker.monitor_table()),
        W::LocalSet(entry),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(entry),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalMonitorStateException),
    ));
    code.extend([W::End, W::LocalGet(object)]);
    get(class, entry, OBJECT_FIELD, code);
    code.extend([W::RefEq, W::If(BlockType::Empty)]);
    get(class, entry, OWNER, code);
    code.extend([W::Call(linker.current_thread()), W::RefEq, W::BrIf(2)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalMonitorStateException),
    ));
    code.push(W::End);
    get(class, entry, NEXT, code);
    code.extend([W::LocalSet(entry), W::Br(0), W::End, W::End]);
}
