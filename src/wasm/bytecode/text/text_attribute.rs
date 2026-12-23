//! java.awt.font.TextAttribute keys and boxed constants from the Java 25 API.
use super::*;
use crate::wasm::bytecode::boxing::Primitive;

enum Value {
    Key(&'static str),
    Float(f32),
    Integer(i32),
    Boolean(bool),
}
use Value::*;

macro_rules! constants {
    ($($name:literal => $value:expr,)+) => {
        pub(in crate::wasm::bytecode) const NAMES:&[&str]=&[$($name,)+];
        fn value(name:&str)->Value{
            match name { $($name=>$value,)+ _=>unreachable!("unknown text attribute") }
        }
    }
}
constants! {
    "FAMILY" => Key("family"),
    "WEIGHT" => Key("weight"),
    "WEIGHT_EXTRA_LIGHT" => Float(0.5),
    "WEIGHT_LIGHT" => Float(0.75),
    "WEIGHT_DEMILIGHT" => Float(0.875),
    "WEIGHT_REGULAR" => Float(1.0),
    "WEIGHT_SEMIBOLD" => Float(1.25),
    "WEIGHT_MEDIUM" => Float(1.5),
    "WEIGHT_DEMIBOLD" => Float(1.75),
    "WEIGHT_BOLD" => Float(2.0),
    "WEIGHT_HEAVY" => Float(2.25),
    "WEIGHT_EXTRABOLD" => Float(2.5),
    "WEIGHT_ULTRABOLD" => Float(2.75),
    "WIDTH" => Key("width"),
    "WIDTH_CONDENSED" => Float(0.75),
    "WIDTH_SEMI_CONDENSED" => Float(0.875),
    "WIDTH_REGULAR" => Float(1.0),
    "WIDTH_SEMI_EXTENDED" => Float(1.25),
    "WIDTH_EXTENDED" => Float(1.5),
    "POSTURE" => Key("posture"),
    "POSTURE_REGULAR" => Float(0.0),
    "POSTURE_OBLIQUE" => Float(0.20),
    "SIZE" => Key("size"),
    "TRANSFORM" => Key("transform"),
    "SUPERSCRIPT" => Key("superscript"),
    "SUPERSCRIPT_SUPER" => Integer(1),
    "SUPERSCRIPT_SUB" => Integer(-1),
    "FONT" => Key("font"),
    "CHAR_REPLACEMENT" => Key("char_replacement"),
    "FOREGROUND" => Key("foreground"),
    "BACKGROUND" => Key("background"),
    "UNDERLINE" => Key("underline"),
    "UNDERLINE_ON" => Integer(0),
    "STRIKETHROUGH" => Key("strikethrough"),
    "STRIKETHROUGH_ON" => Boolean(true),
    "RUN_DIRECTION" => Key("run_direction"),
    "RUN_DIRECTION_LTR" => Boolean(false),
    "RUN_DIRECTION_RTL" => Boolean(true),
    "BIDI_EMBEDDING" => Key("bidi_embedding"),
    "JUSTIFICATION" => Key("justification"),
    "JUSTIFICATION_FULL" => Float(1.0),
    "JUSTIFICATION_NONE" => Float(0.0),
    "INPUT_METHOD_HIGHLIGHT" => Key("input method highlight"),
    "INPUT_METHOD_UNDERLINE" => Key("input method underline"),
    "UNDERLINE_LOW_ONE_PIXEL" => Integer(1),
    "UNDERLINE_LOW_TWO_PIXEL" => Integer(2),
    "UNDERLINE_LOW_DOTTED" => Integer(3),
    "UNDERLINE_LOW_GRAY" => Integer(4),
    "UNDERLINE_LOW_DASHED" => Integer(5),
    "SWAP_COLORS" => Key("swap_colors"),
    "SWAP_COLORS_ON" => Boolean(true),
    "NUMERIC_SHAPING" => Key("numeric_shaping"),
    "KERNING" => Key("kerning"),
    "KERNING_ON" => Integer(1),
    "LIGATURES" => Key("ligatures"),
    "LIGATURES_ON" => Integer(1),
    "TRACKING" => Key("tracking"),
    "TRACKING_TIGHT" => Float(-0.04),
    "TRACKING_LOOSE" => Float(0.04),
}
pub(in crate::wasm::bytecode) fn ty(name: &str) -> Builtin {
    match value(name) {
        Key(_) => TextAttribute.builtin(),
        Float(_) => Builtin::Wrapper(Primitive::Float),
        Integer(_) => Builtin::Wrapper(Primitive::Int),
        Boolean(_) => Builtin::Wrapper(Primitive::Boolean),
    }
}

pub(in crate::wasm::bytecode) fn initialize<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    match value(name) {
        Key(label) => c.extend([
            W::Call(concat::word(label, l)),
            W::StructNew(l.builtin_instance(TextAttribute.builtin())),
        ]),
        Float(f) => c.extend([
            W::F32Const(f.into()),
            W::Call(l.wrapper_factory(Primitive::Float)),
        ]),
        Integer(i) => c.extend([W::I32Const(i), W::Call(l.wrapper_factory(Primitive::Int))]),
        Boolean(b) => c.extend([
            W::I32Const(i32::from(b)),
            W::Call(l.wrapper_factory(Primitive::Boolean)),
        ]),
    }
}

// Serialized keys must recover the exact singleton used by attributed maps.
pub(super) fn resolve<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
    c.push(W::Call(l.initialize(class)));
    for &name in NAMES {
        let Key(label) = value(name) else { continue };
        c.push(W::Call(concat::word(label, l)));
        read(class, 0, 0, c);
        c.extend([
            W::Call(equals),
            W::If(BlockType::Empty),
            W::GlobalGet(l.object_constant(TextAttribute.builtin(), name).index),
            W::Return,
            W::End,
        ]);
    }
    c.extend(exceptions::throw_new(l.exception(
        Builtin::by_name("java/io/InvalidObjectException").unwrap(),
    )));
    Ok(())
}

pub(super) fn calendar_field<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    use crate::wasm::archive_runtime::message_format::{CALENDAR_FIELDS, DATE_FIELDS};
    c.extend([
        W::LocalGet(0),
        W::I32Const(17),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.extend([W::End, W::Call(l.initialize(class))]);
    for (&name, index) in DATE_FIELDS.iter().zip(CALENDAR_FIELDS) {
        if index < 0 {
            continue;
        }
        c.extend([
            W::LocalGet(0),
            W::I32Const(index),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::GlobalGet(l.object_constant(DateField.builtin(), name).index),
            W::Return,
            W::End,
        ]);
    }
    // Calendar's two offset fields have no DateFormat.Field.
    c.push(W::RefNull(NULL_REF));
}

pub(super) fn resolve_field<R: Read + Seek>(
    owner: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let keys = crate::wasm::bytecode::declarations::object_constants(
        owner.builtin(),
        l.classes.target_release(),
    )
    .unwrap();
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(l.class_mirror(class).1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::Call(l.initialize(class)),
    ]);
    for &name in keys {
        let key = l.object_constant(owner.builtin(), name).index;
        c.extend([
            W::GlobalGet(key),
            crate::wasm::bytecode::documents::cast(class),
            W::StructGet {
                struct_type_index: class,
                field_index: 0,
            },
        ]);
        read(class, 0, 0, c);
        c.extend([
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::GlobalGet(key),
            W::Return,
            W::End,
        ]);
    }
    c.push(W::End);
    c.extend(exceptions::throw_new(l.exception(
        Builtin::by_name("java/io/InvalidObjectException").unwrap(),
    )));
    Ok(())
}
