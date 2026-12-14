//! Headless print service backed by one host-configured IPP destination.
mod api;
mod job;
use super::{
    Body, beans,
    concat::word,
    documents::{cast, field, nonnull, throw, virtual_call as call},
    exceptions::{Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    printattr, printdoc, standard,
};
use crate::{
    java::classfile::{ABSTRACT, MethodRef},
    wasm::archive_runtime::Import,
};
use Builtin::PrintService as B;
use Class::*;
use anyhow::{Context, Result};
pub(super) use api::Class;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
type Code = Vec<W<'static>>;
type Entry = (&'static str, &'static str, u16, &'static [&'static str]);
const E: BlockType = BlockType::Empty;
const NIL: W<'static> = W::RefNull(NULL_REF);
const I: ValType = ValType::I32;
const R: ValType = PAYLOAD;
const TEXT: &str = "()Ljava/lang/String;";
const EVENT: Builtin = Builtin::Beans(beans::Class::EventObject);
const SEND: &str = "(Ljavax/print/PrintService;Ljava/lang/String;Ljava/lang/String;[BI)I";
impl Class {
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            PrintException => Builtin::Exception,
            PrintEvent => EVENT,
            PrintJobEvent | PrintJobAttributeEvent | PrintServiceAttributeEvent => B(PrintEvent),
            _ => Builtin::Object,
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            Service | MultiDocPrintService | StreamPrintService => vec![B(PrintService)],
            Job | MultiDocPrintJob => vec![B(DocPrintJob)],
            PrintJobAdapter => vec![B(PrintJobListener)],
            PrintJobListener | PrintJobAttributeListener | PrintServiceAttributeListener => {
                vec![Builtin::by_name("java/util/EventListener").unwrap()]
            }
            _ => vec![],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Service => &[R],
            Job => &[R, I, R],
            StreamPrintService => &[R, I],
            PrintJobEvent => &[I],
            PrintJobAttributeEvent | PrintServiceAttributeEvent => &[R],
            _ => &[],
        }
    }
}
pub(super) fn method_exceptions(owner: &str, name: &str, d: &str) -> &'static [&'static str] {
    if owner == "javax/print/Doc"
        && matches!(
            name,
            "getPrintData" | "getReaderForText" | "getStreamForBytes"
        )
    {
        return &["java/io/IOException"];
    }
    Class::ALL
        .iter()
        .find(|k| k.name() == owner)
        .and_then(|k| Method::find(*k, name, d))
        .map_or(&[], |m| m.1.3)
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, Entry);
impl Method {
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn signatures(k: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        k.api().iter().map(|e| (e.0, e.1))
    }
    pub(super) fn find(k: Class, n: &str, d: &str) -> Option<Self> {
        Some(Self(k, *k.api().iter().find(|e| e.0 == n && e.1 == d)?))
    }
    pub(super) fn access(self) -> u16 {
        self.1.2
    }
    pub(super) fn emit<T: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<T>,
        mut code: Code,
    ) -> Result<Body> {
        let Self(k, (n, d, flags, _)) = self;
        let mut locals = vec![];
        let c = &mut code;
        match (k, n) {
            _ if flags & ABSTRACT != 0 => c.push(W::Unreachable),
            (PrintServiceLookup, "lookupDefaultPrintService") => default_service(l, c)?,
            (PrintServiceLookup, "lookupPrintServices") => {
                locals.push(R);
                let array = l.classes.load("[Ljavax/print/PrintService;")?;
                default_service(l, c)?;
                c.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(E),
                    W::I32Const(0),
                    W::ArrayNewDefault(array),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(E),
                    W::LocalGet(2),
                    W::LocalGet(0),
                    W::Call(call(
                        B(PrintService),
                        "isDocFlavorSupported",
                        "(Ljavax/print/DocFlavor;)Z",
                        l,
                    )?),
                    W::I32Eqz,
                    W::If(E),
                    W::I32Const(0),
                    W::ArrayNewDefault(array),
                    W::Return,
                    W::End,
                    W::End,
                    W::LocalGet(2),
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 1,
                    },
                ]);
            }
            (PrintServiceLookup, "lookupMultiDocPrintServices")
            | (StreamPrintServiceFactory, "lookupStreamPrintServiceFactories") => {
                let array = l.classes.load(d.split_once(')').unwrap().1)?;
                c.extend([W::I32Const(0), W::ArrayNewDefault(array)]);
            }
            (Service, "send") => {
                c.extend([
                    W::LocalGet(0),
                    W::RefIsNull,
                    W::If(E),
                    W::I32Const(-1),
                    W::Return,
                    W::End,
                ]);
                let string = l.classes.load_builtin(Builtin::String);
                let chars = l.classes.load("[C")?;
                c.extend(standard::text(1, string, chars));
                c.extend(standard::text(2, string, chars));
                c.extend([
                    W::LocalGet(3),
                    cast(l.classes.load("[B")?),
                    W::LocalGet(4),
                    W::Call(l.import(Import::IppSubmit)),
                ]);
            }
            (Service, "getName") => field(class, 0, 0, c),
            (Service, "createPrintJob") => c.extend([
                W::LocalGet(0),
                W::I32Const(0),
                NIL,
                W::StructNew(l.builtin_instance(B(Job))),
            ]),
            (Service, "getSupportedDocFlavors" | "isDocFlavorSupported") => {
                let mut count = 0;
                for kind in [printdoc::Class::ByteArray, printdoc::Class::InputStream] {
                    let ty = Builtin::PrintDoc(kind);
                    let id = l.classes.load_builtin(ty);
                    c.push(W::Call(l.initialize(id)));
                    for &name in super::printdoc::object_constants(kind).unwrap_or(&[]) {
                        if !matches!(
                            name,
                            "AUTOSENSE"
                                | "PDF"
                                | "GIF"
                                | "JPEG"
                                | "PNG"
                                | "POSTSCRIPT"
                                | "PCL"
                                | "TEXT_PLAIN_UTF_8"
                        ) {
                            continue;
                        }
                        c.push(W::GlobalGet(l.object_constant(ty, name).index));
                        count += 1;
                        if n == "isDocFlavorSupported" {
                            c.extend([
                                W::LocalGet(1),
                                W::Call(call(
                                    Builtin::Object,
                                    "equals",
                                    "(Ljava/lang/Object;)Z",
                                    l,
                                )?),
                                W::If(E),
                                W::I32Const(1),
                                W::Return,
                                W::End,
                            ]);
                        }
                    }
                }
                if n == "isDocFlavorSupported" {
                    c.push(W::I32Const(0));
                } else {
                    c.push(W::ArrayNewFixed {
                        array_type_index: l.classes.load("[Ljavax/print/DocFlavor;")?,
                        array_size: count,
                    });
                }
            }
            (Service, "getSupportedAttributeCategories" | "isAttributeCategorySupported") => {
                for kind in [printattr::Class::Copies, printattr::Class::JobName] {
                    let id = l.classes.load_builtin(Builtin::PrintAttr(kind));
                    c.push(W::Call(l.class_mirror(id).1));
                    if n == "isAttributeCategorySupported" {
                        c.extend([
                            W::LocalGet(1),
                            W::RefEq,
                            W::If(E),
                            W::I32Const(1),
                            W::Return,
                            W::End,
                        ]);
                    }
                }
                if n == "isAttributeCategorySupported" {
                    c.push(W::I32Const(0));
                } else {
                    c.push(W::ArrayNewFixed {
                        array_type_index: l.classes.load("[Ljava/lang/Class;")?,
                        array_size: 2,
                    });
                }
            }
            (Service, "isAttributeValueSupported") => {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(call(
                        Builtin::PrintAttr(printattr::Class::Attribute),
                        "getCategory",
                        "()Ljava/lang/Class;",
                        l,
                    )?),
                    W::Call(call(
                        B(PrintService),
                        "isAttributeCategorySupported",
                        "(Ljava/lang/Class;)Z",
                        l,
                    )?),
                ]);
            }
            (Service | Job, "getAttributes") => {
                let ty = Builtin::PrintAttr(if k == Service {
                    printattr::Class::HashPrintServiceAttributeSet
                } else {
                    printattr::Class::HashPrintJobAttributeSet
                });
                let id = l.builtin_instance(ty);
                locals.push(R);
                c.extend([
                    W::StructNewDefault(id),
                    W::LocalTee(1),
                    ctor(class, id, id, ty, "()V", l)?,
                    W::LocalGet(1),
                ]);
            }
            (
                Service,
                "addPrintServiceAttributeListener" | "removePrintServiceAttributeListener",
            ) => {}
            (Service, _) => c.push(NIL),
            (Job, _) => locals = job::emit(class, n, l, c)?,
            (StreamPrintService, "<init>") => set(class, 0, W::LocalGet(1), c),
            (StreamPrintService, "getOutputStream") => field(class, 0, 0, c),
            (StreamPrintService, "dispose") => set(class, 1, W::I32Const(1), c),
            (StreamPrintService, "isDisposed") => field(class, 1, 0, c),
            (PrintException, "<init>") => {
                let id = l.classes.load_builtin(Builtin::Exception);
                c.push(W::LocalGet(0));
                for i in 1..=d.matches(';').count() {
                    c.push(W::LocalGet(i as u32));
                }
                c.push(ctor(
                    class,
                    id,
                    class,
                    Builtin::Exception,
                    &d.replace("java/lang/Exception", "java/lang/Throwable"),
                    l,
                )?);
            }
            (
                PrintJobEvent | PrintEvent | PrintServiceAttributeEvent | PrintJobAttributeEvent,
                "<init>",
            ) => {
                nonnull(1, l, c);
                set(class, 0, W::LocalGet(1), c);
                if k != PrintEvent {
                    set(class, 1, W::LocalGet(2), c);
                }
            }
            (PrintEvent, "toString") => {
                c.extend([W::Call(word("PrintEvent on ", l))]);
                field(class, 0, 0, c);
                c.extend([
                    W::Call(l.object_to_string()?),
                    W::Call(l.concatenate_strings(2)),
                ]);
            }
            (PrintJobEvent | PrintJobAttributeEvent | PrintServiceAttributeEvent, _) => field(
                class,
                if matches!(n, "getPrintJob" | "getPrintService") {
                    0
                } else {
                    1
                },
                0,
                c,
            ),
            (PrintJobAdapter, _) | (_, "<init>") => {}
            _ => unreachable!(),
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn set(class: u32, index: u32, value: W<'static>, c: &mut Code) {
    c.extend([
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}
fn ctor<T: Read + Seek>(
    from: u32,
    owner: u32,
    receiver: u32,
    ty: Builtin,
    d: &str,
    l: &mut Linker<T>,
) -> Result<W<'static>> {
    Ok(W::Call(
        l.construct(
            from,
            &MethodRef {
                class: ty.name().into(),
                name: "<init>".into(),
                descriptor: d.into(),
            },
            owner,
            receiver,
        )?
        .context("print constructor")?,
    ))
}
pub(super) fn default_service<T: Read + Seek>(l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    let id = l.builtin_instance(B(Service));
    let chars = l.classes.load("[C")?;
    let string = l.builtin_instance(Builtin::String);
    let slot = l.printer_service();
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::If(E),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(l.import(Import::IppPrinter)),
        W::GlobalSet(slot),
        W::GlobalGet(slot),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::GlobalGet(slot),
        cast(chars),
        W::StructNew(string),
        W::StructNew(id),
        W::GlobalSet(slot),
        W::End,
        W::End,
        W::GlobalGet(slot),
    ]);
    Ok(())
}
pub(super) fn submit_copies<T: Read + Seek>(l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    let id = l.builtin_instance(B(Service));
    c.push(W::Call(super::instant::static_call(
        id,
        B(Service),
        "send",
        SEND,
        l,
    )?));
    Ok(())
}
