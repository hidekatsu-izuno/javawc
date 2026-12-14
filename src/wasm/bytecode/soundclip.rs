//! Java 25 SoundClip in a runtime with no playback device.
use super::{
    Body, concat,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    filesystem::path,
    link::Linker,
};
use crate::java::classfile::{FINAL, MethodRef, PUBLIC, STATIC};
use anyhow::{Context, Result};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Clip,
}
impl Class {
    pub(super) const ALL: &[Self] = &[Self::Clip];
    pub(super) fn name(self) -> &'static str {
        "javax/sound/SoundClip"
    }
    pub(super) fn since(self) -> u16 {
        25
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC | FINAL
    }
    pub(super) fn parent(self) -> Builtin {
        Builtin::Object
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        vec![]
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        &[]
    }
}
#[derive(Clone, Copy)]
pub(super) enum Method {
    Create,
    Status,
    Playback,
}
impl Method {
    pub(super) fn signatures(_: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        [
            ("createSoundClip", "(Ljava/io/File;)Ljavax/sound/SoundClip;"),
            ("canPlay", "()Z"),
            ("isPlaying", "()Z"),
            ("play", "()V"),
            ("loop", "()V"),
            ("stop", "()V"),
        ]
        .into_iter()
    }
    pub(super) fn find(k: Class, n: &str, d: &str) -> Option<Self> {
        Self::signatures(k).find(|&s| s == (n, d))?;
        Some(match n {
            "createSoundClip" => Self::Create,
            "canPlay" | "isPlaying" => Self::Status,
            _ => Self::Playback,
        })
    }
    pub(super) fn since(self) -> u16 {
        25
    }
    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Create) {
            PUBLIC | STATIC
        } else {
            PUBLIC
        }
    }
    pub(super) fn emit<T: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<T>,
        mut c: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = vec![];
        match self {
            Self::Create => {
                // Opening the file must still surface access and file errors, even
                // when no line is available to decode or play its contents.
                let stream = Builtin::NioPath(path::Class::FileInput);
                let id = l.builtin_instance(stream);
                let init = MethodRef {
                    class: stream.name().into(),
                    name: "<init>".into(),
                    descriptor: "(Ljava/io/File;)V".into(),
                };
                let open = l
                    .construct(class, &init, id, id)?
                    .context("FileInputStream(File)")?;
                let close = virtual_call(stream, "close", "()V", l)?;
                c.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::NullPointerException),
                    W::Call(concat::word("file must not be null", l)),
                    &mut c,
                );
                c.extend([
                    W::End,
                    W::StructNewDefault(id),
                    W::LocalTee(1),
                    W::LocalGet(0),
                    W::Call(open),
                    W::LocalGet(1),
                    W::Call(close),
                    W::StructNewDefault(l.builtin_instance(Builtin::SoundClip(Class::Clip))),
                ]);
                locals.push(PAYLOAD);
            }
            Self::Status => c.push(W::I32Const(0)),
            Self::Playback => {}
        }
        c.push(W::End);
        Ok(Body::new(locals, c))
    }
}
