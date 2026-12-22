//! Local transfer objects stay inside the guest. Native clipboard access
//! is separate from a user-created Clipboard, including in headless mode.
use super::*;
use crate::wasm::bytecode::{
    collections,
    documents::{nonnull, throw},
};
use W::*;
mod clipboard;
mod flavor;
pub(in crate::wasm::bytecode) use flavor::constant;
const E: BlockType = BlockType::Empty;
const REF: BlockType = BlockType::Result(PAYLOAD);
const I: ValType = ValType::I32;
const BOARD: Builtin = Builtin::Desktop(Clipboard);
const DATA: Builtin = Builtin::Desktop(Transferable);
const FLAVOR: Builtin = Builtin::Desktop(DataFlavor);
const FLAVORS: &str = "[Ljava/awt/datatransfer/DataFlavor;";
const READ: &str = "(Ljava/awt/datatransfer/DataFlavor;)Ljava/lang/Object;";
const SUPPORT: &str = "(Ljava/awt/datatransfer/DataFlavor;)Z";
const PREFIX: &str = "JAVA_DATAFLAVOR:";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Action(u32),
    Event,
    Replace,
    Notify,
    Available,
    Read(bool),
    Selection(bool),
    Flavors,
    Class,
    Parameter,
    Mime(bool),
    Part(bool),
    Equal,
    Hash,
    Text,
    Reader,
    Clone,
    Exception,
    Encode(bool),
    Decode(bool),
    IsJava,
    NativeMap,
    System,
}

fn unsupported<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let ty = l.exception(Builtin::Desktop(UnsupportedFlavorException));
    let name = virtual_call(FLAVOR, "getHumanPresentableName", STRING, l)?;
    exceptions::throw_new_with_detail(ty, [LocalGet(1), Call(name)], c);
    Ok(())
}
impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Encode(_) | Self::Decode(_) | Self::IsJava | Self::NativeMap => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Action(_) | Self::Event => {
                c.extend([LocalGet(1), RefIsNull, If(E)]);
                throw(Builtin::IllegalArgumentException, l, c);
                c.push(End);
                put(class, 0, 0, LocalGet(1), c);
                if let Self::Action(n) = self {
                    put(class, 0, 1, LocalGet(2), c);
                    put(class, 0, 2, LocalGet(3), c);
                    if n == 5 {
                        put(class, 0, 3, LocalGet(4), c);
                    }
                    if n >= 4 {
                        put(class, 0, 4, LocalGet(n), c);
                    }
                }
            }
            Self::Notify => clipboard::notify(class, l, c)?,
            Self::Replace => return clipboard::replace(class, l, c),
            Self::Available | Self::Read(_) => {
                if matches!(self, Self::Read(_)) {
                    nonnull(1, l, c);
                }
                c.extend([
                    LocalGet(0),
                    NIL,
                    Call(virtual_call(
                        BOARD,
                        "getContents",
                        "(Ljava/lang/Object;)Ljava/awt/datatransfer/Transferable;",
                        l,
                    )?),
                    LocalTee(2),
                    RefIsNull,
                    If(E),
                ]);
                match self {
                    Self::Available => c.extend([
                        I32Const(0),
                        ArrayNewDefault(l.classes.load(FLAVORS)?),
                        Return,
                    ]),
                    Self::Read(true) => unsupported(l, c)?,
                    _ => c.extend([I32Const(0), Return]),
                }
                c.extend([End, LocalGet(2)]);
                if let Self::Read(read) = self {
                    let (name, desc) = if read {
                        ("getTransferData", READ)
                    } else {
                        ("isDataFlavorSupported", SUPPORT)
                    };
                    c.extend([LocalGet(1), Call(virtual_call(DATA, name, desc, l)?)]);
                } else {
                    c.push(Call(virtual_call(
                        DATA,
                        "getTransferDataFlavors",
                        "()[Ljava/awt/datatransfer/DataFlavor;",
                        l,
                    )?));
                }
                return Ok(vec![
                    PAYLOAD;
                    if matches!(self, Self::Available) {
                        2
                    } else {
                        1
                    }
                ]);
            }
            Self::Exception => {
                c.extend([
                    LocalGet(1),
                    RefIsNull,
                    I32Eqz,
                    If(E),
                    LocalGet(0),
                    cast(class),
                    LocalGet(1),
                    Call(virtual_call(FLAVOR, "getHumanPresentableName", STRING, l)?),
                    store(class, DETAIL_FIELD),
                    End,
                ]);
            }
            Self::Flavors | Self::Selection(_) => {
                let ty = l.classes.load_builtin(FLAVOR);
                c.push(Call(l.initialize(ty)));
                if matches!(self, Self::Selection(_)) {
                    nonnull(1, l, c);
                }
                for key in ["stringFlavor", "plainTextFlavor"] {
                    let slot = l.object_constant(FLAVOR, key).index;
                    if let Self::Selection(read) = self {
                        c.extend([
                            LocalGet(1),
                            GlobalGet(slot),
                            Call(virtual_call(FLAVOR, "equals", SUPPORT, l)?),
                            If(E),
                        ]);
                        if !read {
                            c.push(I32Const(1));
                        } else if key == "stringFlavor" {
                            field(class, 0, 0, c);
                        } else {
                            let (ty, new) = collections::constructor(
                                class,
                                Builtin::by_name("java/io/StringReader").unwrap(),
                                "(Ljava/lang/String;)V",
                                l,
                            )?;
                            c.extend([StructNewDefault(ty), LocalTee(2)]);
                            field(class, 0, 0, c);
                            c.extend([RefIsNull, If(REF), literal("", l), Else]);
                            field(class, 0, 0, c);
                            c.extend([End, Call(new), LocalGet(2)]);
                        }
                        c.extend([Return, End]);
                    } else {
                        c.push(GlobalGet(slot));
                    }
                }
                match self {
                    Self::Flavors => c.push(ArrayNewFixed {
                        array_type_index: l.classes.load(FLAVORS)?,
                        array_size: 2,
                    }),
                    Self::Selection(true) => {
                        unsupported(l, c)?;
                        return Ok(vec![PAYLOAD]);
                    }
                    _ => c.push(I32Const(0)),
                }
            }
            Self::Encode(data) => {
                c.extend([
                    LocalGet(0),
                    RefIsNull,
                    If(E),
                    NIL,
                    Return,
                    End,
                    literal(PREFIX, l),
                    LocalGet(0),
                ]);
                if data {
                    c.push(Call(virtual_call(FLAVOR, "getMimeType", STRING, l)?));
                }
                c.push(Call(l.concatenate_strings(2)));
            }
            Self::Decode(_) | Self::IsJava => {
                c.extend([
                    LocalGet(0),
                    RefIsNull,
                    If(BlockType::Result(I)),
                    I32Const(0),
                    Else,
                    LocalGet(0),
                    literal(PREFIX, l),
                    Call(virtual_call(
                        Builtin::String,
                        "startsWith",
                        "(Ljava/lang/String;)Z",
                        l,
                    )?),
                    End,
                ]);
                // Both a null input and an unrecognized native name decode to null.
                if let Self::Decode(data) = self {
                    c.extend([I32Eqz, If(E), NIL, Return, End]);
                    let ctor = if data {
                        let (ty, new) =
                            collections::constructor(class, FLAVOR, "(Ljava/lang/String;)V", l)?;
                        c.extend([StructNewDefault(ty), LocalTee(1)]);
                        Some(new)
                    } else {
                        None
                    };
                    c.extend([
                        LocalGet(0),
                        I32Const(PREFIX.len() as i32),
                        Call(virtual_call(
                            Builtin::String,
                            "substring",
                            "(I)Ljava/lang/String;",
                            l,
                        )?),
                        Call(virtual_call(Builtin::String, "trim", STRING, l)?),
                    ]);
                    if let Some(new) = ctor {
                        c.extend([Call(new), LocalGet(1)]);
                        return Ok(vec![PAYLOAD]);
                    }
                }
            }
            Self::System | Self::NativeMap => {
                if matches!(self, Self::System) {
                    c.extend([
                        Call(static_call(class, ENVIRONMENT, "isHeadless", "()Z", l)?),
                        If(E),
                    ]);
                    throw(HEADLESS, l, c);
                    c.push(End);
                }
                throw(Builtin::UnsupportedOperationException, l, c);
            }
            _ => return flavor::emit(self, class, l, c),
        }
        Ok(vec![])
    }
}
