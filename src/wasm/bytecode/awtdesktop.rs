//! Headless java.awt.desktop stubs. Listeners stay abstract so application
//! callbacks and lambdas can run without a desktop backend.
use super::{Body, Code, beans, documents::throw, exceptions::Builtin, link::Linker};
use crate::java::classfile::{ABSTRACT, ENUM, FINAL, INTERFACE, PUBLIC, STATIC};
use Builtin::AwtDesktop as B;
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::ValType;
type Entry = (&'static str, &'static str);
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    AboutEvent,
    AboutHandler,
    AppEvent,
    AppForegroundEvent,
    AppForegroundListener,
    AppHiddenEvent,
    AppHiddenListener,
    AppReopenedEvent,
    AppReopenedListener,
    FilesEvent,
    OpenFilesEvent,
    OpenFilesHandler,
    OpenURIEvent,
    OpenURIHandler,
    PreferencesEvent,
    PreferencesHandler,
    PrintFilesEvent,
    PrintFilesHandler,
    QuitEvent,
    QuitHandler,
    QuitResponse,
    QuitStrategy,
    ScreenSleepEvent,
    ScreenSleepListener,
    SystemEventListener,
    SystemSleepEvent,
    SystemSleepListener,
    Reason,
    UserSessionEvent,
    UserSessionListener,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        AboutEvent,
        AboutHandler,
        AppEvent,
        AppForegroundEvent,
        AppForegroundListener,
        AppHiddenEvent,
        AppHiddenListener,
        AppReopenedEvent,
        AppReopenedListener,
        FilesEvent,
        OpenFilesEvent,
        OpenFilesHandler,
        OpenURIEvent,
        OpenURIHandler,
        PreferencesEvent,
        PreferencesHandler,
        PrintFilesEvent,
        PrintFilesHandler,
        QuitEvent,
        QuitHandler,
        QuitResponse,
        QuitStrategy,
        ScreenSleepEvent,
        ScreenSleepListener,
        SystemEventListener,
        SystemSleepEvent,
        SystemSleepListener,
        Reason,
        UserSessionEvent,
        UserSessionListener,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            AboutEvent => "java/awt/desktop/AboutEvent",
            AboutHandler => "java/awt/desktop/AboutHandler",
            AppEvent => "java/awt/desktop/AppEvent",
            AppForegroundEvent => "java/awt/desktop/AppForegroundEvent",
            AppForegroundListener => "java/awt/desktop/AppForegroundListener",
            AppHiddenEvent => "java/awt/desktop/AppHiddenEvent",
            AppHiddenListener => "java/awt/desktop/AppHiddenListener",
            AppReopenedEvent => "java/awt/desktop/AppReopenedEvent",
            AppReopenedListener => "java/awt/desktop/AppReopenedListener",
            FilesEvent => "java/awt/desktop/FilesEvent",
            OpenFilesEvent => "java/awt/desktop/OpenFilesEvent",
            OpenFilesHandler => "java/awt/desktop/OpenFilesHandler",
            OpenURIEvent => "java/awt/desktop/OpenURIEvent",
            OpenURIHandler => "java/awt/desktop/OpenURIHandler",
            PreferencesEvent => "java/awt/desktop/PreferencesEvent",
            PreferencesHandler => "java/awt/desktop/PreferencesHandler",
            PrintFilesEvent => "java/awt/desktop/PrintFilesEvent",
            PrintFilesHandler => "java/awt/desktop/PrintFilesHandler",
            QuitEvent => "java/awt/desktop/QuitEvent",
            QuitHandler => "java/awt/desktop/QuitHandler",
            QuitResponse => "java/awt/desktop/QuitResponse",
            QuitStrategy => "java/awt/desktop/QuitStrategy",
            ScreenSleepEvent => "java/awt/desktop/ScreenSleepEvent",
            ScreenSleepListener => "java/awt/desktop/ScreenSleepListener",
            SystemEventListener => "java/awt/desktop/SystemEventListener",
            SystemSleepEvent => "java/awt/desktop/SystemSleepEvent",
            SystemSleepListener => "java/awt/desktop/SystemSleepListener",
            Reason => "java/awt/desktop/UserSessionEvent$Reason",
            UserSessionEvent => "java/awt/desktop/UserSessionEvent",
            UserSessionListener => "java/awt/desktop/UserSessionListener",
        }
    }
    fn methods(self) -> &'static [Entry] {
        match self {
            AboutEvent => &[("<init>", "()V")],
            AboutHandler => &[("handleAbout", "(Ljava/awt/desktop/AboutEvent;)V")],
            AppEvent => &[],
            AppForegroundEvent => &[("<init>", "()V")],
            AppForegroundListener => &[
                (
                    "appRaisedToForeground",
                    "(Ljava/awt/desktop/AppForegroundEvent;)V",
                ),
                (
                    "appMovedToBackground",
                    "(Ljava/awt/desktop/AppForegroundEvent;)V",
                ),
            ],
            AppHiddenEvent => &[("<init>", "()V")],
            AppHiddenListener => &[
                ("appHidden", "(Ljava/awt/desktop/AppHiddenEvent;)V"),
                ("appUnhidden", "(Ljava/awt/desktop/AppHiddenEvent;)V"),
            ],
            AppReopenedEvent => &[("<init>", "()V")],
            AppReopenedListener => &[("appReopened", "(Ljava/awt/desktop/AppReopenedEvent;)V")],
            FilesEvent => &[("getFiles", "()Ljava/util/List;")],
            OpenFilesEvent => &[
                ("<init>", "(Ljava/util/List;Ljava/lang/String;)V"),
                ("getSearchTerm", "()Ljava/lang/String;"),
            ],
            OpenFilesHandler => &[("openFiles", "(Ljava/awt/desktop/OpenFilesEvent;)V")],
            OpenURIEvent => &[
                ("<init>", "(Ljava/net/URI;)V"),
                ("getURI", "()Ljava/net/URI;"),
            ],
            OpenURIHandler => &[("openURI", "(Ljava/awt/desktop/OpenURIEvent;)V")],
            PreferencesEvent => &[("<init>", "()V")],
            PreferencesHandler => &[(
                "handlePreferences",
                "(Ljava/awt/desktop/PreferencesEvent;)V",
            )],
            PrintFilesEvent => &[("<init>", "(Ljava/util/List;)V")],
            PrintFilesHandler => &[("printFiles", "(Ljava/awt/desktop/PrintFilesEvent;)V")],
            QuitEvent => &[("<init>", "()V")],
            QuitHandler => &[(
                "handleQuitRequestWith",
                "(Ljava/awt/desktop/QuitEvent;Ljava/awt/desktop/QuitResponse;)V",
            )],
            QuitResponse => &[("performQuit", "()V"), ("cancelQuit", "()V")],
            QuitStrategy => &[
                ("values", "()[Ljava/awt/desktop/QuitStrategy;"),
                (
                    "valueOf",
                    "(Ljava/lang/String;)Ljava/awt/desktop/QuitStrategy;",
                ),
            ],
            ScreenSleepEvent => &[("<init>", "()V")],
            ScreenSleepListener => &[
                (
                    "screenAboutToSleep",
                    "(Ljava/awt/desktop/ScreenSleepEvent;)V",
                ),
                ("screenAwoke", "(Ljava/awt/desktop/ScreenSleepEvent;)V"),
            ],
            SystemEventListener => &[],
            SystemSleepEvent => &[("<init>", "()V")],
            SystemSleepListener => &[
                (
                    "systemAboutToSleep",
                    "(Ljava/awt/desktop/SystemSleepEvent;)V",
                ),
                ("systemAwoke", "(Ljava/awt/desktop/SystemSleepEvent;)V"),
            ],
            Reason => &[
                ("values", "()[Ljava/awt/desktop/UserSessionEvent$Reason;"),
                (
                    "valueOf",
                    "(Ljava/lang/String;)Ljava/awt/desktop/UserSessionEvent$Reason;",
                ),
            ],
            UserSessionEvent => &[
                ("<init>", "(Ljava/awt/desktop/UserSessionEvent$Reason;)V"),
                ("getReason", "()Ljava/awt/desktop/UserSessionEvent$Reason;"),
            ],
            UserSessionListener => &[
                (
                    "userSessionDeactivated",
                    "(Ljava/awt/desktop/UserSessionEvent;)V",
                ),
                (
                    "userSessionActivated",
                    "(Ljava/awt/desktop/UserSessionEvent;)V",
                ),
            ],
        }
    }
    pub(super) fn since(self) -> u16 {
        9
    }
    pub(super) fn access(self) -> u16 {
        match self {
            AboutHandler
            | AppForegroundListener
            | AppHiddenListener
            | AppReopenedListener
            | OpenFilesHandler
            | OpenURIHandler
            | PreferencesHandler
            | PrintFilesHandler
            | QuitHandler
            | QuitResponse
            | ScreenSleepListener
            | SystemEventListener
            | SystemSleepListener
            | UserSessionListener => PUBLIC | ABSTRACT | INTERFACE,
            Reason | QuitStrategy => PUBLIC | FINAL | ENUM,
            AppEvent | FilesEvent => PUBLIC,
            _ => PUBLIC | FINAL,
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            AppEvent => Builtin::Beans(beans::Class::EventObject),
            OpenFilesEvent | PrintFilesEvent => B(FilesEvent),
            Reason | QuitStrategy => Builtin::Enum,
            _ if self.access() & INTERFACE != 0 => Builtin::Object,
            _ => B(AppEvent),
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            SystemEventListener => vec![Builtin::Beans(beans::Class::EventListener)],
            AppForegroundListener
            | AppHiddenListener
            | AppReopenedListener
            | ScreenSleepListener
            | SystemSleepListener
            | UserSessionListener => vec![B(SystemEventListener)],
            _ => vec![],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        &[]
    }
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class);
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = Entry> {
        owner.methods().iter().copied()
    }
    pub(super) fn find(owner: Class, name: &str, desc: &str) -> Option<Self> {
        Self::signatures(owner)
            .any(|(n, d)| n == name && d == desc)
            .then_some(Self(owner))
    }
    pub(super) fn since(self) -> u16 {
        self.0.since()
    }
    pub(super) fn access(self) -> u16 {
        match self.0 {
            Reason | QuitStrategy => PUBLIC | STATIC,
            owner if owner.access() & INTERFACE != 0 => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        _class: u32,
        linker: &mut Linker<R>,
        mut code: Code,
    ) -> Result<Body> {
        throw(Builtin::UnsupportedOperationException, linker, &mut code);
        code.push(wasm_encoder::Instruction::End);
        Ok(Body::new(vec![], code))
    }
}
