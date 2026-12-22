//! The platform image handlers choose between a producer and an AWT Image
//! in caller-specified order. Neither choice reads the image at lookup time.
use super::*;
use crate::wasm::bytecode::{
    desktop,
    renderable::{self, url_image},
};

pub(super) fn image<R: Read + Seek>(
    class: u32,
    typed: bool,
    mime: u32,
    index: u32,
    scratch: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let eq = virtual_call(
        Builtin::String,
        if l.classes.target_release() == 8 {
            "equalsIgnoreCase"
        } else {
            "equals"
        },
        if l.classes.target_release() == 8 {
            "(Ljava/lang/String;)Z"
        } else {
            "(Ljava/lang/Object;)Z"
        },
        l,
    )?;
    c.extend([W::Block(BlockType::Empty), W::Block(BlockType::Empty)]);
    for kind in [
        "image/png",
        "image/jpeg",
        "image/gif",
        "image/x-xbitmap",
        "image/x-xpixmap",
    ] {
        c.extend([
            W::Call(concat::word(kind, l)),
            W::LocalGet(mime),
            W::Call(eq),
            W::BrIf(0),
        ]);
    }
    c.extend([W::Br(1), W::End]);
    if typed {
        let array = l.classes.load("[Ljava/lang/Class;")?;
        let accepts = virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            l,
        )?;
        nonnull(1, l, c);
        c.extend([
            W::I32Const(0),
            W::LocalSet(index),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(index),
            W::LocalGet(1),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(1),
            cast(array),
            W::LocalGet(index),
            W::ArrayGet(array),
            W::LocalSet(scratch),
        ]);
        nonnull(scratch, l, c);
        let producer = Builtin::Renderable(renderable::Class::UrlSource);
        let image = Builtin::Desktop(desktop::Class::Image);
        for target in [producer, image] {
            let ty = l.classes.load_builtin(target);
            c.extend([
                W::LocalGet(scratch),
                W::Call(l.class_mirror(ty).1),
                W::Call(accepts),
                W::If(BlockType::Empty),
            ]);
            if target == image {
                // Image.accelerationPriority precedes the producer and pixel cache.
                c.push(W::F32Const(0.5.into()));
            }
            url_image::source(class, scratch, l, c)?;
            if target == image {
                c.push(crate::wasm::bytecode::NIL);
                c.push(W::StructNew(l.builtin_instance(Builtin::Renderable(
                    renderable::Class::ToolkitImage,
                ))));
            }
            c.extend([W::Return, W::End]);
        }
        c.extend([
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(index),
            W::Br(0),
            W::End,
            W::End,
            W::RefNull(NULL_REF),
        ]);
    } else {
        url_image::source(class, scratch, l, c)?;
    }
    c.extend([W::Return, W::End]);
    Ok(())
}

// Leave the fallback branch open so both paths share the typed content filter.
pub(super) fn audio<R: Read + Seek>(
    mime: u32,
    scratch: u32,
    stream: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::soundclip::Class;
    let legacy = l.classes.target_release() == 8;
    let eq = if legacy {
        virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            l,
        )?
    } else {
        virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?
    };
    let clip = if legacy {
        Class::LegacyClip
    } else {
        Class::JavaSoundClip
    };
    c.push(W::I32Const(0));
    for kind in [
        "audio/basic",
        "audio/wav",
        "audio/x-wav",
        "audio/aiff",
        "audio/x-aiff",
    ] {
        c.extend([
            W::Call(concat::word(kind, l)),
            W::LocalGet(mime),
            W::Call(eq),
            W::I32Or,
        ]);
    }
    c.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Block(BlockType::Empty),
    ]);
    // Like the JDK handler, tolerate initialization failures after the
    // connection's first open. With no playback device, only probe the
    // initial buffered bytes and leave the caller's stream open.
    exceptions::open_catch(c);
    c.extend([W::LocalGet(0), W::Call(stream), W::LocalSet(scratch)]);
    nonnull(scratch, l, c);
    c.extend([
        W::LocalGet(scratch),
        W::I32Const(1024),
        W::ArrayNewDefault(l.classes.load("[B")?),
        W::I32Const(0),
        W::I32Const(1024),
        W::Call(virtual_call(Builtin::InputStream, "read", "([BII)I", l)?),
        W::Drop,
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(scratch),
        W::RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Exception))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(scratch),
        W::Throw(TAG),
        W::End,
        W::End,
        W::StructNewDefault(l.builtin_instance(Builtin::SoundClip(clip))),
        W::Else,
    ]);
    Ok(())
}
