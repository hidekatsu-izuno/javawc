//! Property editor registration, convention lookup and headless scalar editors.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive, collections, concat::word, documents::nonnull, exceptions,
    instant::static_call, link::NULL_REF,
};
use wasm_encoder::BlockType;
const MANAGER: Builtin = Builtin::Beans(PropertyEditorManager);
const SUPPORT: Builtin = Builtin::Beans(PropertyEditorSupport);
const SCALAR: Builtin = Builtin::Beans(ScalarEditor);
const MAP: Builtin = Builtin::Collections(collections::Class::HashMap);
const STRINGS: &str = "[Ljava/lang/String;";
const PATH: &str = "()[Ljava/lang/String;";
const DEFAULT: &str = "sun.beans.editors";
const KIND: u32 = 3;
const TYPES: [Primitive; 7] = [
    Primitive::Boolean,
    Primitive::Byte,
    Primitive::Short,
    Primitive::Int,
    Primitive::Long,
    Primitive::Float,
    Primitive::Double,
];
const STRING_KIND: i32 = 8;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Register,
    Find,
    Path(bool, bool),
    Parse,
    Tags,
    Text(bool),
}
impl Method {
    runtime_methods! {
     [pub(super) fn] class,name,descriptor => Self;
     (PropertyEditorManager,"<init>","()V") => Self::Init,
     (PropertyEditorManager,"registerEditor","(Ljava/lang/Class;Ljava/lang/Class;)V") => Self::Register,
     (PropertyEditorManager,"findEditor","(Ljava/lang/Class;)Ljava/beans/PropertyEditor;") => Self::Find,
     (PropertyEditorManager,"getEditorSearchPath",PATH) => Self::Path(false, false),
     (PropertyEditorManager,"setEditorSearchPath","([Ljava/lang/String;)V") => Self::Path(true, false),
     (Introspector,"getBeanInfoSearchPath",PATH) => Self::Path(false, true),
     (Introspector,"setBeanInfoSearchPath","([Ljava/lang/String;)V") => Self::Path(true, true),
     (ScalarEditor,"setAsText",SET_STRING)=> Self::Parse,
     (ScalarEditor,"getAsText",GET_STRING)=> Self::Text(false),
     (ScalarEditor,"getJavaInitializationString",GET_STRING)=> Self::Text(true),
     (ScalarEditor,"getTags",PATH)=>Self::Tags,
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Register | Self::Find | Self::Path(..) => PUBLIC | STATIC,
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
            Self::Init => {}
            Self::Path(set_path, info) => {
                let (owner, key, default) = if info {
                    (
                        Builtin::Beans(Introspector),
                        "beanInfoPath",
                        "sun.beans.infos",
                    )
                } else {
                    (MANAGER, "editorPath", DEFAULT)
                };
                let path = l.object_constant(owner, key).index;
                let arr = l.classes.load(STRINGS)?;
                if set_path {
                    c.extend([
                        W::LocalGet(0),
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                        W::ArrayNewFixed {
                            array_type_index: arr,
                            array_size: 0,
                        },
                        W::Else,
                        W::LocalGet(0),
                        W::Call(l.object_clone()),
                        W::End,
                        W::GlobalSet(path),
                    ]);
                } else {
                    c.extend([
                        W::GlobalGet(path),
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                        W::Call(word(default, l)),
                        W::ArrayNewFixed {
                            array_type_index: arr,
                            array_size: 1,
                        },
                        W::Else,
                        W::GlobalGet(path),
                        W::Call(l.object_clone()),
                        W::End,
                    ]);
                }
            }
            Self::Register => {
                nonnull(0, l, c);
                let map = l.object_constant(MANAGER, "editors").index;
                c.extend([W::GlobalGet(map), W::RefIsNull, W::If(BlockType::Empty)]);
                change_support::construct(class, MAP, "()V", 2, [], l, c)?;
                c.extend([
                    W::LocalGet(2),
                    W::GlobalSet(map),
                    W::End,
                    W::GlobalGet(map),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        MAP,
                        "put",
                        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                    W::Drop,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Find => return find(class, l, c),
            Self::Parse => {
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                ]);
                for (i, p) in TYPES.into_iter().enumerate() {
                    c.extend(get(class, KIND, 0));
                    c.extend([
                        W::I32Const(i as i32 + 1),
                        W::I32Eq,
                        W::If(BlockType::Result(PAYLOAD)),
                    ]);
                    if p == Primitive::Boolean {
                        let equals = virtual_call(
                            Builtin::String,
                            "equalsIgnoreCase",
                            "(Ljava/lang/String;)Z",
                            l,
                        )?;
                        for label in ["True", "False"] {
                            c.extend([W::LocalGet(1), W::Call(word(label, l)), W::Call(equals)]);
                        }
                        c.extend([W::I32Or, W::I32Eqz, W::If(BlockType::Empty)]);
                        exceptions::throw_new_with_message(
                            l.exception(Builtin::IllegalArgumentException),
                            W::LocalGet(1),
                            c,
                        );
                        c.push(W::End);
                    }
                    let op =
                        if matches!(p, Primitive::Boolean | Primitive::Float | Primitive::Double) {
                            "valueOf"
                        } else {
                            "decode"
                        };
                    c.extend([
                        W::LocalGet(1),
                        W::Call(static_call(
                            class,
                            Builtin::Wrapper(p),
                            op,
                            &format!("(Ljava/lang/String;)L{};", p.wrapper()),
                            l,
                        )?),
                        W::Else,
                    ]);
                }
                c.push(W::LocalGet(1));
                for _ in 0..=TYPES.len() {
                    c.push(W::End);
                }
                c.push(W::Call(virtual_call(SUPPORT, "setValue", SET_OBJECT, l)?));
            }
            Self::Tags => {
                c.extend(get(class, KIND, 0));
                c.extend([
                    W::I32Const(1),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word("True", l)),
                    W::Call(word("False", l)),
                    W::ArrayNewFixed {
                        array_type_index: l.classes.load(STRINGS)?,
                        array_size: 2,
                    },
                    W::Else,
                    W::RefNull(NULL_REF),
                    W::End,
                ]);
            }
            Self::Text(init) => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(SUPPORT, "getValue", GET_OBJECT, l)?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    if init {
                        W::Call(word("null", l))
                    } else {
                        W::RefNull(NULL_REF)
                    },
                    W::Return,
                    W::End,
                ]);
                if !init {
                    c.extend(get(class, KIND, 0));
                    // PropertyEditorSupport.setValue accepts arbitrary objects.
                    // BooleanEditor only displays actual Boolean values.
                    let boolean = l.classes.load_builtin(Builtin::Wrapper(Primitive::Boolean));
                    c.extend([
                        W::I32Const(1),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(boolean)),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::RefNull(NULL_REF),
                        W::Return,
                        W::End,
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Wrapper(Primitive::Boolean),
                            "booleanValue",
                            "()Z",
                            l,
                        )?),
                        W::If(BlockType::Result(PAYLOAD)),
                        W::Call(word("True", l)),
                        W::Else,
                        W::Call(word("False", l)),
                        W::End,
                        W::Return,
                        W::End,
                    ]);
                }
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::Object, "toString", GET_STRING, l)?),
                ]);
                if init {
                    c.push(W::LocalSet(1));
                    c.extend(get(class, KIND, 0));
                    c.extend([W::I32Const(STRING_KIND), W::I32Eq, W::If(BlockType::Empty)]);
                    let string = l.runtime_string();
                    let chars = l.classes.load("[C")?;
                    c.extend(crate::wasm::bytecode::standard::text(1, string, chars));
                    c.extend([
                        W::Call(l.import(crate::wasm::archive_runtime::Import::StringJavaLiteral)),
                        W::StructNew(string),
                        W::Return,
                        W::End,
                    ]);
                    for (kind, pre, post) in [
                        (2, "((byte)", ")"),
                        (3, "((short)", ")"),
                        (5, "", "L"),
                        (6, "", "F"),
                    ] {
                        c.extend(get(class, KIND, 0));
                        c.extend([
                            W::I32Const(kind),
                            W::I32Eq,
                            W::If(BlockType::Empty),
                            W::Call(word(pre, l)),
                            W::LocalGet(1),
                            W::Call(word(post, l)),
                            W::Call(l.concatenate_strings(3)),
                            W::Return,
                            W::End,
                        ]);
                    }
                    c.push(W::LocalGet(1));
                }
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}

// Slot 1 carries the candidate editor class or the constructed instance.
// Ordinary lookup misses and inaccessible constructors fall through.
fn attempt<R: Read + Seek>(named: bool, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.push(W::LocalGet(1));
    if named {
        // A one-argument Class.forName call here would use the built-in
        // manager's bootstrap loader, hiding editors from the application.
        c.extend([
            W::I32Const(1),
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Class,
                "getClassLoader",
                "()Ljava/lang/ClassLoader;",
                l,
            )?),
            W::LocalTee(1),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(l.loader(l.application_loader())),
            W::Else,
            W::LocalGet(1),
            W::End,
            W::Call(l.for_name_lookup()),
        ]);
    }
    let editor = l.classes.load_builtin(Builtin::Beans(PropertyEditor));
    c.extend([
        W::LocalSet(1),
        W::Call(l.class_mirror(editor).1),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            l,
        )?),
        W::I32Eqz,
        W::BrIf(2),
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Class, "newInstance", GET_OBJECT, l)?),
        W::Return,
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(1),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::Exception),
        )),
        W::BrIf(0),
        W::LocalGet(1),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}
fn find<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, l, c);
    let map = l.object_constant(MANAGER, "editors").index;
    let arr = l.classes.load(STRINGS)?;
    let equals = virtual_call(Builtin::String, "equals", EQUALS, l)?;
    retain_editors(l)?;
    c.extend([
        W::Block(BlockType::Empty),
        W::GlobalGet(map),
        W::RefIsNull,
        W::BrIf(0),
        W::GlobalGet(map),
        W::LocalGet(0),
        W::Call(virtual_call(MAP, "containsKey", EQUALS, l)?),
        W::I32Eqz,
        W::BrIf(0),
        W::I32Const(1),
        W::LocalSet(6),
        W::GlobalGet(map),
        W::LocalGet(0),
        W::Call(virtual_call(
            MAP,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(1),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    attempt(false, l, c)?;
    c.push(W::End);
    // Registered primitives have priority over package lookup. A null
    // registration suppresses the original built-in primitive mapping.
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(6),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    for (i, p) in TYPES.into_iter().enumerate() {
        c.extend([
            W::I32Const(i as i32 + 1),
            W::LocalSet(5),
            W::LocalGet(0),
            W::Call(l.primitive_mirror(p).1),
            W::RefEq,
            W::BrIf(1),
        ]);
    }
    c.extend([
        W::End,
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Class, "getName", GET_STRING, l)?),
        W::Call(word("Editor", l)),
        W::Call(l.concatenate_strings(2)),
        W::LocalTee(2),
        W::LocalSet(1),
    ]);
    attempt(true, l, c)?;
    c.extend([
        W::LocalGet(2),
        W::LocalGet(2),
        W::I32Const(46),
        W::Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(2),
        W::Call(static_call(class, MANAGER, "getEditorSearchPath", PATH, l)?),
        W::LocalSet(3),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(3),
        cast(arr),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(3),
        cast(arr),
        W::LocalGet(4),
        W::ArrayGet(arr),
        W::LocalSet(1),
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(4),
        W::LocalGet(1),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(1),
        W::Call(word(DEFAULT, l)),
        W::Call(equals),
        W::LocalGet(1),
        W::Call(word("com.sun.beans.editors", l)),
        W::Call(equals),
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    for (i, p) in TYPES.into_iter().enumerate() {
        let ty = l.classes.load_builtin(Builtin::Wrapper(p));
        c.extend([
            W::I32Const(i as i32 + 1),
            W::LocalSet(5),
            W::LocalGet(0),
            W::Call(l.class_mirror(ty).1),
            W::RefEq,
            W::BrIf(3),
        ]);
    }
    let string = l.runtime_string();
    c.extend([
        W::I32Const(STRING_KIND),
        W::LocalSet(5),
        W::LocalGet(0),
        W::Call(l.class_mirror(string).1),
        W::RefEq,
        W::BrIf(3),
        W::Else,
        W::LocalGet(1),
        W::Call(word(".", l)),
        W::LocalGet(2),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(1),
    ]);
    attempt(true, l, c)?;
    c.extend([
        W::End,
        W::Br(0),
        W::End,
        W::End,
        // Enum editors are the fallback after registration and path lookup.
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Class, "isEnum", "()Z", l)?),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(l.builtin_instance(Builtin::Beans(EnumEditor))),
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::Return,
        W::End,
    ]);
    let ty = l.builtin_instance(SCALAR);
    let base = l.classes.load_builtin(SUPPORT);
    let init = l
        .construct(class, &reference(SUPPORT, "<init>", "()V"), base, ty)?
        .expect("support constructor");
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(1),
        W::Call(init),
        W::LocalGet(1),
        cast(ty),
        W::LocalGet(5),
        W::StructSet {
            struct_type_index: ty,
            field_index: KIND,
        },
        W::LocalGet(1),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

pub(super) fn retain_editors<R: Read + Seek>(l: &mut Linker<R>) -> Result<Vec<u32>> {
    let mut editors = Vec::new();
    let mut edges = l.classes.bean_subtypes(|_| {});
    let mut todo = vec![
        PropertyEditor.name().to_owned(),
        PropertyEditorSupport.name().to_owned(),
    ];
    while let Some(parent) = todo.pop() {
        for child in edges.remove(&parent).unwrap_or_default() {
            let ty = l.classes.load(&child)?;
            if l.classes.access(ty) & (ABSTRACT | INTERFACE) == 0 {
                editors.push(ty);
                l.reflect_allocate(ty)?;
                l.class_mirror(ty);
            }
            todo.push(child);
        }
    }
    editors.sort_unstable();
    editors.dedup();
    Ok(editors)
}
