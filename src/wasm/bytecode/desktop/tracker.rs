//! MediaTracker keeps entries in ascending ID order and uses virtual Component
//! callbacks so a custom image provider can report errors and completion.
use super::*;
use crate::wasm::bytecode::{
    NIL,
    documents::{cast, field, nonnull, throw},
};
use W::*;
const EMPTY: BlockType = BlockType::Empty;
const DATA: Builtin = Builtin::Desktop(MediaEntry);
const COMPONENT: Builtin = Builtin::Desktop(Component);
const CHECK: &str = "(Ljava/awt/Image;IILjava/awt/image/ImageObserver;)I";
const PREPARE: &str = "(Ljava/awt/Image;IILjava/awt/image/ImageObserver;)Z";
const HEAD: u32 = 0;
const TARGET: u32 = 1;
const NEXT: u32 = 0;
const IMAGE: u32 = 1;
const ID: u32 = 2;
const WIDTH: u32 = 3;
const HEIGHT: u32 = 4;
const STATUS: u32 = 5;
const CANCELLED: u32 = 6;
const LOADING: i32 = 1;
const ABORTED: i32 = 2;
const ERRORED: i32 = 4;
const COMPLETE: i32 = 8;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Add(bool),
    Remove(u32),
    Check(bool, bool),
    Status(bool),
    Error(bool),
    Errors(bool),
    Wait(bool, bool),
    Update,
    Provider(bool, bool),
}
impl Method {
    runtime_methods! {
       [pub(super) fn] class,name,descriptor=>Self;
       (MediaTracker,"<init>","(Ljava/awt/Component;)V")=>Self::Init,
       (MediaTracker,"addImage","(Ljava/awt/Image;I)V")=>Self::Add(false),
       (MediaTracker,"addImage","(Ljava/awt/Image;III)V")=>Self::Add(true),
       (MediaTracker,"removeImage","(Ljava/awt/Image;)V")=>Self::Remove(1),
       (MediaTracker,"removeImage","(Ljava/awt/Image;I)V")=>Self::Remove(2),
       (MediaTracker,"removeImage","(Ljava/awt/Image;III)V")=>Self::Remove(4),
       (MediaTracker,"checkAll","()Z")=>Self::Check(false,false),
       (MediaTracker,"checkAll","(Z)Z")=>Self::Check(false,true),
       (MediaTracker,"checkID","(I)Z")=>Self::Check(true,false),
       (MediaTracker,"checkID","(IZ)Z")=>Self::Check(true,true),
       (MediaTracker,"statusAll","(Z)I")=>Self::Status(false),
       (MediaTracker,"statusID","(IZ)I")=>Self::Status(true),
       (MediaTracker,"isErrorAny","()Z")=>Self::Error(false),
       (MediaTracker,"isErrorID","(I)Z")=>Self::Error(true),
       (MediaTracker,"getErrorsAny","()[Ljava/lang/Object;")=>Self::Errors(false),
       (MediaTracker,"getErrorsID","(I)[Ljava/lang/Object;")=>Self::Errors(true),
       (MediaTracker,"waitForAll","()V")=>Self::Wait(false,false),
       (MediaTracker,"waitForAll","(J)Z")=>Self::Wait(false,true),
       (MediaTracker,"waitForID","(I)V")=>Self::Wait(true,false),
       (MediaTracker,"waitForID","(IJ)Z")=>Self::Wait(true,true),
       (MediaEntry,"imageUpdate","(Ljava/awt/Image;IIIII)Z")=>Self::Update,
       (Component,"checkImage",CHECK)=>Self::Provider(false,true),
       (Component,"prepareImage",PREPARE)=>Self::Provider(true,true),
       (Component,"checkImage","(Ljava/awt/Image;Ljava/awt/image/ImageObserver;)I")=>Self::Provider(false,false),
       (Component,"prepareImage","(Ljava/awt/Image;Ljava/awt/image/ImageObserver;)Z")=>Self::Provider(true,false),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let entry = l.builtin_instance(DATA);
        match self {
            Self::Init => {
                c.extend([LocalGet(0), cast(class), LocalGet(1), set(class, TARGET)]);
                return Ok(vec![]);
            }
            Self::Provider(load, sized) => {
                if !sized {
                    c.extend([
                        LocalGet(0),
                        LocalGet(1),
                        I32Const(-1),
                        I32Const(-1),
                        LocalGet(2),
                        Call(provider(load, l)?),
                    ]);
                } else {
                    let toolkit = Builtin::Desktop(Toolkit);
                    let (name, desc) = if load {
                        ("prepareImage", PREPARE)
                    } else {
                        ("checkImage", CHECK)
                    };
                    c.extend([
                        Call(static_call(
                            class,
                            toolkit,
                            "getDefaultToolkit",
                            "()Ljava/awt/Toolkit;",
                            l,
                        )?),
                        LocalGet(1),
                        LocalGet(2),
                        LocalGet(3),
                        LocalGet(4),
                        Call(virtual_call(toolkit, name, desc, l)?),
                    ]);
                    if load {
                        // The headless toolkit decodes synchronously. Notify an observer
                        // even on a failed decode so a tracker can finish its wait.
                        c.extend([
                            I32Eqz,
                            If(EMPTY),
                            LocalGet(4),
                            RefIsNull,
                            I32Eqz,
                            If(EMPTY),
                            LocalGet(4),
                            LocalGet(1),
                            I32Const(192),
                            I32Const(-1),
                            I32Const(-1),
                            I32Const(-1),
                            I32Const(-1),
                            Call(virtual_call(
                                Builtin::Desktop(ImageObserver),
                                "imageUpdate",
                                "(Ljava/awt/Image;IIIII)Z",
                                l,
                            )?),
                            Drop,
                            End,
                            I32Const(0),
                            Return,
                            End,
                            I32Const(1),
                        ]);
                    }
                }
                return Ok(vec![]);
            }
            Self::Update => {
                field(entry, CANCELLED, 0, c);
                c.extend([If(EMPTY), I32Const(0), Return, End]);
                flags(entry, 0, 2, false, c);
                field(entry, STATUS, 0, c);
                c.extend([I32Const(LOADING), I32Eq]);
                return Ok(vec![]);
            }
            Self::Add(_) | Self::Remove(_) => return Ok(self.modify(class, entry, c)),
            _ => {}
        }
        let id = match self {
            Self::Check(id, _)
            | Self::Wait(id, _)
            | Self::Error(id)
            | Self::Errors(id)
            | Self::Status(id) => id,
            _ => unreachable!(),
        };
        let param = 1 + u32::from(id);
        let extra = matches!(
            self,
            Self::Check(_, true) | Self::Wait(_, true) | Self::Status(_)
        );
        let cur = param + u32::from(extra);
        let array = cur + 1;
        let bits = cur + 2;
        let result = cur + 3;
        let object_array = l.classes.load("[Ljava/lang/Object;")?;
        let errors = matches!(self, Self::Errors(_));
        if matches!(self, Self::Check(..)) {
            c.extend([I32Const(1), LocalSet(result)]);
        }
        for pass in 0..=u8::from(errors) {
            if pass == 1 {
                c.extend([
                    LocalGet(result),
                    I32Eqz,
                    If(EMPTY),
                    NIL,
                    Return,
                    End,
                    LocalGet(result),
                    l.new_array(object_array),
                    LocalSet(array),
                    I32Const(0),
                    LocalSet(result),
                ]);
            }
            field(class, HEAD, 0, c);
            c.extend([
                LocalSet(cur),
                Block(EMPTY),
                Loop(EMPTY),
                LocalGet(cur),
                RefIsNull,
                BrIf(1),
            ]);
            if id {
                field(entry, ID, cur, c);
                c.extend([LocalGet(1), I32Eq, If(EMPTY)]);
            }
            if pass == 0 {
                field(class, TARGET, 0, c);
                c.push(LocalSet(array));
                nonnull(array, l, c);
                let args = |c: &mut Vec<W<'static>>| {
                    c.push(LocalGet(array));
                    for slot in [IMAGE, WIDTH, HEIGHT] {
                        field(entry, slot, cur, c);
                    }
                };
                args(c);
                c.extend([NIL, Call(provider(false, l)?), LocalSet(bits)]);
                flags(entry, cur, bits, true, c);
                if extra || matches!(self, Self::Wait(..)) {
                    field(entry, STATUS, cur, c);
                    c.extend([I32Const(LOADING | ERRORED | COMPLETE), I32And, I32Eqz]);
                    if !matches!(self, Self::Wait(..)) {
                        c.extend([LocalGet(param), I32And]);
                    }
                    c.push(If(EMPTY));
                    put(entry, cur, STATUS, LOADING, c);
                    args(c);
                    c.extend([LocalGet(cur), Call(provider(true, l)?), If(EMPTY)]);
                    put(entry, cur, STATUS, COMPLETE, c);
                    c.extend([End, End]);
                }
            }
            field(entry, STATUS, cur, c);
            match self {
                Self::Check(..) => c.extend([
                    I32Const(ABORTED | ERRORED | COMPLETE),
                    I32And,
                    I32Eqz,
                    If(EMPTY),
                    I32Const(0),
                    LocalSet(result),
                    End,
                ]),
                Self::Error(_) => c.extend([
                    I32Const(ERRORED),
                    I32Eq,
                    If(EMPTY),
                    I32Const(1),
                    Return,
                    End,
                ]),
                Self::Errors(_) => {
                    c.extend([I32Const(ERRORED), I32Eq, If(EMPTY)]);
                    if pass == 1 {
                        c.extend([LocalGet(array), cast(object_array), LocalGet(result)]);
                        field(entry, IMAGE, cur, c);
                        c.push(ArraySet(object_array));
                    }
                    c.extend([LocalGet(result), I32Const(1), I32Add, LocalSet(result), End]);
                }
                _ => c.extend([LocalGet(result), I32Or, LocalSet(result)]),
            }
            if id {
                c.push(End);
            }
            field(entry, NEXT, cur, c);
            c.extend([LocalSet(cur), Br(0), End, End]);
        }
        match self {
            Self::Wait(_, timed) => {
                // Native image producers complete synchronously. A custom component may
                // request a later callback, for which this runtime has no blocking pump.
                c.extend([LocalGet(result), I32Const(LOADING), I32And, If(EMPTY)]);
                throw(Builtin::UnsupportedOperationException, l, c);
                c.push(End);
                if timed {
                    c.extend([LocalGet(result), I32Const(COMPLETE), I32Eq]);
                }
            }
            Self::Errors(_) => c.push(LocalGet(array)),
            _ => c.push(LocalGet(result)),
        }
        Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
    }

    fn modify(self, class: u32, entry: u32, c: &mut Vec<W<'static>>) -> Vec<ValType> {
        let cur = match self {
            Self::Add(sized) => {
                if sized {
                    5
                } else {
                    3
                }
            }
            Self::Remove(n) => n + 1,
            _ => unreachable!(),
        };
        let prev = cur + 1;
        let link = |c: &mut Vec<W<'static>>| {
            c.extend([
                LocalGet(prev),
                RefIsNull,
                If(EMPTY),
                LocalGet(0),
                cast(class),
                LocalGet(cur),
                set(class, HEAD),
                Else,
                LocalGet(prev),
                cast(entry),
                LocalGet(cur),
                set(entry, NEXT),
                End,
            ]);
        };
        field(class, HEAD, 0, c);
        c.extend([
            LocalSet(cur),
            Block(EMPTY),
            Loop(EMPTY),
            LocalGet(cur),
            RefIsNull,
            BrIf(1),
        ]);
        field(entry, ID, cur, c);
        if let Self::Remove(n) = self {
            if n >= 2 {
                c.extend([LocalGet(2), I32Eq]);
            } else {
                c.extend([Drop, I32Const(1)]);
            }
            field(entry, IMAGE, cur, c);
            c.extend([LocalGet(1), RefEq, I32And]);
            if n == 4 {
                for i in [3, 4] {
                    field(entry, i, cur, c);
                    c.extend([LocalGet(i), I32Eq, I32And]);
                }
            }
            c.push(If(EMPTY));
            put(entry, cur, CANCELLED, 1, c);
            field(entry, NEXT, cur, c);
            c.push(LocalSet(cur));
            link(c);
            c.extend([Br(1), End]);
        } else {
            c.extend([LocalGet(2), I32GtS, BrIf(1)]);
        }
        c.extend([LocalGet(cur), LocalSet(prev)]);
        field(entry, NEXT, cur, c);
        c.extend([LocalSet(cur), Br(0), End, End]);
        if let Self::Add(sized) = self {
            c.extend([LocalGet(cur), LocalGet(1), LocalGet(2)]);
            if sized {
                c.extend([LocalGet(3), LocalGet(4)]);
            } else {
                c.extend([I32Const(-1), I32Const(-1)]);
            }
            c.extend([I32Const(0), I32Const(0), StructNew(entry), LocalSet(cur)]);
            link(c);
        }
        vec![PAYLOAD; 2]
    }
}

fn provider<R: Read + Seek>(load: bool, l: &mut Linker<R>) -> Result<u32> {
    if load {
        virtual_call(COMPONENT, "prepareImage", PREPARE, l)
    } else {
        virtual_call(COMPONENT, "checkImage", CHECK, l)
    }
}
fn set(ty: u32, field_index: u32) -> W<'static> {
    StructSet {
        struct_type_index: ty,
        field_index,
    }
}
fn put(ty: u32, obj: u32, slot: u32, value: i32, c: &mut Vec<W<'static>>) {
    c.extend([LocalGet(obj), cast(ty), I32Const(value), set(ty, slot)]);
}
fn flags(entry: u32, cur: u32, bits: u32, verify: bool, c: &mut Vec<W<'static>>) {
    c.push(Block(EMPTY));
    for (mask, status) in [(64, ERRORED), (128, ABORTED), (48, COMPLETE)] {
        c.extend([LocalGet(bits), I32Const(mask), I32And, If(EMPTY)]);
        put(entry, cur, STATUS, status, c);
        c.extend([Br(1), End]);
    }
    if verify {
        field(entry, STATUS, cur, c);
        c.extend([I32Const(ERRORED | COMPLETE), I32And, If(EMPTY)]);
        put(entry, cur, STATUS, ABORTED, c);
        c.push(End);
    }
    c.push(End);
}
