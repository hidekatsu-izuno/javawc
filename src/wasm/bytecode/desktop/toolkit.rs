//! Headless toolkit. File and URL images share a per-toolkit cache. Decoding
//! is deferred until a consumer requests pixels or calls prepareImage.
use super::*;
use crate::wasm::bytecode::{
    NIL, collections,
    documents::{cast, field, nonnull},
    http, renderable,
};
use W::*;

const TOOLKIT: Builtin = Builtin::Desktop(Toolkit);
const IMAGE: Builtin = Builtin::Renderable(renderable::Class::ToolkitImage);
const SOURCE: Builtin = Builtin::Renderable(renderable::Class::UrlSource);
const MAP: Builtin = Builtin::Collections(collections::Class::HashMap);
const FILE: &str = "(Ljava/lang/String;)Ljava/awt/Image;";
const URL: &str = "(Ljava/net/URL;)Ljava/awt/Image;";
const BYTES: &str = "([BII)Ljava/awt/Image;";
const PRODUCER: &str = "(Ljava/awt/image/ImageProducer;)Ljava/awt/Image;";
const PREPARE: &str = "(Ljava/awt/Image;IILjava/awt/image/ImageObserver;)Z";
const CHECK: &str = "(Ljava/awt/Image;IILjava/awt/image/ImageObserver;)I";
const METRICS: &str = "(Ljava/awt/Font;)Ljava/awt/FontMetrics;";
const FONTS: &str = "()[Ljava/lang/String;";
const EMPTY: BlockType = BlockType::Empty;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Default,
    ComponentToolkit,
    TreeLock(bool),
    AlwaysOnTop,
    FrameState,
    ScreenSize,
    Buttons,
    Pointer,
    MousePosition(bool),
    PointerDevice,
    PointerLocation,
    Resolution,
    Model,
    Property,
    Fonts,
    Metrics(bool),
    Bytes,
    Slice,
    Producer,
    Load(bool, bool),
    Check(bool),
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (MouseInfo,"getNumberOfButtons","()I")=>Self::Buttons,
        (MouseInfo,"getPointerInfo","()Ljava/awt/PointerInfo;")=>Self::Pointer,
        (PointerInfo,"getDevice","()Ljava/awt/GraphicsDevice;")=>Self::PointerDevice,
        (PointerInfo,"getLocation","()Ljava/awt/Point;")=>Self::PointerLocation,
        (Component,"getMousePosition","()Ljava/awt/Point;")=>Self::MousePosition(false),
        (Container,"getMousePosition","(Z)Ljava/awt/Point;")=>Self::MousePosition(true),
        (Component,"getTreeLock","()Ljava/lang/Object;")=>Self::TreeLock(false),
        (MenuComponent,"getTreeLock","()Ljava/lang/Object;")=>Self::TreeLock(true),
        (Component,"getToolkit","()Ljava/awt/Toolkit;")=>Self::ComponentToolkit,
        (Component,"getFontMetrics",METRICS)=>Self::Metrics(true),
        (Toolkit | Window,"isAlwaysOnTopSupported","()Z")=>Self::AlwaysOnTop,
        (Toolkit,"isFrameStateSupported","(I)Z")=>Self::FrameState,
        (HeadlessToolkit,"getScreenSize","()Ljava/awt/Dimension;")=>Self::ScreenSize,
        (HeadlessToolkit,"getScreenResolution","()I")=>Self::Resolution,
        (HeadlessToolkit,"getColorModel","()Ljava/awt/image/ColorModel;")=>Self::Model,
        (Toolkit,"getDefaultToolkit","()Ljava/awt/Toolkit;")=>Self::Default,
        (Toolkit,"getProperty","(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;")=>Self::Property,
        (Toolkit,"createImage","([B)Ljava/awt/Image;")=>Self::Bytes,
        (HeadlessToolkit,"getFontList",FONTS)=>Self::Fonts,
        (HeadlessToolkit,"getFontMetrics",METRICS)=>Self::Metrics(false),
        (HeadlessToolkit,"createImage",BYTES)=>Self::Slice,
        (HeadlessToolkit,"createImage",PRODUCER)=>Self::Producer,
        (HeadlessToolkit,"createImage"|"getImage",FILE|URL)=>Self::Load(name=="getImage",descriptor==FILE),
        (HeadlessToolkit,"prepareImage",PREPARE)=>Self::Check(true),
        (HeadlessToolkit,"checkImage",CHECK)=>Self::Check(false),
    }
    pub(super) fn access(self) -> u16 {
        if let Self::TreeLock(menu) = self {
            return FINAL | if menu { PROTECTED } else { PUBLIC };
        }
        if matches!(self, Self::Default | Self::Property | Self::Buttons | Self::Pointer) {
            PUBLIC | STATIC
        } else {
            PUBLIC
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::TreeLock(_) => {
                // Components and menus synchronize on the same monitor across all trees.
                let slot = l.object_constant(Builtin::Desktop(Component), "LOCK").index;
                c.extend([
                    GlobalGet(slot),
                    RefIsNull,
                    If(EMPTY),
                    StructNewDefault(l.builtin_instance(Builtin::Object)),
                    LocalSet(1),
                ]);
                l.publish_shared_object(1, c);
                c.extend([LocalGet(1), GlobalSet(slot), End, GlobalGet(slot)]);
                return Ok(vec![PAYLOAD]);
            }
            Self::ComponentToolkit => c.push(Call(static_call(
                class,
                TOOLKIT,
                "getDefaultToolkit",
                "()Ljava/awt/Toolkit;",
                l,
            )?)),
            Self::AlwaysOnTop => c.extend([
                Call(static_call(class, ENVIRONMENT, "isHeadless", "()Z", l)?),
                I32Eqz,
            ]),
            Self::PointerDevice => field(class, 0, 0, c),
            Self::PointerLocation => {
                field(class, 1, 0, c);
                field(class, 2, 0, c);
                c.push(StructNew(l.builtin_instance(point::OWNER)));
            }
            Self::Model | Self::Resolution | Self::ScreenSize | Self::FrameState
            | Self::Buttons | Self::Pointer | Self::MousePosition(_) => {
                c.extend([
                    Call(static_call(class, ENVIRONMENT, "isHeadless", "()Z", l)?),
                    If(EMPTY),
                ]);
                c.extend(exceptions::throw_new(l.exception(HEADLESS)));
                c.push(End);
                match self {
                    Self::Buttons => c.push(I32Const(3)),
                    Self::Pointer | Self::MousePosition(_) => {
                        use crate::wasm::{archive_runtime::Import, bytecode::arrays::ARRAY_HEAP};
                        let chars = l.classes.load("[C")?;
                        let local = match self {
                            Self::MousePosition(arg) => {
                                c.extend([
                                    LocalGet(0),
                                    Call(virtual_call(Builtin::Desktop(Component), "isShowing", "()Z", l)?),
                                    I32Eqz, If(EMPTY), NIL, Return, End,
                                ]);
                                1 + u32::from(arg)
                            }
                            _ => 0,
                        };
                        // The input pair selects a component and whether descendants
                        // count. ID zero requests the virtual desktop coordinates.
                        c.extend([I32Const(2), l.new_array(chars), LocalSet(local)]);
                        if let Self::MousePosition(arg) = self {
                            c.extend([LocalGet(local), cast(chars), I32Const(0)]);
                            field(class, widgets::ID, 0, c);
                            c.extend([I32Eqz, If(EMPTY), NIL, Return, End]);
                            field(class, widgets::ID, 0, c);
                            c.extend([ArraySet(chars), LocalGet(local), cast(chars), I32Const(1),
                                if arg { LocalGet(1) } else { I32Const(1) }, ArraySet(chars)]);
                        }
                        c.extend([
                            literal("pointer", l),
                            Call(virtual_call(Builtin::String, "toCharArray", "()[C", l)?),
                            RefCastNonNull(ARRAY_HEAP), RefNull(ARRAY_HEAP),
                            LocalGet(local), RefCastNonNull(ARRAY_HEAP),
                            Call(l.import(Import::BrowserExchange)),
                            I32Eqz, If(EMPTY), NIL, Return, End,
                        ]);
                        if matches!(self, Self::Pointer) {
                            c.extend([
                                Call(static_call(class, ENVIRONMENT, "getLocalGraphicsEnvironment",
                                    "()Ljava/awt/GraphicsEnvironment;", l)?),
                                Call(virtual_call(ENVIRONMENT, "getDefaultScreenDevice",
                                    "()Ljava/awt/GraphicsDevice;", l)?),
                            ]);
                        }
                        for i in 0..2 {
                            c.extend([LocalGet(local), cast(chars), I32Const(i), ArrayGetU(chars)]);
                        }
                        let result = if matches!(self, Self::Pointer) {
                            Builtin::Desktop(PointerInfo)
                        } else {
                            point::OWNER
                        };
                        c.push(StructNew(l.builtin_instance(result)));
                        return Ok(vec![PAYLOAD]);
                    }
                    Self::Model => c.push(Call(static_call(
                        class,
                        Builtin::Desktop(ColorModel),
                        "getRGBdefault",
                        "()Ljava/awt/image/ColorModel;",
                        l,
                    )?)),
                    // The browser implements the three independent Frame state bits.
                    Self::FrameState => c.extend([LocalGet(1), I32Const(7), I32LeU]),
                    Self::Resolution => c.push(I32Const(96)), // Browser layout uses CSS pixels.
                    Self::ScreenSize => {
                        use crate::wasm::{archive_runtime::Import, bytecode::arrays::ARRAY_HEAP};
                        let chars = l.classes.load("[C")?;
                        c.extend([
                            literal("viewport", l),
                            Call(virtual_call(Builtin::String, "toCharArray", "()[C", l)?),
                            RefCastNonNull(ARRAY_HEAP),
                            RefNull(ARRAY_HEAP),
                            I32Const(2),
                            l.new_array(chars),
                            LocalTee(1),
                            RefCastNonNull(ARRAY_HEAP),
                            Call(l.import(Import::BrowserExchange)),
                            Drop,
                        ]);
                        for i in 0..2 {
                            c.extend([LocalGet(1), cast(chars), I32Const(i), ArrayGetU(chars)]);
                        }
                        c.push(StructNew(l.builtin_instance(point::DIMENSION)));
                        return Ok(vec![PAYLOAD]);
                    }
                    _ => unreachable!(),
                }
            }
            Self::Default => {
                let ty = l.builtin_instance(Builtin::Desktop(HeadlessToolkit));
                let slot = l.object_constant(TOOLKIT, "toolkit").index;
                let (map, init) = collections::constructor(class, MAP, "()V", l)?;
                c.extend([
                    GlobalGet(slot),
                    RefIsNull,
                    If(EMPTY),
                    StructNewDefault(map),
                    LocalTee(0),
                    Call(init),
                    LocalGet(0),
                    StructNew(ty),
                    GlobalSet(slot),
                    End,
                    GlobalGet(slot),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Property => {
                nonnull(0, l, c);
                let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
                // Common AWT key names, with caller-supplied fallback for unknown keys.
                for (key, value) in [
                    ("AWT.enter", "Enter"),
                    ("AWT.backSpace", "Backspace"),
                    ("AWT.tab", "Tab"),
                    ("AWT.escape", "Escape"),
                    ("AWT.space", "Space"),
                    ("AWT.shift", "Shift"),
                    ("AWT.control", "Ctrl"),
                    ("AWT.alt", "Alt"),
                    ("AWT.meta", "Meta"),
                    ("AWT.delete", "Delete"),
                    ("AWT.left", "Left"),
                    ("AWT.right", "Right"),
                    ("AWT.up", "Up"),
                    ("AWT.down", "Down"),
                ] {
                    c.extend([
                        LocalGet(0),
                        literal(key, l),
                        Call(equals),
                        If(EMPTY),
                        literal(value, l),
                        Return,
                        End,
                    ]);
                }
                c.push(LocalGet(1));
            }
            Self::Fonts => {
                for name in ["Dialog", "SansSerif", "Serif", "Monospaced", "DialogInput"] {
                    c.push(literal(name, l));
                }
                c.push(ArrayNewFixed {
                    array_type_index: l.classes.load("[Ljava/lang/String;")?,
                    array_size: 5,
                });
            }
            Self::Metrics(component) => {
                nonnull(1, l, c);
                if component && l.browser.is_some() {
                    // Only displayed controls have a browser font. Detached
                    // components and offscreen graphics use server metrics.
                    c.extend([
                        LocalGet(0),
                        Call(virtual_call(Builtin::Desktop(Component), "isShowing", "()Z", l)?),
                        If(EMPTY), LocalGet(1), I32Const(0), I32Const(0), NIL, I32Const(0), NIL,
                        StructNew(l.builtin_instance(Builtin::Desktop(BrowserFontMetrics))),
                        Return, End,
                    ]);
                }
                metrics::new_metrics(1, l, c);
            }
            Self::Bytes => {
                nonnull(1, l, c);
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    I32Const(0),
                    LocalGet(1),
                    cast(l.classes.load("[B")?),
                    ArrayLen,
                    Call(virtual_call(TOOLKIT, "createImage", BYTES, l)?),
                ]);
            }
            Self::Slice => {
                nonnull(1, l, c);
                let (ty, init) =
                    collections::constructor(class, Builtin::ByteArrayInputStream, "([BII)V", l)?;
                c.extend([
                    StructNewDefault(ty),
                    LocalTee(4),
                    LocalGet(1),
                    LocalGet(2),
                    LocalGet(3),
                    Call(init),
                ]);
                wrap(class, 4, 5, l, c)?;
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Producer => {
                nonnull(1, l, c);
                c.extend([F32Const(0.5.into()), LocalGet(1), NIL, StructNew(l.builtin_instance(IMAGE))]);
            }
            Self::Load(cache, file) => {
                nonnull(1, l, c);
                if cache {
                    field(class, 0, 0, c);
                    c.extend([
                        LocalGet(1),
                        Call(virtual_call(
                            MAP,
                            "get",
                            "(Ljava/lang/Object;)Ljava/lang/Object;",
                            l,
                        )?),
                        LocalTee(2),
                        RefIsNull,
                        I32Eqz,
                        If(EMPTY),
                        LocalGet(2),
                        Return,
                        End,
                    ]);
                }
                if file {
                    let (ty, init) =
                        collections::constructor(class, Builtin::File, "(Ljava/lang/String;)V", l)?;
                    c.extend([
                        StructNewDefault(ty),
                        LocalTee(2),
                        LocalGet(1),
                        Call(init),
                        LocalGet(2),
                        Call(virtual_call(Builtin::File, "toURI", "()Ljava/net/URI;", l)?),
                        Call(virtual_call(
                            Builtin::Http(http::Class::Uri),
                            "toURL",
                            "()Ljava/net/URL;",
                            l,
                        )?),
                        LocalSet(2),
                    ]);
                }
                wrap(class, if file { 2 } else { 1 }, 3, l, c)?;
                if cache {
                    c.push(LocalSet(2));
                    field(class, 0, 0, c);
                    c.extend([
                        LocalGet(1),
                        LocalGet(2),
                        Call(virtual_call(
                            MAP,
                            "put",
                            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                            l,
                        )?),
                        Drop,
                        LocalGet(2),
                    ]);
                }
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Check(prepare) => {
                let image = l.classes.load_builtin(IMAGE);
                c.extend([
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(image)),
                    I32Eqz,
                    LocalGet(2),
                    I32Eqz,
                    I32Or,
                    LocalGet(3),
                    I32Eqz,
                    I32Or,
                    If(EMPTY),
                    I32Const(if prepare { 1 } else { 32 }),
                    Return,
                    End,
                ]);
                if prepare {
                    c.extend([
                        LocalGet(1),
                        Call(virtual_call(
                            IMAGE,
                            "decode",
                            renderable::url_image::DECODE,
                            l,
                        )?),
                        RefIsNull,
                        I32Eqz,
                    ]);
                } else {
                    field(image, 1, 1, c);
                    c.extend([RefIsNull, I32Eqz, If(EMPTY), I32Const(39), Return, End]);
                    let source = l.classes.load_builtin(SOURCE);
                    field(image, 0, 1, c);
                    c.extend([
                        LocalTee(5),
                        RefTestNonNull(HeapType::Concrete(source)),
                        If(EMPTY),
                    ]);
                    field(source, 0, 5, c);
                    c.extend([
                        RefIsNull,
                        If(EMPTY),
                        I32Const(192),
                        Return,
                        End,
                        End,
                        I32Const(0),
                    ]);
                    return Ok(vec![PAYLOAD]);
                }
            }
        }
        Ok(vec![])
    }
}
fn wrap<R: Read + Seek>(
    class: u32,
    input: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (vector, init) = collections::constructor(
        class,
        Builtin::Collections(collections::Class::Vector),
        "()V",
        l,
    )?;
    c.extend([
        StructNewDefault(vector),
        LocalTee(tmp),
        Call(init),
        F32Const(0.5.into()),
        LocalGet(input),
        NIL,
        LocalGet(tmp),
        StructNew(l.builtin_instance(SOURCE)),
        NIL,
        StructNew(l.builtin_instance(IMAGE)),
    ]);
    Ok(())
}
