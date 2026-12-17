//! Inert applet surface for headless applications. Never create a UI peer.
use super::*;
use crate::java::classfile::FINAL;
use crate::wasm::bytecode::{instant::static_call, link::NULL_REF, soundclip};
use wasm_encoder::BlockType;

const URL: &str = "()Ljava/net/URL;";
const PARAM: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const CONTEXT: &str = "()Ljava/applet/AppletContext;";
const AUDIO: &str = "(Ljava/net/URL;)Ljava/applet/AudioClip;";
const IMAGE: &str = "(Ljava/net/URL;)Ljava/awt/Image;";
const ACTIVE: &str = "()Z";
pub(super) const INITIALIZE: &str = "(Ljava/applet/Applet;Ljava/beans/beancontext/BeanContext;)V";
pub(super) const ACTIVATE: &str = "(Ljava/applet/Applet;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Constructor,
    Empty,
    Null,
    SetStub,
    Stub(&'static str, &'static str),
    Root,
    Locale,
    Clip,
    Status,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (AppletInitializer, "initialize", INITIALIZE) => Self::Abstract,
        (AppletInitializer, "activate", ACTIVATE) => Self::Abstract,
        (AppletStub, "isActive", ACTIVE) => Self::Abstract,
        (AppletStub, "getDocumentBase" | "getCodeBase", URL) => Self::Abstract,
        (AppletStub, "getParameter", PARAM) => Self::Abstract,
        (AppletStub, "getAppletContext", CONTEXT) => Self::Abstract,
        (AppletStub, "appletResize", "(II)V") => Self::Abstract,
        (AppletContext, "getAudioClip", AUDIO) => Self::Abstract,
        (AppletContext, "getImage", IMAGE) => Self::Abstract,
        (AppletContext, "getApplet", "(Ljava/lang/String;)Ljava/applet/Applet;") => Self::Abstract,
        (AppletContext, "getApplets", GET_ENUMERATION) => Self::Abstract,
        (AppletContext, "showDocument", "(Ljava/net/URL;)V" | "(Ljava/net/URL;Ljava/lang/String;)V") => Self::Abstract,
        (AppletContext, "showStatus", SET_STRING) => Self::Abstract,
        (AppletContext, "setStream", "(Ljava/lang/String;Ljava/io/InputStream;)V") => Self::Abstract,
        (AppletContext, "getStream", "(Ljava/lang/String;)Ljava/io/InputStream;") => Self::Abstract,
        (AppletContext, "getStreamKeys", "()Ljava/util/Iterator;") => Self::Abstract,
        (Applet, "<init>", "()V") => Self::Constructor,
        (Applet, "init" | "start" | "stop" | "destroy", "()V") => Self::Empty,
        (Applet, "setStub", "(Ljava/applet/AppletStub;)V") => Self::SetStub,
        (Applet, "isActive", ACTIVE) => Self::Stub("isActive", ACTIVE),
        (Applet, "getDocumentBase", URL) => Self::Stub("getDocumentBase", URL),
        (Applet, "getCodeBase", URL) => Self::Stub("getCodeBase", URL),
        (Applet, "getParameter", PARAM) => Self::Stub("getParameter", PARAM),
        (Applet, "getAppletContext", CONTEXT) => Self::Stub("getAppletContext", CONTEXT),
        (Applet, "resize", "(II)V" | "(Ljava/awt/Dimension;)V") => Self::Empty,
        (Applet, "isValidateRoot", ACTIVE) => Self::Root,
        (Applet, "showStatus", SET_STRING) => Self::Status,
        (Applet, "getImage", IMAGE | "(Ljava/net/URL;Ljava/lang/String;)Ljava/awt/Image;") => Self::Null,
        (Applet, "newAudioClip", AUDIO) => Self::Clip,
        (Applet, "getAudioClip", AUDIO | "(Ljava/net/URL;Ljava/lang/String;)Ljava/applet/AudioClip;") => Self::Null,
        (Applet, "play", "(Ljava/net/URL;)V" | "(Ljava/net/URL;Ljava/lang/String;)V") => Self::Empty,
        (Applet, "getAppletInfo", GET_STRING) => Self::Null,
        (Applet, "getLocale", "()Ljava/util/Locale;") => Self::Locale,
        (Applet, "getParameterInfo", "()[[Ljava/lang/String;") => Self::Null,
        (Applet, "getAccessibleContext", "()Ljavax/accessibility/AccessibleContext;") => Self::Null,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::SetStub => PUBLIC | FINAL,
            Self::Clip => PUBLIC | STATIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let nil = W::RefNull(NULL_REF);
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Constructor => {
                use crate::wasm::bytecode::{desktop::Class as Awt, exceptions};
                c.extend([
                    W::Call(static_call(
                        class,
                        Builtin::Desktop(Awt::GraphicsEnvironment),
                        "isHeadless",
                        "()Z",
                        l,
                    )?),
                    W::If(BlockType::Empty),
                ]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::Desktop(Awt::HeadlessException)),
                ));
                c.push(W::End);
            }
            Self::Empty => {}
            Self::Null => c.push(nil),
            Self::SetStub => c.extend(set(class, 0, W::LocalGet(1))),
            Self::Root => c.push(W::I32Const(1)),
            Self::Clip => c.push(W::StructNewDefault(
                l.builtin_instance(Builtin::SoundClip(soundclip::Class::JavaSoundClip)),
            )),
            Self::Locale => c.push(W::Call(static_call(
                class,
                LOCALE,
                "getDefault",
                "()Ljava/util/Locale;",
                l,
            )?)),
            Self::Stub(name, desc) => {
                c.extend(get(class, 0, 0));
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    if desc == ACTIVE { W::I32Const(0) } else { nil },
                    W::Return,
                    W::End,
                ]);
                c.extend(get(class, 0, 0));
                if desc == PARAM {
                    c.push(W::LocalGet(1));
                }
                c.push(W::Call(virtual_call(
                    Builtin::Beans(AppletStub),
                    name,
                    desc,
                    l,
                )?));
            }
            Self::Status => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::Beans(Applet),
                        "getAppletContext",
                        CONTEXT,
                        l,
                    )?),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Beans(AppletContext),
                        "showStatus",
                        SET_STRING,
                        l,
                    )?),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}
