//! The scheduled pool's runnable queue over the shared delay-queue mechanics.

use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC};

const BACKING: u32 = 0;
const DELAY_QUEUE: Builtin = Builtin::Concurrent(Class::DelayQueue);
const BASIC_QUEUE: Builtin = Builtin::Collections(Collections::Queue);
const RAW_OFFER: &str = "(Ljava/lang/Object;)Z";
const RUNNABLE_OFFER: &str = "(Ljava/lang/Runnable;)Z";
const RESULT: &str = "()Ljava/util/concurrent/RunnableScheduledFuture;";
const RAW_RESULT: &str = "()Ljava/lang/Object;";
const TIMED_RESULT: &str =
    "(JLjava/util/concurrent/TimeUnit;)Ljava/util/concurrent/RunnableScheduledFuture;";
const RAW_TIMED_RESULT: &str = "(JLjava/util/concurrent/TimeUnit;)Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::concurrent) enum Method {
    Init,
    Forward {
        name: &'static str,
        call: &'static str,
        args: u32,
        checked: bool,
        bridge: bool,
        interface: Builtin,
        scratch: u32,
    },
}

#[derive(Clone, Copy)]
struct Entry {
    name: &'static str,
    public: &'static str,
    backing: &'static str,
    args: u32,
    checked: bool,
    bridge: bool,
    owner: Builtin,
}

const fn entry(
    name: &'static str,
    public: &'static str,
    backing: &'static str,
    args: u32,
    checked: bool,
    bridge: bool,
    owner: Builtin,
) -> Entry {
    Entry {
        name,
        public,
        backing,
        args,
        checked,
        bridge,
        owner,
    }
}

const METHODS: &[Entry] = &[
    entry(
        "add",
        RUNNABLE_OFFER,
        RAW_OFFER,
        1,
        true,
        false,
        BASIC_QUEUE,
    ),
    entry("add", RAW_OFFER, RAW_OFFER, 1, true, true, BASIC_QUEUE),
    entry(
        "offer",
        RUNNABLE_OFFER,
        RAW_OFFER,
        1,
        true,
        false,
        BASIC_QUEUE,
    ),
    entry("offer", RAW_OFFER, RAW_OFFER, 1, true, true, BASIC_QUEUE),
    entry(
        "offer",
        "(Ljava/lang/Runnable;JLjava/util/concurrent/TimeUnit;)Z",
        RAW_OFFER,
        1,
        true,
        false,
        BASIC_QUEUE,
    ),
    entry(
        "offer",
        "(Ljava/lang/Object;JLjava/util/concurrent/TimeUnit;)Z",
        RAW_OFFER,
        1,
        true,
        true,
        BASIC_QUEUE,
    ),
    entry(
        "put",
        "(Ljava/lang/Runnable;)V",
        "(Ljava/lang/Object;)V",
        1,
        true,
        false,
        BLOCKING_QUEUE,
    ),
    entry(
        "put",
        "(Ljava/lang/Object;)V",
        "(Ljava/lang/Object;)V",
        1,
        true,
        true,
        BLOCKING_QUEUE,
    ),
    entry("peek", RESULT, RAW_RESULT, 0, false, false, BASIC_QUEUE),
    entry("peek", RAW_RESULT, RAW_RESULT, 0, false, true, BASIC_QUEUE),
    entry("poll", RESULT, RAW_RESULT, 0, false, false, BASIC_QUEUE),
    entry("poll", RAW_RESULT, RAW_RESULT, 0, false, true, BASIC_QUEUE),
    entry(
        "poll",
        TIMED_RESULT,
        RAW_TIMED_RESULT,
        2,
        false,
        false,
        BLOCKING_QUEUE,
    ),
    entry(
        "poll",
        RAW_TIMED_RESULT,
        RAW_TIMED_RESULT,
        2,
        false,
        true,
        BLOCKING_QUEUE,
    ),
    entry("take", RESULT, RAW_RESULT, 0, false, false, BLOCKING_QUEUE),
    entry(
        "take",
        RAW_RESULT,
        RAW_RESULT,
        0,
        false,
        true,
        BLOCKING_QUEUE,
    ),
    entry("size", "()I", "()I", 0, false, false, COLLECTION),
    entry("isEmpty", "()Z", "()Z", 0, false, false, COLLECTION),
    entry(
        "remainingCapacity",
        "()I",
        "()I",
        0,
        false,
        false,
        BLOCKING_QUEUE,
    ),
    entry("remove", RAW_OFFER, RAW_OFFER, 1, false, false, COLLECTION),
    entry(
        "contains", RAW_OFFER, RAW_OFFER, 1, false, false, COLLECTION,
    ),
    entry("clear", "()V", "()V", 0, false, false, COLLECTION),
    entry(
        "iterator",
        "()Ljava/util/Iterator;",
        "()Ljava/util/Iterator;",
        0,
        false,
        false,
        COLLECTION,
    ),
    entry(
        "toArray",
        "()[Ljava/lang/Object;",
        "()[Ljava/lang/Object;",
        0,
        false,
        false,
        COLLECTION,
    ),
    entry(
        "toArray",
        "([Ljava/lang/Object;)[Ljava/lang/Object;",
        "([Ljava/lang/Object;)[Ljava/lang/Object;",
        1,
        false,
        false,
        COLLECTION,
    ),
    entry(
        "drainTo",
        "(Ljava/util/Collection;)I",
        "(Ljava/util/Collection;)I",
        1,
        false,
        false,
        BLOCKING_QUEUE,
    ),
    entry(
        "drainTo",
        "(Ljava/util/Collection;I)I",
        "(Ljava/util/Collection;I)I",
        2,
        false,
        false,
        BLOCKING_QUEUE,
    ),
];

impl Method {
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        if class != Class::Pool(DelayedWorkQueue) {
            return None;
        }
        if (name, descriptor) == ("<init>", "()V") {
            return Some(Self::Init);
        }
        METHODS.iter().find_map(|entry| {
            ((entry.name, entry.public) == (name, descriptor)).then_some(Self::Forward {
                name: entry.name,
                call: entry.backing,
                args: entry.args,
                checked: entry.checked,
                bridge: entry.bridge,
                interface: entry.owner,
                scratch: if entry.name == "offer"
                    && entry.public.contains("JLjava/util/concurrent/TimeUnit;")
                {
                    4
                } else {
                    entry.args + 1
                },
            })
        })
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        (class == Class::Pool(DelayedWorkQueue))
            .then_some(("<init>", "()V"))
            .into_iter()
            .chain(
                METHODS
                    .iter()
                    .filter(move |_| class == Class::Pool(DelayedWorkQueue))
                    .map(|entry| (entry.name, entry.public)),
            )
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Init => 0,
            Self::Forward { bridge: true, .. } => PUBLIC | BRIDGE | SYNTHETIC,
            Self::Forward { .. } => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                let (queue, init) = construct(class, DELAY_QUEUE, "()V", linker)?;
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::StructNewDefault(queue),
                    W::LocalTee(1),
                    W::Call(init),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: BACKING,
                    },
                ]);
                Ok(vec![PAYLOAD])
            }
            Self::Forward {
                name,
                call,
                args,
                checked,
                interface,
                scratch,
                ..
            } => {
                if name == "drainTo" {
                    code.extend([
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::RefEq,
                        W::If(BlockType::Empty),
                    ]);
                    throw(Builtin::IllegalArgumentException, linker, code);
                    code.push(W::End);
                }
                field(class, BACKING, 0, code);
                for arg in 1..=args {
                    code.push(W::LocalGet(arg));
                    if arg == 1 && checked {
                        let task = linker.classes.load_builtin(RUNNABLE_SCHEDULED);
                        linker.checked_cast(task, scratch, code);
                    }
                }
                code.push(W::Call(virtual_call(interface, name, call, linker)?));
                Ok(if checked { vec![PAYLOAD] } else { Vec::new() })
            }
        }
    }
}
