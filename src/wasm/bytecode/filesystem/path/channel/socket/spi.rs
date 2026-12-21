//! Provider-owned selectors and selectable channels. Native selectors use
//! their polling key set for cancellation; custom selectors own a Java Set.
use super::provider::SELECTOR_PROVIDER;
use super::*;
use crate::wasm::bytecode::documents::virtual_call_from;

const CHANNEL_PROVIDER: u32 = 3;
const LOCK: u32 = 4;
const INIT: &str = "(Ljava/nio/channels/spi/SelectorProvider;)V";
const LOCK_TYPE: &str = "()Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    InitChannel,
    InitSelector,
    Abstract,
    CloseHook,
    ChannelProvider,
    SelectorProvider,
    Lock,
    IsOpen,
    Close,
    Cancelled,
    Deregister,
    Begin,
    End,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Channel(ChannelKind::Socket(Selectable)), "<init>", "()V") => Self::Init,
        (Class::Channel(ChannelKind::Socket(AbstractSelectable | Socket | Server)), "<init>", INIT) => Self::InitChannel,
        (Class::Channel(ChannelKind::Socket(Selectable | Selector)), "provider", SELECTOR_PROVIDER) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(Selectable)), "blockingLock", LOCK_TYPE) => Self::Abstract,
        (Class::Channel(ChannelKind::Socket(AbstractSelectable)), "blockingLock", LOCK_TYPE) => Self::Lock,
        (Class::Channel(ChannelKind::Socket(AbstractSelectable)), "provider", SELECTOR_PROVIDER) => Self::ChannelProvider,
        (Class::Channel(ChannelKind::Socket(AbstractSelector)), "<init>", INIT) => Self::InitSelector,
        (Class::Channel(ChannelKind::Socket(AbstractSelector)), "provider", SELECTOR_PROVIDER) => Self::SelectorProvider,
        (Class::Channel(ChannelKind::Socket(AbstractSelector)), "isOpen", "()Z") => Self::IsOpen,
        (Class::Channel(ChannelKind::Socket(AbstractSelector)), "close", "()V") => Self::Close,
        (Class::Channel(ChannelKind::Socket(AbstractSelector)), "implCloseSelector", "()V") => Self::CloseHook,
        (Class::Channel(ChannelKind::Socket(AbstractSelector)), "cancelledKeys", "()Ljava/util/Set;") => Self::Cancelled,
        (Class::Channel(ChannelKind::Socket(AbstractSelector)), "deregister", "(Ljava/nio/channels/spi/AbstractSelectionKey;)V") => Self::Deregister,
        (Class::Channel(ChannelKind::Socket(AbstractSelector)), "begin", "()V") => Self::Begin,
        (Class::Channel(ChannelKind::Socket(AbstractSelector)), "end", "()V") => Self::End,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init | Self::InitChannel | Self::InitSelector => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::CloseHook => PROTECTED | ABSTRACT,
            Self::Cancelled | Self::Deregister | Self::Begin | Self::End => PROTECTED | FINAL,
            _ => PUBLIC | FINAL,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let selector = linker.classes.load_builtin(builtin(AbstractSelector));
        let channel = linker.classes.load_builtin(builtin(AbstractSelectable));
        let mut locals = vec![];
        match self {
            Self::Init => {}
            Self::End => {
                let thread = linker.classes.load_builtin(Builtin::Thread);
                code.extend([W::Call(linker.current_thread()), W::LocalSet(1)]);
                threads::store(
                    thread,
                    1,
                    threads::IO_CHANNEL,
                    W::RefNull(NULL_REF),
                    &mut code,
                );
                locals.push(PAYLOAD);
            }
            Self::Abstract | Self::CloseHook => code.push(W::Unreachable),
            Self::InitChannel => init_abstract_selectable(linker, &mut code)?,
            Self::InitSelector => {
                store(selector, selector::PROVIDER, W::LocalGet(1), &mut code);
                selector::new_set(selector, 2, linker, &mut code)?;
                store(selector, selector::CANCELLED, W::LocalGet(2), &mut code);
                locals.push(PAYLOAD);
            }
            Self::ChannelProvider | Self::Lock => {
                // Native allocations can omit both slots. A Java constructor
                // always sets the lock, including for an explicitly null provider.
                field(channel, LOCK, 0, &mut code);
                code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                field(channel, CHANNEL_PROVIDER, 0, &mut code);
                code.extend([
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(channel),
                ]);
                provider::selector_provider(linker, &mut code)?;
                code.extend([
                    W::StructSet {
                        struct_type_index: channel,
                        field_index: CHANNEL_PROVIDER,
                    },
                    W::End,
                ]);
                store(
                    channel,
                    LOCK,
                    W::StructNewDefault(linker.builtin_instance(Builtin::Object)),
                    &mut code,
                );
                code.push(W::End);
                field(
                    channel,
                    if matches!(self, Self::Lock) {
                        LOCK
                    } else {
                        CHANNEL_PROVIDER
                    },
                    0,
                    &mut code,
                );
            }
            Self::SelectorProvider => field(selector, selector::PROVIDER, 0, &mut code),
            Self::IsOpen => {
                field(selector, selector::CLOSED, 0, &mut code);
                code.push(W::I32Eqz);
            }
            Self::Close => {
                field(selector, selector::CLOSED, 0, &mut code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                store(selector, selector::CLOSED, W::I32Const(1), &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call_from(
                        selector,
                        builtin(AbstractSelector),
                        "implCloseSelector",
                        "()V",
                        linker,
                    )?),
                    W::End,
                ]);
            }
            Self::Cancelled => field(selector, selector::CANCELLED, 0, &mut code),
            Self::Deregister => {
                let key = linker.classes.load_builtin(builtin(AbstractKey));
                nonnull(1, linker, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        builtin(SelectionKey),
                        "channel",
                        "()Ljava/nio/channels/SelectableChannel;",
                        linker,
                    )?),
                    cast(channel),
                    W::StructGet {
                        struct_type_index: channel,
                        field_index: REGISTRATIONS,
                    },
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(selector::set_method(
                        "remove",
                        "(Ljava/lang/Object;)Z",
                        linker,
                    )?),
                    W::Drop,
                    W::End,
                ]);
                selector::put(key, 1, 1, W::I32Const(1), &mut code);
                locals.push(PAYLOAD);
            }
            Self::Begin => {
                let thread = linker.classes.load_builtin(Builtin::Thread);
                code.extend([W::Call(linker.current_thread()), W::LocalSet(1)]);
                threads::store(thread, 1, threads::IO_CHANNEL, W::LocalGet(0), &mut code);
                locals.push(PAYLOAD);
                code.extend([
                    W::LocalGet(1),
                    cast(thread),
                    W::StructGet {
                        struct_type_index: thread,
                        field_index: threads::INTERRUPTED,
                    },
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        builtin(Selector),
                        "wakeup",
                        "()Ljava/nio/channels/Selector;",
                        linker,
                    )?),
                    W::Drop,
                    W::End,
                ]);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn init_abstract_selectable<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let channel = linker.classes.load_builtin(builtin(AbstractSelectable));
    store(channel, BLOCKING, W::I32Const(1), code);
    store(channel, CHANNEL_PROVIDER, W::LocalGet(1), code);
    store(
        channel,
        LOCK,
        W::StructNewDefault(linker.builtin_instance(Builtin::Object)),
        code,
    );
    Ok(())
}
