//! AudioClip and Java 25 SoundClip in a runtime with no playback device.
use super::{
    Body, concat,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    filesystem::path,
    link::Linker,
};
use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, MethodRef, PUBLIC, STATIC};
use anyhow::{Context, Result};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Clip,
    AudioClip,
    LegacyClip,
    JavaSoundClip,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        Self::Clip,
        Self::AudioClip,
        Self::LegacyClip,
        Self::JavaSoundClip,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Clip => "javax/sound/SoundClip",
            Self::AudioClip => "java/applet/AudioClip",
            Self::LegacyClip => "sun/applet/AppletAudioClip",
            Self::JavaSoundClip => "com/sun/media/sound/JavaSoundAudioClip",
        }
    }
    pub(super) fn since(self) -> u16 {
        if self == Self::Clip { 25 } else { 8 }
    }
    pub(super) fn access(self) -> u16 {
        if self == Self::AudioClip {
            PUBLIC | ABSTRACT | INTERFACE
        } else {
            PUBLIC | FINAL
        }
    }
    pub(super) fn parent(self) -> Builtin {
        Builtin::Object
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            Self::Clip | Self::AudioClip => vec![],
            Self::LegacyClip => vec![Builtin::SoundClip(Self::AudioClip)],
            Self::JavaSoundClip => vec![
                Builtin::SoundClip(Self::AudioClip),
                Builtin::by_name("javax/sound/midi/MetaEventListener").unwrap(),
                Builtin::by_name("javax/sound/sampled/LineListener").unwrap(),
            ],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        &[]
    }
}
#[derive(Clone, Copy)]
pub(super) enum Method {
    Create,
    Status,
    Playback(Class),
}
impl Method {
    pub(super) fn signatures(k: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        let sound_clip = [
            ("createSoundClip", "(Ljava/io/File;)Ljavax/sound/SoundClip;"),
            ("canPlay", "()Z"),
            ("isPlaying", "()Z"),
        ];
        let playback = [("play", "()V"), ("loop", "()V"), ("stop", "()V")];
        let listeners = [
            ("meta", "(Ljavax/sound/midi/MetaMessage;)V"),
            ("update", "(Ljavax/sound/sampled/LineEvent;)V"),
        ];
        (k == Class::Clip)
            .then_some(sound_clip)
            .into_iter()
            .flatten()
            .chain(playback)
            .chain(
                (k == Class::JavaSoundClip)
                    .then_some(listeners)
                    .into_iter()
                    .flatten(),
            )
    }
    pub(super) fn find(k: Class, n: &str, d: &str) -> Option<Self> {
        Self::signatures(k).find(|&s| s == (n, d))?;
        Some(match n {
            "createSoundClip" => Self::Create,
            "canPlay" | "isPlaying" => Self::Status,
            _ => Self::Playback(k),
        })
    }
    pub(super) fn since(self) -> u16 {
        if let Self::Playback(k) = self {
            k.since()
        } else {
            25
        }
    }
    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Playback(Class::AudioClip)) {
            PUBLIC | ABSTRACT
        } else if matches!(self, Self::Create) {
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
            Self::Playback(_) => {}
        }
        c.push(W::End);
        Ok(Body::new(locals, c))
    }
}
