//! Renderable images keep their parameters, transforms and factory callbacks in WasmGC.
mod api;
mod buffered;
mod filter;
mod grabber;
mod memory;
pub(super) mod offscreen;
pub(super) mod observer;
mod operation;
mod parameters;
mod producer;
mod rgb_filter;
pub(super) mod scale;
pub(super) mod url_image;
use super::{
    Body,
    boxing::Primitive,
    collections,
    desktop::Class as Desktop,
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
    sam,
};
use crate::java::classfile::{ABSTRACT, INTERFACE, PROTECTED, PUBLIC, SYNCHRONIZED};
use Builtin::Renderable as B;
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const R: ValType = PAYLOAD;
const I: ValType = ValType::I32;
const V: Builtin = Builtin::Collections(collections::Class::Vector);
const AFFINE: Builtin = Builtin::Desktop(Desktop::AffineTransform);
const RENDERED: Builtin = Builtin::Desktop(Desktop::RenderedImage);
const OBJ: &str = "()Ljava/lang/Object;";
const ELEMENT: &str = "(I)Ljava/lang/Object;";
const ADD: &str = "(Ljava/lang/Object;)V";
const DRAW: &str = "(Ljava/awt/image/renderable/RenderContext;)Ljava/awt/image/RenderedImage;";
const DEFAULT: &str = "()Ljava/awt/image/RenderedImage;";
const EMPTY: BlockType = BlockType::Empty;
use crate::wasm::bytecode::{Code, NIL};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    ContextFactory,
    Parameters,
    Image,
    Operation,
    Producer,
    Context,
    Factory,
    ImageProducer,
    MemorySource,
    Grabber,
    Filter,
    Crop,
    BufferedFilter,
    Replicate,
    Average,
    RgbFilter,
    Filtered,
    Offscreen,
    UrlSource,
    ToolkitImage,
    Consumer,
}
impl Class {
    pub(super) fn instance_fields(self) -> &'static [(u32, u16, &'static str, &'static str)] {
        match self {
            RgbFilter => &[
                (1, PROTECTED, "origmodel", "Ljava/awt/image/ColorModel;"),
                (2, PROTECTED, "newmodel", "Ljava/awt/image/ColorModel;"),
                (3, PROTECTED, "canFilterIndexColorModel", "Z"),
            ],
            Replicate => &[
                (1, PROTECTED, "srcWidth", "I"),
                (2, PROTECTED, "srcHeight", "I"),
                (3, PROTECTED, "destWidth", "I"),
                (4, PROTECTED, "destHeight", "I"),
                (5, PROTECTED, "srcrows", "[I"),
                (6, PROTECTED, "srccols", "[I"),
                (7, PROTECTED, "outpixbuf", "Ljava/lang/Object;"),
            ],
            Filter => &[(0, PROTECTED, "consumer", "Ljava/awt/image/ImageConsumer;")],
            Parameters => &[
                (0, PROTECTED, "sources", "Ljava/util/Vector;"),
                (1, PROTECTED, "parameters", "Ljava/util/Vector;"),
            ],
            _ => &[],
        }
    }
    pub(super) fn is_interface(self) -> bool {
        matches!(
            self,
            ContextFactory | Image | Factory | ImageProducer | Consumer
        )
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        if self == RgbFilter {
            PUBLIC | ABSTRACT
        } else if self.is_interface() {
            PUBLIC | ABSTRACT | INTERFACE
        } else {
            PUBLIC
        }
    }
    pub(super) fn parent(self) -> Builtin {
        if self == Average {
            B(Replicate)
        } else if matches!(self, Crop | RgbFilter | Replicate | BufferedFilter) {
            B(Filter)
        } else if self == ToolkitImage {
            Builtin::Desktop(Desktop::Image)
        } else {
            Builtin::Object
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            ContextFactory => vec![B(Factory)],
            Parameters => vec![Builtin::Cloneable, Builtin::Serializable],
            Operation => vec![B(Image)],
            Grabber => vec![B(Consumer)],
            BufferedFilter => vec![Builtin::Cloneable],
            Filter => vec![B(Consumer), Builtin::Cloneable],
            UrlSource | MemorySource | Offscreen | Filtered => vec![B(ImageProducer)],
            Producer => vec![B(ImageProducer), Builtin::Sam(sam::RUNNABLE)],
            Context => vec![Builtin::Cloneable],
            _ => vec![],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Parameters => &[R, R],
            ToolkitImage => &[R, R, R, I, R, I, I, R],
            MemorySource => memory::FIELDS,
            Grabber => grabber::FIELDS,
            BufferedFilter => &[R, R, R],
            Filter => &[R],
            Replicate => &[I, I, I, I, R, R, R],
            Average => &[I, R, I, I],
            RgbFilter => &[R, R, I],
            Crop => &[I, I, I, I],
            Filtered => &[R, R, R],
            UrlSource => &[R, R, R, I],
            Offscreen | Operation | Producer | Context => &[R, R, R],
            _ => &[],
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str);
impl Method {
    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        api::entries(class).iter().copied()
    }
    pub(super) fn find(class: Class, name: &str, desc: &str) -> Option<Self> {
        Self::signatures(class)
            .find(|&(n, d)| n == name && d == desc)
            .map(|(n, d)| Self(class, n, d))
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        match self.0 {
            owner if owner.is_interface() => PUBLIC | ABSTRACT,
            RgbFilter if self.1 == "<init>" => PROTECTED,
            RgbFilter if self.1 == "filterRGB" => PUBLIC | ABSTRACT,
            Filtered if self.1 != "<init>" => PUBLIC | SYNCHRONIZED,
            Grabber
                if matches!(
                    self.1,
                    "startGrabbing"
                        | "abortGrabbing"
                        | "getStatus"
                        | "status"
                        | "getWidth"
                        | "getHeight"
                        | "getPixels"
                        | "getColorModel"
                        | "imageComplete"
                ) || self.2 == "(J)Z" =>
            {
                PUBLIC | SYNCHRONIZED
            }
            Offscreen if matches!(self.1, "addConsumer" | "removeConsumer" | "isConsumer") => {
                PUBLIC | SYNCHRONIZED
            }
            MemorySource
                if !matches!(
                    self.1,
                    "<init>" | "startProduction" | "requestTopDownLeftRightResend"
                ) && self.2 != "()V" =>
            {
                PUBLIC | SYNCHRONIZED
            }
            Producer if !matches!(self.1, "<init>" | "run" | "requestTopDownLeftRightResend") => {
                PUBLIC | SYNCHRONIZED
            }
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<Rd: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<Rd>,
        mut code: Code,
    ) -> Result<Body> {
        let locals = match self.0 {
            Parameters => parameters::emit(self, class, l, &mut code)?,
            Context => context(self, class, l, &mut code)?,
            Operation => operation::emit(self, class, l, &mut code)?,
            UrlSource | ToolkitImage => url_image::emit(self, class, l, &mut code)?,
            Offscreen => offscreen::emit(self, class, l, &mut code)?,
            Filter | Crop | Filtered => filter::emit(self, class, l, &mut code)?,
            RgbFilter => rgb_filter::emit(self, class, l, &mut code)?,
            Replicate | Average => scale::emit(self, class, l, &mut code)?,
            BufferedFilter => buffered::emit(self, class, l, &mut code)?,
            Grabber => grabber::emit(self, class, l, &mut code)?,
            MemorySource => memory::emit(self, class, l, &mut code)?,
            Producer => producer::emit(self, class, l, &mut code)?,
            _ => {
                code.extend(super::exceptions::throw_new(
                    l.exception(Builtin::AbstractMethodError),
                ));
                vec![]
            }
        };
        code.push(W::End);
        super::desktop::priority::resolve(l, &mut code);
        Ok(Body::new(locals, code))
    }
}
fn set(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
fn assign(class: u32, index: u32, local: u32, c: &mut Code) {
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        set(class, index),
    ])
}
fn call<Rd: Read + Seek>(
    owner: Builtin,
    name: &str,
    desc: &str,
    l: &mut Linker<Rd>,
) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(owner, name, desc, l)?))
}
fn vector<Rd: Read + Seek>(class: u32, temp: u32, l: &mut Linker<Rd>, c: &mut Code) -> Result<()> {
    let (vec, init) = collections::constructor(class, V, "()V", l)?;
    c.extend([W::StructNewDefault(vec), W::LocalTee(temp), W::Call(init)]);
    Ok(())
}
fn next(i: u32, c: &mut Code) {
    c.extend([
        W::LocalGet(i),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(i),
        W::Br(0),
        W::End,
        W::End,
    ])
}

fn context<Rd: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<Rd>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(_, name, desc) = m;
    match name {
        "<init>" | "setTransform" => {
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                call(AFFINE, "clone", OBJ, l)?,
                set(class, 0),
            ]);
            if desc.contains("Shape;") {
                assign(class, 1, 2, c)
            }
            if desc.contains("RenderingHints;") {
                assign(class, 2, desc.matches(';').count() as u32, c)
            }
        }
        "getTransform" => {
            field(class, 0, 0, c);
            c.push(call(AFFINE, "clone", OBJ, l)?)
        }
        "getAreaOfInterest" => field(class, 1, 0, c),
        "getRenderingHints" => field(class, 2, 0, c),
        "setAreaOfInterest" => assign(class, 1, 1, c),
        "setRenderingHints" => assign(class, 2, 1, c),
        "clone" => {
            let (ctx, init) = collections::constructor(
                class,
                B(Context),
                "(Ljava/awt/geom/AffineTransform;Ljava/awt/Shape;Ljava/awt/RenderingHints;)V",
                l,
            )?;
            c.extend([W::StructNewDefault(ctx), W::LocalTee(1)]);
            for slot in 0..3 {
                field(class, slot, 0, c)
            }
            c.extend([W::Call(init), W::LocalGet(1)]);
            return Ok(vec![R]);
        }
        "preConcatenateTransform" | "concatenateTransform" => {
            let delegated = if name.starts_with("pre") {
                "preConcetenateTransform"
            } else {
                "concetenateTransform"
            };
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                call(B(Context), delegated, desc, l)?,
            ]);
        }
        "preConcetenateTransform" | "concetenateTransform" => {
            let op = if name.starts_with("pre") {
                "preConcatenate"
            } else {
                "concatenate"
            };
            nonnull(1, l, c);
            field(class, 0, 0, c);
            c.extend([W::LocalGet(1), call(AFFINE, op, desc, l)?])
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
