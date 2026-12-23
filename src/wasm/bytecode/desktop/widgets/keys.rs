//! AWTKeyStroke values are canonical within a running application.
use super::*;
use crate::wasm::bytecode::collections::{self, Class as C};
use W::*;
mod sets;
pub(super) use sets::bindings;
const E: BlockType = BlockType::Empty;
const I: ValType = ValType::I32;
const KS: Builtin = Builtin::Desktop(AWTKeyStroke);
const EVENT: Builtin = Builtin::Desktop(KeyEvent);
const MODIFIERS: [(&str, i32, i32); 8] = [
    ("shift", 64, 1),
    ("ctrl", 128, 2),
    ("meta", 256, 4),
    ("alt", 512, 8),
    ("altGraph", 8192, 32),
    ("button1", 1024, 0),
    ("button2", 2048, 0),
    ("button3", 4096, 0),
];
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    KeyText,
    New(bool),
    Typed,
    Boxed,
    Code(bool),
    Parse,
    Event,
    Type,
    Hash,
    Equal,
    String,
    Get(bool),
    Set(bool),
    IsSet,
}
fn reject<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(If(E));
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.push(End);
}
fn codes(release: u16) -> impl Iterator<Item = (&'static str, i32)> {
    use crate::java::classfile::{Literal, Number};
    crate::wasm::bytecode::declarations::literal_fields(EVENT, release).filter_map(|f| {
        let Literal::Number(Number::Int(code)) = f.value else {
            return None;
        };
        Some((f.name.strip_prefix("VK_")?, code))
    })
}
impl Op {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::New(_) => PROTECTED,
            Self::KeyText
            | Self::Typed
            | Self::Boxed
            | Self::Code(_)
            | Self::Parse
            | Self::Event => PUBLIC | STATIC,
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
            Self::KeyText => {
                for (name, code) in codes(l.classes.target_release()) {
                    if name == "UNDEFINED" || name == "SEPARATER" {
                        continue;
                    }
                    c.extend([
                        LocalGet(0),
                        I32Const(code),
                        I32Eq,
                        If(E),
                        literal(&key_label(name), l),
                        Return,
                        End,
                    ]);
                }
                c.extend([
                    LocalGet(0),
                    I32Const(0x01000000),
                    I32And,
                    If(E),
                    LocalGet(0),
                    I32Const(0xffff),
                    I32And,
                    Call(static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(C)Ljava/lang/String;",
                        l,
                    )?),
                    Return,
                    End,
                    literal("Unknown keyCode: 0x", l),
                    LocalGet(0),
                    I32Const(16),
                    Call(static_call(
                        class,
                        Builtin::Wrapper(Primitive::Int),
                        "toString",
                        "(II)Ljava/lang/String;",
                        l,
                    )?),
                    Call(l.concatenate_strings(2)),
                ]);
            }
            Self::New(full) => {
                if full {
                    for i in 0..4 {
                        put(class, 0, i, LocalGet(i + 1), c);
                    }
                } else {
                    put(class, 0, 0, I32Const(65535), c);
                }
            }
            Self::Equal => {
                c.extend([
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(class)),
                    I32Eqz,
                    If(E),
                    I32Const(0),
                    Return,
                    End,
                    I32Const(1),
                ]);
                for i in 0..4 {
                    field(class, i, 0, c);
                    field(class, i, 1, c);
                    c.extend([I32Eq, I32And]);
                }
            }
            Self::Hash => {
                c.push(I32Const(2));
                for i in 0..3 {
                    field(class, i, 0, c);
                    c.extend([I32Const(1), I32Add, I32Mul]);
                }
                c.push(I32Const(2));
                field(class, 3, 0, c);
                c.extend([I32Sub, I32Add]);
            }
            Self::Type => {
                c.push(I32Const(400));
                c.push(I32Const(402));
                c.push(I32Const(401));
                field(class, 3, 0, c);
                c.push(Select);
                field(class, 1, 0, c);
                c.extend([I32Eqz, Select]);
            }
            Self::String => {
                for (name, mask, _) in MODIFIERS {
                    c.extend([literal(&format!("{name} "), l), literal("", l)]);
                    field(class, 2, 0, c);
                    c.extend([I32Const(mask), I32And, TypedSelect(PAYLOAD)]);
                }
                field(class, 1, 0, c);
                c.extend([I32Eqz, If(BlockType::Result(PAYLOAD)), literal("typed ", l)]);
                field(class, 0, 0, c);
                c.extend([
                    Call(static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(C)Ljava/lang/String;",
                        l,
                    )?),
                    Call(l.concatenate_strings(2)),
                    Else,
                    literal("released ", l),
                    literal("pressed ", l),
                ]);
                field(class, 3, 0, c);
                c.extend([TypedSelect(PAYLOAD), Block(BlockType::Result(PAYLOAD))]);
                for (name, code) in codes(l.classes.target_release()) {
                    field(class, 1, 0, c);
                    c.extend([I32Const(code), I32Eq, If(E), literal(name, l), Br(1), End]);
                }
                c.extend([
                    literal("UNKNOWN", l),
                    End,
                    Call(l.concatenate_strings(2)),
                    End,
                    Call(l.concatenate_strings(9)),
                ]);
            }
            Self::Get(_) | Self::Set(_) | Self::IsSet => return sets::emit(self, class, l, c),
            _ => return self.factory(class, l, c),
        }
        Ok(vec![])
    }

    fn factory<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![];
        let base = match self {
            Self::Code(true) => 3,
            Self::Code(false) | Self::Boxed => 2,
            Self::Parse => {
                locals.extend([PAYLOAD, PAYLOAD]);
                3
            }
            _ => 1,
        };
        let [ch, key, mods, up, stroke, existing] = [0, 1, 2, 3, 4, 5].map(|x| base + x);
        locals.extend([I, I, I, I, PAYLOAD, PAYLOAD]);
        c.extend([I32Const(65535), LocalSet(ch)]);
        match self {
            Self::Code(release) => {
                c.extend([LocalGet(0), LocalSet(key), LocalGet(1), LocalSet(mods)]);
                if release {
                    c.extend([LocalGet(2), LocalSet(up)]);
                }
            }
            Self::Typed => c.extend([LocalGet(0), LocalSet(ch)]),
            Self::Boxed => {
                c.extend([LocalGet(0), RefIsNull]);
                reject(l, c);
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(
                        Builtin::by_name("java/lang/Character").unwrap(),
                        "charValue",
                        "()C",
                        l,
                    )?),
                    LocalSet(ch),
                    LocalGet(1),
                    LocalSet(mods),
                ]);
            }
            Self::Event => {
                let ty = l.classes.load_builtin(EVENT);
                null_check_event(l, c);
                field(ty, 1, 0, c);
                c.extend([
                    I32Const(400),
                    I32Sub,
                    I32Const(2),
                    I32GtU,
                    If(E),
                    NIL,
                    Return,
                    End,
                ]);
                field(ty, 1, 0, c);
                c.extend([I32Const(400), I32Eq, If(E)]);
                field(ty, 6, 0, c);
                c.extend([LocalSet(ch), Else]);
                field(ty, 5, 0, c);
                c.push(LocalSet(key));
                field(ty, 1, 0, c);
                c.extend([
                    I32Const(402),
                    I32Eq,
                    LocalSet(up),
                    End,
                    LocalGet(0),
                    Call(virtual_call(
                        Builtin::Desktop(InputEvent),
                        "getModifiers",
                        "()I",
                        l,
                    )?),
                    LocalSet(mods),
                ]);
            }
            Self::Parse => parse(class, l, c)?,
            _ => unreachable!(),
        }
        // An old mask and its extended counterpart must produce the same object.
        c.extend([LocalGet(mods), I32Const(0x3fef), I32And, LocalSet(mods)]);
        for (_, mask, old) in MODIFIERS {
            if old == 0 {
                continue;
            }
            c.extend([
                LocalGet(mods),
                I32Const(mask | old),
                I32And,
                If(E),
                LocalGet(mods),
                I32Const(mask | old),
                I32Or,
                LocalSet(mods),
                End,
            ]);
        }
        let map = Builtin::Collections(C::HashMap);
        let cache = l.object_constant(map, "awtKeyStrokes").index;
        let (ty, new) = collections::constructor(class, map, "()V", l)?;
        c.extend([
            GlobalGet(cache),
            RefIsNull,
            If(E),
            StructNewDefault(ty),
            GlobalSet(cache),
            GlobalGet(cache),
            Call(new),
            End,
            LocalGet(ch),
            LocalGet(key),
            LocalGet(mods),
            LocalGet(up),
            StructNew(l.builtin_instance(KS)),
            LocalSet(stroke),
            GlobalGet(cache),
            LocalGet(stroke),
            Call(virtual_call(
                map,
                "get",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            LocalTee(existing),
            RefIsNull,
            If(E),
            GlobalGet(cache),
            LocalGet(stroke),
            LocalGet(stroke),
            Call(virtual_call(
                map,
                "put",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            Drop,
            LocalGet(stroke),
            Return,
            End,
            LocalGet(existing),
        ]);
        Ok(locals)
    }
}

fn null_check_event<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([LocalGet(0), RefIsNull, If(E)]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::NullPointerException),
    ));
    c.push(End);
}

fn parse<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let tokens = Builtin::Collections(C::StringTokenizer);
    let (ty, new) =
        collections::constructor(class, tokens, "(Ljava/lang/String;Ljava/lang/String;)V", l)?;
    let next = virtual_call(tokens, "nextToken", "()Ljava/lang/String;", l)?;
    let more = virtual_call(tokens, "hasMoreTokens", "()Z", l)?;
    let eq = l.string_equals();
    let (it, word, ch, key, mods, up) = (1, 2, 3, 4, 5, 6);
    c.extend([LocalGet(0), RefIsNull]);
    reject(l, c);
    c.extend([
        StructNewDefault(ty),
        LocalTee(it),
        LocalGet(0),
        literal(" ", l),
        Call(new),
        Block(E),
        Loop(E),
        LocalGet(it),
        Call(more),
        I32Eqz,
    ]);
    reject(l, c);
    c.extend([
        LocalGet(it),
        Call(next),
        LocalSet(word),
        LocalGet(it),
        Call(more),
        I32Eqz,
        BrIf(1),
    ]);
    for (name, mask, _) in MODIFIERS.into_iter().chain([("control", 128, 2)]) {
        c.extend([
            LocalGet(word),
            literal(name, l),
            Call(eq),
            If(E),
            LocalGet(mods),
            I32Const(mask),
            I32Or,
            LocalSet(mods),
            Br(1),
            End,
        ]);
    }
    for name in ["typed", "pressed", "released"] {
        c.extend([
            LocalGet(word),
            literal(name, l),
            Call(eq),
            If(E),
            LocalGet(it),
            Call(next),
            LocalSet(word),
            LocalGet(it),
            Call(more),
        ]);
        reject(l, c);
        if name == "typed" {
            c.extend([
                LocalGet(word),
                Call(virtual_call(Builtin::String, "length", "()I", l)?),
                I32Const(1),
                I32Ne,
            ]);
            reject(l, c);
            c.extend([
                LocalGet(word),
                I32Const(0),
                Call(virtual_call(Builtin::String, "charAt", "(I)C", l)?),
                LocalSet(ch),
                Br(2),
            ]);
        } else {
            c.extend([I32Const(i32::from(name == "released")), LocalSet(up), Br(2)]);
        }
        c.push(End);
    }
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.extend([
        End,
        End,
        LocalGet(ch),
        I32Const(65535),
        I32Eq,
        If(E),
        Block(E),
    ]);
    for (name, code) in codes(l.classes.target_release()) {
        c.extend([
            LocalGet(word),
            literal(name, l),
            Call(eq),
            If(E),
            I32Const(code),
            LocalSet(key),
            Br(1),
            End,
        ]);
    }
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.extend([End, End]);
    Ok(())
}

// Most English display names are the VK constant split into words.
fn key_label(name: &str) -> String {
    if let Some(digit) = name.strip_prefix("NUMPAD") {
        return format!("NumPad-{digit}");
    }
    match name {
        "BACK_SPACE" => "Backspace",
        "PRINTSCREEN" => "Print Screen",
        "BRACELEFT" => "Left Brace",
        "BRACERIGHT" => "Right Brace",
        "QUOTEDBL" => "Double Quote",
        "EURO_SIGN" => "Euro",
        "DEAD_ABOVEDOT" => "Dead Above Dot",
        "DEAD_ABOVERING" => "Dead Above Ring",
        "DEAD_DOUBLEACUTE" => "Dead Double Acute",
        "NONCONVERT" => "No Convert",
        "MODECHANGE" => "Mode Change",
        "FULL_WIDTH" => "Full-Width",
        "HALF_WIDTH" => "Half-Width",
        "INPUT_METHOD_ON_OFF" => "Input Method On/Off",
        "MULTIPLY" => "NumPad *",
        "ADD" => "NumPad +",
        "SEPARATOR" => "NumPad ,",
        "SUBTRACT" => "NumPad -",
        "DECIMAL" => "NumPad .",
        "DIVIDE" => "NumPad /",
        _ => {
            return name
                .strip_prefix("KP_")
                .unwrap_or(name)
                .split('_')
                .map(|s| format!("{}{}", &s[..1], s[1..].to_ascii_lowercase()))
                .collect::<Vec<_>>()
                .join(" ");
        }
    }
    .to_owned()
}
