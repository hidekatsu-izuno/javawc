//! Headless AWT printing. Page geometry uses points (1/72 inch).
mod api;
mod jobs;
mod pages;
use super::{
    Body, collections, concat,
    desktop::Class as D,
    documents::{self, cast, field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
    printservice,
};
use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, MethodRef, PUBLIC, STATIC};
use Builtin::AwtPrint as B;
use Class::*;
use anyhow::Result;
pub(super) use api::method_exceptions;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
type Code = Vec<W<'static>>;
const R: ValType = PAYLOAD;
const I: ValType = ValType::I32;
const F: ValType = ValType::F64;
const E: BlockType = BlockType::Empty;
const NIL: W<'static> = W::RefNull(NULL_REF);
const PRINT: &str = "(Ljava/awt/Graphics;Ljava/awt/print/PageFormat;I)I";
const CLONE: &str = "()Ljava/lang/Object;";
const DEFAULT_PAGE: &str = "()Ljava/awt/print/PageFormat;";
const HEADLESS: Builtin = Builtin::Desktop(D::HeadlessException);
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    PrinterJob,
    RasterJob,
    PrinterGraphics,
    PrinterSurface,
    Printable,
    Pageable,
    Book,
    Paper,
    PageFormat,
    PrinterException,
    PrinterAbortException,
    PrinterIOException,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        PrinterJob,
        RasterJob,
        PrinterGraphics,
        PrinterSurface,
        Printable,
        Pageable,
        Book,
        Paper,
        PageFormat,
        PrinterException,
        PrinterAbortException,
        PrinterIOException,
    ];
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn name(self) -> &'static str {
        match self {
            PrinterJob => "java/awt/print/PrinterJob",
            RasterJob => "javawc/internal/RasterPrinterJob",
            PrinterGraphics => "java/awt/print/PrinterGraphics",
            PrinterSurface => "javawc/internal/PrinterGraphics",
            Printable => "java/awt/print/Printable",
            Pageable => "java/awt/print/Pageable",
            Book => "java/awt/print/Book",
            Paper => "java/awt/print/Paper",
            PageFormat => "java/awt/print/PageFormat",
            PrinterException => "java/awt/print/PrinterException",
            PrinterAbortException => "java/awt/print/PrinterAbortException",
            PrinterIOException => "java/awt/print/PrinterIOException",
        }
    }
    pub(super) fn access(self) -> u16 {
        match self {
            PrinterGraphics | Printable | Pageable => PUBLIC | ABSTRACT | INTERFACE,
            PrinterJob => PUBLIC | ABSTRACT,
            RasterJob | PrinterSurface => FINAL,
            _ => PUBLIC,
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            RasterJob => B(PrinterJob),
            PrinterSurface => Builtin::Desktop(D::SunGraphics2D),
            PrinterException => Builtin::Exception,
            PrinterAbortException | PrinterIOException => B(PrinterException),
            _ => Builtin::Object,
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            PrinterSurface => vec![B(PrinterGraphics)],
            Paper | PageFormat => vec![Builtin::Cloneable],
            Book => vec![B(Pageable)],
            _ => vec![],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Paper => &[F; 6],
            PageFormat => &[R, I],
            Book | PrinterIOException | PrinterSurface => &[R],
            RasterJob => jobs::FIELDS,
            _ => &[],
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str, u16);
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        api::entries(owner)
            .iter()
            .filter(move |&&(n, _, flags, _)| {
                owner != RasterJob || (flags & STATIC == 0 && n != "<init>")
            })
            .map(|&(n, d, _, _)| (n, d))
    }
    pub(super) fn find(owner: Class, n: &str, d: &str) -> Option<Self> {
        let &(name, desc, flags, _) = api::entries(owner)
            .iter()
            .find(|&&(a, b, _, _)| (a, b) == (n, d))?;
        if owner == RasterJob && (flags & STATIC != 0 || name == "<init>") {
            return None;
        }
        Some(Self(
            owner,
            name,
            desc,
            if owner == RasterJob { PUBLIC } else { flags },
        ))
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        self.3
    }
    pub(super) fn emit<T: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<T>,
        mut code: Code,
    ) -> Result<Body> {
        let Self(owner, n, d, flags) = self;
        let c = &mut code;
        let mut locals = vec![];
        match owner {
            _ if flags & ABSTRACT != 0 => throw(Builtin::AbstractMethodError, l, c),
            Paper | PageFormat | Book => locals = pages::emit(self, class, l, c)?,
            PrinterJob | RasterJob => locals = jobs::emit(self, class, l, c)?,
            PrinterSurface => {
                let job = D::SunGraphics2D.fields().len() as u32;
                if n == "create" {
                    // Child graphics retain the job while drawing into the same page.
                    for slot in 0..=job {
                        field(class, slot, 0, c);
                    }
                    c.push(W::StructNew(class));
                } else {
                    field(class, job, 0, c);
                }
            }
            PrinterException | PrinterAbortException | PrinterIOException => {
                let slot = exceptions::THROWABLE_FIELDS.len() as u32;
                if n == "<init>" {
                    let parent = owner.parent();
                    let ancestor = l.classes.load_builtin(parent);
                    let sig = if owner == PrinterIOException {
                        "()V"
                    } else {
                        d
                    };
                    let init = l
                        .construct(
                            class,
                            &MethodRef {
                                class: parent.name().into(),
                                name: n.into(),
                                descriptor: sig.into(),
                            },
                            ancestor,
                            class,
                        )?
                        .expect("PrinterException parent");
                    c.push(W::LocalGet(0));
                    if sig != "()V" {
                        c.push(W::LocalGet(1))
                    }
                    c.push(W::Call(init));
                    if owner == PrinterIOException {
                        c.extend([
                            W::LocalGet(0),
                            NIL,
                            call(
                                Builtin::Throwable,
                                "initCause",
                                "(Ljava/lang/Throwable;)Ljava/lang/Throwable;",
                                l,
                            )?,
                            W::Drop,
                        ]);
                        set(class, slot, W::LocalGet(1), c);
                    }
                } else {
                    field(class, slot, 0, c)
                }
            }
            _ => unreachable!(),
        }
        c.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn call<T: Read + Seek>(ty: Builtin, n: &str, d: &str, l: &mut Linker<T>) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(ty, n, d, l)?))
}
fn set(class: u32, i: u32, v: W<'static>, c: &mut Code) {
    c.extend([W::LocalGet(0), cast(class), v, write(class, i)])
}
fn write(class: u32, i: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: i,
    }
}
fn double(v: f64) -> W<'static> {
    W::F64Const(v.into())
}
