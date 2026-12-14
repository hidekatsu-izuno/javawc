//! Preferences backed by a pair of per-runtime WasmGC trees.
mod events;
mod tree;
mod values;

use super::{
    Body, Value, base64, beans,
    boxing::Primitive,
    classes::OBJECT,
    collections::Class as Collection,
    concat::word,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
};
use crate::java::classfile::{ABSTRACT, INTERFACE, MethodRef, PROTECTED, PUBLIC, STATIC};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Preferences,
    MemoryPreferences,
    PreferencesFactory,
    NodeChangeEvent,
    PreferenceChangeEvent,
    NodeChangeListener,
    PreferenceChangeListener,
    BackingStoreException,
    InvalidPreferencesFormatException,
}
use Class::*;

const PREFS: Builtin = Builtin::Prefs(Preferences);
const MEMORY: Builtin = Builtin::Prefs(MemoryPreferences);
const MAP: Builtin = Builtin::Collections(Collection::TreeMap);
const LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const NAME: u32 = 0;
const PATH: u32 = 1;
const PARENT: u32 = 2;
const USER: u32 = 3;
const REMOVED: u32 = 4;
const VALUES: u32 = 5;
const CHILDREN: u32 = 6;
const NODE_LISTENERS: u32 = 7;
const VALUE_LISTENERS: u32 = 8;
const ROOT: &str = "()Ljava/util/prefs/Preferences;";
const PACKAGE: &str = "(Ljava/lang/Class;)Ljava/util/prefs/Preferences;";
const NODE: &str = "(Ljava/lang/String;)Ljava/util/prefs/Preferences;";
const KEYS: &str = "()[Ljava/lang/String;";
const STR: &str = "()Ljava/lang/String;";
const PUT: &str = "(Ljava/lang/String;Ljava/lang/String;)V";
const GET: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
const REMOVE: &str = "(Ljava/lang/String;)V";
const QUERY: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const INSERT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

impl Class {
    pub const ALL: &[Self] = &[
        Preferences,
        MemoryPreferences,
        PreferencesFactory,
        NodeChangeEvent,
        PreferenceChangeEvent,
        NodeChangeListener,
        PreferenceChangeListener,
        BackingStoreException,
        InvalidPreferencesFormatException,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Preferences => "java/util/prefs/Preferences",
            MemoryPreferences => "javawc/internal/MemoryPreferences",
            PreferencesFactory => "java/util/prefs/PreferencesFactory",
            NodeChangeEvent => "java/util/prefs/NodeChangeEvent",
            PreferenceChangeEvent => "java/util/prefs/PreferenceChangeEvent",
            NodeChangeListener => "java/util/prefs/NodeChangeListener",
            PreferenceChangeListener => "java/util/prefs/PreferenceChangeListener",
            BackingStoreException => "java/util/prefs/BackingStoreException",
            InvalidPreferencesFormatException => {
                "java/util/prefs/InvalidPreferencesFormatException"
            }
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Preferences => PUBLIC | ABSTRACT,
            PreferencesFactory | NodeChangeListener | PreferenceChangeListener => {
                PUBLIC | ABSTRACT | INTERFACE
            }
            MemoryPreferences => 0,
            _ => PUBLIC,
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            MemoryPreferences => PREFS,
            NodeChangeEvent | PreferenceChangeEvent => Builtin::Beans(beans::Class::EventObject),
            BackingStoreException | InvalidPreferencesFormatException => Builtin::Exception,
            _ => Builtin::Object,
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        match self {
            NodeChangeListener | PreferenceChangeListener => {
                &[Builtin::Beans(beans::Class::EventListener)]
            }
            _ => &[],
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            MemoryPreferences => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
            ],
            NodeChangeEvent => &[PAYLOAD],
            PreferenceChangeEvent => &[PAYLOAD; 2],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    Init,
    Exception(&'static str),
    Root(bool),
    Package(bool),
    Field(u32),
    Text,
    Node(bool),
    RemoveNode,
    Keys(u32),
    Sync,
    Flush,
    Put,
    Get,
    Remove,
    Clear,
    Typed(bool, Option<Primitive>),
    Notify(bool),
    EventInit(bool),
    EventField(u32),
    Listener { node: bool, add: bool },
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (MemoryPreferences, "notifyChild", "(Ljava/util/prefs/Preferences;Z)V") => Self::Notify(true),
        (MemoryPreferences, "notifyValue", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::Notify(false),
        (Preferences, "<init>", "()V") => Self::Init,
        (Preferences, "userRoot" | "systemRoot", ROOT) => Self::Root(name == "userRoot"),
        (Preferences, "userNodeForPackage" | "systemNodeForPackage", PACKAGE) =>
            Self::Package(name == "userNodeForPackage"),
        (PreferencesFactory, "userRoot" | "systemRoot", ROOT) => Self::Abstract,
        (BackingStoreException | InvalidPreferencesFormatException, "<init>", REMOVE) => Self::Exception(REMOVE),
        (BackingStoreException | InvalidPreferencesFormatException, "<init>", "(Ljava/lang/Throwable;)V") =>
            Self::Exception("(Ljava/lang/Throwable;)V"),
        (InvalidPreferencesFormatException, "<init>", "(Ljava/lang/String;Ljava/lang/Throwable;)V") =>
            Self::Exception("(Ljava/lang/String;Ljava/lang/Throwable;)V"),
        (NodeChangeListener, "childAdded" | "childRemoved", "(Ljava/util/prefs/NodeChangeEvent;)V") =>
            Self::Abstract,
        (PreferenceChangeListener, "preferenceChange", "(Ljava/util/prefs/PreferenceChangeEvent;)V") =>
            Self::Abstract,
        (NodeChangeEvent, "<init>", "(Ljava/util/prefs/Preferences;Ljava/util/prefs/Preferences;)V") =>
            Self::EventInit(true),
        (PreferenceChangeEvent, "<init>", "(Ljava/util/prefs/Preferences;Ljava/lang/String;Ljava/lang/String;)V") =>
            Self::EventInit(false),
        (NodeChangeEvent, "getParent", ROOT) => Self::EventField(0),
        (NodeChangeEvent, "getChild", ROOT) => Self::EventField(1),
        (PreferenceChangeEvent, "getNode", ROOT) => Self::EventField(0),
        (PreferenceChangeEvent, "getKey", STR) => Self::EventField(1),
        (PreferenceChangeEvent, "getNewValue", STR) => Self::EventField(2),
        (Preferences | MemoryPreferences, "name", STR) => Self::Field(NAME),
        (Preferences | MemoryPreferences, "absolutePath", STR) => Self::Field(PATH),
        (Preferences | MemoryPreferences, "isUserNode", "()Z") => Self::Field(USER),
        (Preferences | MemoryPreferences, "parent", ROOT) => Self::Field(PARENT),
        (Preferences | MemoryPreferences, "node", NODE) => Self::Node(true),
        (Preferences | MemoryPreferences, "nodeExists", "(Ljava/lang/String;)Z") => Self::Node(false),
        (Preferences | MemoryPreferences, "removeNode", "()V") => Self::RemoveNode,
        (Preferences | MemoryPreferences, "keys", KEYS) => Self::Keys(VALUES),
        (Preferences | MemoryPreferences, "childrenNames", KEYS) => Self::Keys(CHILDREN),
        (Preferences | MemoryPreferences, "toString", STR) => Self::Text,
        (Preferences | MemoryPreferences, "sync", "()V") => Self::Sync,
        (Preferences | MemoryPreferences, "flush", "()V") => Self::Flush,
        (Preferences | MemoryPreferences, "put", PUT) => Self::Put,
        (Preferences | MemoryPreferences, "get", GET) => Self::Get,
        (Preferences | MemoryPreferences, "remove", REMOVE) => Self::Remove,
        (Preferences | MemoryPreferences, "clear", "()V") => Self::Clear,
        (Preferences | MemoryPreferences, "addNodeChangeListener" | "removeNodeChangeListener", "(Ljava/util/prefs/NodeChangeListener;)V") =>
            Self::Listener { node: true, add: name.starts_with("add") },
        (Preferences | MemoryPreferences, "addPreferenceChangeListener" | "removePreferenceChangeListener", "(Ljava/util/prefs/PreferenceChangeListener;)V") =>
            Self::Listener { node: false, add: name.starts_with("add") },
        (Preferences | MemoryPreferences, "putInt", "(Ljava/lang/String;I)V") =>
            Self::Typed(true, Some(Primitive::Int)),
        (Preferences | MemoryPreferences, "getInt", "(Ljava/lang/String;I)I") =>
            Self::Typed(false, Some(Primitive::Int)),
        (Preferences | MemoryPreferences, "putLong", "(Ljava/lang/String;J)V") =>
            Self::Typed(true, Some(Primitive::Long)),
        (Preferences | MemoryPreferences, "getLong", "(Ljava/lang/String;J)J") =>
            Self::Typed(false, Some(Primitive::Long)),
        (Preferences | MemoryPreferences, "putBoolean", "(Ljava/lang/String;Z)V") =>
            Self::Typed(true, Some(Primitive::Boolean)),
        (Preferences | MemoryPreferences, "getBoolean", "(Ljava/lang/String;Z)Z") =>
            Self::Typed(false, Some(Primitive::Boolean)),
        (Preferences | MemoryPreferences, "putFloat", "(Ljava/lang/String;F)V") =>
            Self::Typed(true, Some(Primitive::Float)),
        (Preferences | MemoryPreferences, "getFloat", "(Ljava/lang/String;F)F") =>
            Self::Typed(false, Some(Primitive::Float)),
        (Preferences | MemoryPreferences, "putDouble", "(Ljava/lang/String;D)V") =>
            Self::Typed(true, Some(Primitive::Double)),
        (Preferences | MemoryPreferences, "getDouble", "(Ljava/lang/String;D)D") =>
            Self::Typed(false, Some(Primitive::Double)),
        (Preferences | MemoryPreferences, "putByteArray", "(Ljava/lang/String;[B)V") => Self::Typed(true, None),
        (Preferences | MemoryPreferences, "getByteArray", "(Ljava/lang/String;[B)[B") => Self::Typed(false, None),
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        let m = Self::operation(class, name, descriptor)?;
        Some(
            if class == Preferences && !matches!(m, Self::Root(_) | Self::Package(_) | Self::Init) {
                Self::Abstract
            } else {
                m
            },
        )
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Root(_) | Self::Package(_) => PUBLIC | STATIC,
            Self::Notify(_) => 0,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Init => PROTECTED,
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::Init | Self::Flush => vec![],
            Self::Exception(desc) => {
                let parent = linker.classes.load_builtin(Builtin::Exception);
                let ctor = linker
                    .construct(class, &reference(Builtin::Exception, desc), parent, class)?
                    .expect("exception constructor");
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if desc.starts_with("(Ljava/lang/String;L") {
                    code.push(W::LocalGet(2));
                }
                code.push(W::Call(ctor));
                vec![]
            }
            Self::Notify(_) | Self::EventInit(_) | Self::EventField(_) | Self::Listener { .. } => {
                events::emit(self, class, linker, &mut code)?
            }
            Self::Put | Self::Get | Self::Remove | Self::Clear | Self::Typed(..) => {
                values::emit(self, class, linker, &mut code)?
            }
            _ => tree::emit(self, class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn reference(owner: Builtin, descriptor: &str) -> MethodRef {
    MethodRef {
        class: owner.name().into(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    }
}

fn check_live<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    field(class, REMOVED, 0, code);
    reject_if(Builtin::IllegalStateException, linker, code);
}

fn reject_if<R: Read + Seek>(error: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(error, linker, code);
    code.push(W::End);
}
