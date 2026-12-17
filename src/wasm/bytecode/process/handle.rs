//! Process identity is carried by a child capability. A null capability denotes
//! this runtime. Snapshots keep a live child's immutable launch data available.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        collections,
        documents::{cast, field, nonnull, virtual_call},
        exceptions, http,
        instant::static_call,
        link::NULL_REF,
    },
};
use wasm_encoder::{BlockType, HeapType};

const INTERFACE: Builtin = Builtin::Process(Class::Handle);
const NATIVE: Builtin = Builtin::Process(Class::Native);
const OPTIONAL: Builtin = Builtin::Http(http::Class::Optional);
const PROCESS_CLASS: Builtin = Builtin::Process(Class::Process);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Action {
    Abstract,
    Current,
    OnExit,
    WaitForExit,
    Of,
    All,
    ToHandle,
    Pid,
    Info,
    Supports,
    Children,
    Descendants,
    Parent,
    Alive,
    Destroy(bool),
    Equals,
    Hash,
    Compare,
    String,
    Text(i32),
    Args,
    Start,
    Unknown,
}

impl Action {
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => ABSTRACT,
            Self::Of | Self::All | Self::Current => crate::java::classfile::STATIC,
            _ => 0,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use Action::*;
        let native = l.builtin_instance(NATIVE);
        let optional = l.builtin_instance(OPTIONAL);
        let query = l.import(Import::ProcessIdentity);
        let current = [W::RefNull(HeapType::EXTERN), W::StructNew(native)];
        let empty = [W::RefNull(NULL_REF), W::StructNew(optional)];
        let base = l.classes.builtin(class) == Some(PROCESS_CLASS);
        if base && !matches!(self, ToHandle | OnExit) {
            let (name, desc) = match self {
                Pid => ("pid", "()J"),
                Info => ("info", "()Ljava/lang/ProcessHandle$Info;"),
                Supports => ("supportsNormalTermination", "()Z"),
                Descendants => ("descendants", "()Ljava/util/stream/Stream;"),
                Children => ("children", "()Ljava/util/stream/Stream;"),
                _ => unreachable!(),
            };
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    PROCESS_CLASS,
                    "toHandle",
                    "()Ljava/lang/ProcessHandle;",
                    l,
                )?),
                W::Call(virtual_call(INTERFACE, name, desc, l)?),
            ]);
            return Ok(vec![]);
        }
        match self {
            Abstract => unreachable!(),
            Current => c.extend(current),
            OnExit => return on_exit::start(class, !base, l, c),
            WaitForExit => return on_exit::run(class, l, c),
            ToHandle if base => c.extend(exceptions::throw_new(
                l.exception(Builtin::UnsupportedOperationException),
            )),
            ToHandle => {
                field(class, CHILD_HANDLE, 0, c);
                c.push(W::StructNew(native));
            }
            Of => {
                c.extend([
                    W::LocalGet(0),
                    W::RefNull(HeapType::EXTERN),
                    W::I32Const(0),
                    W::Call(query),
                    W::I64Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                c.extend(current);
                c.extend([
                    W::Else,
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::Call(l.import(Import::ProcessFind)),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::LocalGet(1),
                    W::StructNew(native),
                    W::End,
                    W::End,
                    W::StructNew(optional),
                ]);
                return Ok(vec![HANDLE]);
            }
            Pid | Hash | String | Alive => {
                field(class, 0, 0, c);
                c.extend([
                    W::I32Const(i32::from(matches!(self, Alive))),
                    W::Call(query),
                ]);
                if matches!(self, Hash | Alive) {
                    c.push(W::I32WrapI64);
                }
                if matches!(self, String) {
                    c.push(W::Call(static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(J)Ljava/lang/String;",
                        l,
                    )?));
                }
            }
            Equals | Compare => {
                if matches!(self, Equals) {
                    c.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(native)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                } else {
                    nonnull(1, l, c);
                }
                for local in 0..2 {
                    field(native, 0, local, c);
                    c.extend([W::I32Const(0), W::Call(query)]);
                }
                if matches!(self, Equals) {
                    c.push(W::I64Eq);
                } else {
                    c.extend([
                        W::LocalSet(3),
                        W::LocalSet(2),
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::I64GtS,
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::I64LtS,
                        W::I32Sub,
                    ]);
                    return Ok(vec![ValType::I64; 2]);
                }
            }
            Parent => {
                field(class, 0, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                ]);
                field(class, 0, 0, c);
                c.extend([
                    W::I32Const(1),
                    W::Call(query),
                    W::I32WrapI64,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                c.extend(current);
                c.extend([
                    W::Else,
                    W::RefNull(NULL_REF),
                    W::End,
                    W::End,
                    W::StructNew(optional),
                ]);
            }
            Supports => c.push(W::I32Const(i32::from(cfg!(unix)))),
            Destroy(force) => {
                field(class, 0, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::IllegalStateException),
                    W::Call(crate::wasm::bytecode::concat::word(
                        "destroy of current process not allowed",
                        l,
                    )),
                    c,
                );
                c.push(W::End);
                field(class, 0, 0, c);
                c.extend([
                    W::I32Const(if force { 5 } else { 4 }),
                    W::Call(query),
                    W::I32WrapI64,
                ]);
            }
            All | Children | Descendants => {
                let all = matches!(self, All);
                let list = u32::from(!all);
                let last = list + 1;
                let h = list + 2;
                let array = Builtin::Collections(collections::Class::ArrayList);
                let ty = l.builtin_instance(array);
                let add = virtual_call(array, "add", "(Ljava/lang/Object;)Z", l)?;
                c.extend([
                    W::StructNewDefault(ty),
                    W::LocalTee(list),
                    W::Call(builder::constructor(ty, array, VOID, l)?),
                ]);
                if all {
                    c.push(W::LocalGet(list));
                    c.extend(current);
                    c.extend([W::Call(add), W::Drop]);
                } else {
                    field(class, 0, 0, c);
                    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                }
                c.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(last),
                    W::I32Const(1),
                    W::Call(l.import(Import::ProcessFind)),
                    W::LocalTee(h),
                    W::RefIsNull,
                    W::BrIf(1),
                    W::LocalGet(h),
                    W::I32Const(0),
                    W::Call(query),
                    W::LocalSet(last),
                    W::LocalGet(list),
                    W::LocalGet(h),
                    W::StructNew(native),
                    W::Call(add),
                    W::Drop,
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                if !all {
                    c.push(W::End);
                }
                c.extend([
                    W::LocalGet(list),
                    W::Call(virtual_call(
                        Builtin::Collections(collections::Class::Collection),
                        "stream",
                        "()Ljava/util/stream/Stream;",
                        l,
                    )?),
                ]);
                return Ok(vec![PAYLOAD, ValType::I64, HANDLE]);
            }
            Info => {
                field(class, 0, 0, c);
                c.extend([
                    W::I32Const(1),
                    W::Call(query),
                    W::I32WrapI64,
                    W::If(BlockType::Result(HANDLE)),
                ]);
                field(class, 0, 0, c);
                c.extend([
                    W::Else,
                    W::RefNull(HeapType::EXTERN),
                    W::End,
                    W::StructNew(l.builtin_instance(Builtin::Process(Class::Snapshot))),
                ]);
            }
            Unknown => c.extend(empty),
            Start | Text(_) | Args => {
                field(class, 0, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                c.extend(empty);
                c.extend([W::Return, W::End]);
                if matches!(self, Start) {
                    field(class, 0, 0, c);
                    c.extend([
                        W::I32Const(3),
                        W::Call(query),
                        W::Call(static_call(
                            class,
                            Builtin::Instant,
                            "ofEpochMilli",
                            "(J)Ljava/time/Instant;",
                            l,
                        )?),
                        W::StructNew(optional),
                    ]);
                    return Ok(vec![]);
                }
                let chars = l.classes.load("[C")?;
                let string = l.runtime_string();
                let arg = l.import(Import::ProcessArgument);
                let text = |index, c: &mut Vec<W<'static>>| {
                    field(class, 0, 0, c);
                    c.extend([
                        W::RefAsNonNull,
                        index,
                        W::I32Const(0),
                        W::ArrayNewDefault(chars),
                        W::Call(arg),
                        W::StructNew(string),
                    ]);
                };
                if let Text(i) = self {
                    text(W::I32Const(i), c);
                    c.push(W::StructNew(optional));
                } else {
                    let array = l.classes.load("[Ljava/lang/String;")?;
                    field(class, 0, 0, c);
                    c.extend([
                        W::I32Const(2),
                        W::Call(query),
                        W::I32WrapI64,
                        W::ArrayNewDefault(array),
                        W::LocalSet(1),
                        W::Block(BlockType::Empty),
                        W::Loop(BlockType::Empty),
                        W::LocalGet(2),
                        W::LocalGet(1),
                        cast(array),
                        W::ArrayLen,
                        W::I32GeU,
                        W::BrIf(1),
                        W::LocalGet(1),
                        cast(array),
                        W::LocalGet(2),
                    ]);
                    text(W::LocalGet(2), c);
                    c.extend([
                        W::ArraySet(array),
                        W::LocalGet(2),
                        W::I32Const(1),
                        W::I32Add,
                        W::LocalSet(2),
                        W::Br(0),
                        W::End,
                        W::End,
                        W::LocalGet(1),
                        W::StructNew(optional),
                    ]);
                    return Ok(vec![PAYLOAD, ValType::I32]);
                }
            }
        }
        Ok(vec![])
    }
}
