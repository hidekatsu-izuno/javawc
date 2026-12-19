//! Zone providers registered by the application share a per-runtime registry.
//! Standard IDs continue to use the host's bundled time zone database.
use super::*;
use crate::{
    java::classfile::PROTECTED,
    wasm::bytecode::{
        Value,
        collections::{self, Class as C},
        documents::virtual_call_from,
    },
};
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};
use crate::wasm::bytecode::Code;
const PROVIDER: Builtin = ZoneRulesProvider.builtin();
const SET: Builtin = Builtin::Collections(C::Set);
const MAP: Builtin = Builtin::Collections(C::Map);
const LIST: Builtin = Builtin::Collections(C::List);
const IDS: &str = "()Ljava/util/Set;";
const RULES: &str = "(Ljava/lang/String;Z)Ljava/time/zone/ZoneRules;";
const VERSIONS: &str = "(Ljava/lang/String;)Ljava/util/NavigableMap;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const HAS: &str = "(Ljava/lang/Object;)Z";
const E: BlockType = BlockType::Empty;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Abstract,
    DefaultRefresh,
    Available,
    Rules,
    Versions,
    Refresh,
    Register,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (ZoneRulesProvider,"<init>","()V")=>Self::Init,
        (ZoneRulesProvider,"provideZoneIds",IDS)=>Self::Abstract,
        (ZoneRulesProvider,"provideRules",RULES)=>Self::Abstract,
        (ZoneRulesProvider,"provideVersions",VERSIONS)=>Self::Abstract,
        (ZoneRulesProvider,"provideRefresh","()Z")=>Self::DefaultRefresh,
        (ZoneRulesProvider,"getAvailableZoneIds",IDS)=>Self::Available,
        (ZoneRulesProvider,"getRules",RULES)=>Self::Rules,
        (ZoneRulesProvider,"getVersions",VERSIONS)=>Self::Versions,
        (ZoneRulesProvider,"refresh","()Z")=>Self::Refresh,
        (ZoneRulesProvider,"registerProvider","(Ljava/time/zone/ZoneRulesProvider;)V")=>Self::Register,
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init | Self::DefaultRefresh => PROTECTED,
            Self::Abstract => PROTECTED | ABSTRACT,
            _ => PUBLIC | STATIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {}
            Self::Abstract => c.push(W::Unreachable),
            Self::DefaultRefresh => c.push(W::I32Const(0)),
            Self::Available => {
                c.extend([
                    Call(ids(class, l)?),
                    Call(instant::static_call(
                        class,
                        Builtin::Collections(C::Collections),
                        "unmodifiableSet",
                        "(Ljava/util/Set;)Ljava/util/Set;",
                        l,
                    )?),
                ]);
            }
            Self::Register => return register(class, l, c),
            Self::Rules | Self::Versions => {
                require_nonnull(0, "zoneId", l, c);
                let versions = matches!(self, Self::Versions);
                let tmp = if versions { 1 } else { 2 };
                lookup(0, tmp, l, c)?;
                c.extend([
                    Get(tmp),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(E),
                    Get(tmp),
                    Get(0),
                ]);
                if versions {
                    c.push(Call(virtual_call_from(
                        class,
                        PROVIDER,
                        "provideVersions",
                        VERSIONS,
                        l,
                    )?));
                } else {
                    c.extend([
                        Get(1),
                        Call(virtual_call_from(
                            class,
                            PROVIDER,
                            "provideRules",
                            RULES,
                            l,
                        )?),
                    ]);
                }
                c.extend([W::Return, W::End]);
                // ZoneId.of also accepts fixed offsets and prefixed IDs that
                // are not registered provider IDs. Check the registry first.
                c.extend([
                    Call(ids(class, l)?),
                    Get(0),
                    Call(virtual_call(SET, "contains", HAS, l)?),
                    W::I32Eqz,
                    W::If(E),
                ]);
                let prefix = concat::word("Unknown time-zone ID: ", l);
                error([Call(prefix), Get(0), Call(l.concatenate_strings(2))], l, c);
                c.push(W::End);
                if versions {
                    let (ty, init) = collections::constructor(
                        class,
                        Builtin::Collections(C::TreeMap),
                        "()V",
                        l,
                    )?;
                    c.extend([
                        W::StructNewDefault(ty),
                        Tee(tmp),
                        Call(init),
                        Get(tmp),
                        Call(concat::word(jiff_tzdb::VERSION, l)),
                    ]);
                }
                c.extend([
                    Get(0),
                    Call(instant::static_call(
                        class,
                        ZoneId.builtin(),
                        "of",
                        "(Ljava/lang/String;)Ljava/time/ZoneId;",
                        l,
                    )?),
                    Call(virtual_call(ZoneId.builtin(), "getRules", GET_RULES, l)?),
                ]);
                if versions {
                    c.extend([Call(virtual_call(MAP, "put", PUT, l)?), W::Drop, Get(tmp)]);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Refresh => {
                let list = global(1, l);
                c.extend([
                    W::GlobalGet(list),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(E),
                    W::Block(E),
                    W::Loop(E),
                    Get(0),
                    W::GlobalGet(list),
                    Call(virtual_call(LIST, "size", "()I", l)?),
                    W::I32GeU,
                    W::BrIf(1),
                    W::GlobalGet(list),
                    Get(0),
                    Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
                    Call(virtual_call_from(
                        class,
                        PROVIDER,
                        "provideRefresh",
                        "()Z",
                        l,
                    )?),
                    Get(1),
                    W::I32Or,
                    Set(1),
                    Get(0),
                    W::I32Const(1),
                    W::I32Add,
                    Set(0),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::End,
                    Get(1),
                ]);
                return Ok(vec![ValType::I32; 2]);
            }
        }
        Ok(vec![])
    }
}

fn ids<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<u32> {
    instant::static_call(class, ZoneId.builtin(), "getAvailableZoneIds", IDS, l)
}
fn error<R: Read + Seek>(
    message: impl IntoIterator<Item = W<'static>>,
    l: &mut Linker<R>,
    c: &mut Code,
) {
    exceptions::throw_new_with_detail(l.exception(RulesError.builtin()), message, c);
}
fn global<R: Read + Seek>(i: usize, l: &mut Linker<R>) -> u32 {
    if let Some(g) = l.zone_providers[i] {
        return g;
    }
    let g = l.builtin_global(
        [
            "java/time/zone/ZoneRulesProvider/zones",
            "java/time/zone/ZoneRulesProvider/providers",
        ][i],
        Value::Ref(0),
    );
    l.zone_providers[i] = Some(g);
    g
}
fn register<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    require_nonnull(0, "provider", l, c);
    let map = global(0, l);
    let list = global(1, l);
    c.extend([W::GlobalGet(map), W::RefIsNull, W::If(E)]);
    for (kind, slot) in [(C::HashMap, map), (C::ArrayList, list)] {
        let (ty, init) = collections::constructor(class, Builtin::Collections(kind), "()V", l)?;
        c.extend([
            W::StructNewDefault(ty),
            Tee(1),
            Call(init),
            Get(1),
            W::GlobalSet(slot),
        ]);
    }
    // Snapshot user data before updating either registry. A failed
    // registration must not leave earlier names installed.
    c.extend([
        W::End,
        Get(0),
        Call(virtual_call_from(
            class,
            PROVIDER,
            "provideZoneIds",
            IDS,
            l,
        )?),
        Call(virtual_call(SET, "toArray", "()[Ljava/lang/Object;", l)?),
        Set(1),
        Call(ids(class, l)?),
        Set(2),
    ]);
    let array = l.classes.load("[Ljava/lang/Object;")?;
    for publish in [false, true] {
        c.extend([
            W::I32Const(0),
            Set(3),
            W::Block(E),
            W::Loop(E),
            Get(3),
            Get(1),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            Get(1),
            cast(array),
            Get(3),
            W::ArrayGet(array),
            Set(4),
        ]);
        if publish {
            c.extend([
                W::GlobalGet(map),
                Get(4),
                Get(0),
                Call(virtual_call(MAP, "put", PUT, l)?),
                W::Drop,
            ]);
        } else {
            require_nonnull(4, "zoneId", l, c);
            c.extend([
                Get(2),
                Get(4),
                Call(virtual_call(SET, "contains", HAS, l)?),
                W::If(E),
            ]);
            let prefix = concat::word(
                "Unable to register zone as one already registered with that ID: ",
                l,
            );
            let suffix = concat::word(", currently loading from provider: ", l);
            error(
                [
                    Call(prefix),
                    Get(4),
                    Call(suffix),
                    Get(0),
                    Call(virtual_call(Builtin::Object, "toString", GET_ID, l)?),
                    Call(l.concatenate_strings(4)),
                ],
                l,
                c,
            );
            c.push(W::End);
        }
        c.extend([
            Get(3),
            W::I32Const(1),
            W::I32Add,
            Set(3),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    c.extend([
        W::GlobalGet(list),
        Get(0),
        Call(virtual_call(LIST, "add", HAS, l)?),
        W::Drop,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn add_ids<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let map = global(0, l);
    c.extend([
        W::GlobalGet(map),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        Get(0),
        W::GlobalGet(map),
        Call(virtual_call(MAP, "keySet", IDS, l)?),
        Call(virtual_call(SET, "addAll", "(Ljava/util/Collection;)Z", l)?),
        W::Drop,
        W::End,
    ]);
    Ok(())
}
fn lookup<R: Read + Seek>(id: u32, tmp: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let map = global(0, l);
    c.extend([
        W::GlobalGet(map),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::GlobalGet(map),
        Get(id),
        Call(virtual_call(MAP, "get", GET, l)?),
        W::End,
        Set(tmp),
    ]);
    Ok(())
}
pub(super) fn region<R: Read + Seek>(tmp: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    lookup(0, tmp, l, c)?;
    c.extend([
        Get(tmp),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        Get(0),
        Get(0),
        W::I32Const(1),
        Call(instant::static_call(0, PROVIDER, "getRules", RULES, l)?),
        W::StructNew(l.builtin_instance(ZoneRegion.builtin())),
        W::Return,
        W::End,
    ]);
    Ok(())
}

// A dynamic provider can veto caching by returning null for forCaching=true.
pub(super) fn uncached<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let map = global(0, l);
    c.extend([W::GlobalGet(map), W::RefIsNull, W::I32Eqz, W::If(E)]);
    field(class, rules::RULES_SLOT, 0, c);
    c.extend([W::RefIsNull, W::If(E), W::GlobalGet(map)]);
    field(class, ID, 0, c);
    c.extend([Call(virtual_call(MAP, "containsKey", HAS, l)?), W::If(E)]);
    field(class, ID, 0, c);
    c.extend([
        W::I32Const(0),
        Call(instant::static_call(class, PROVIDER, "getRules", RULES, l)?),
        W::Return,
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(super) fn is_custom<R: Read + Seek>(
    class: u32,
    receiver: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let map = global(0, l);
    c.extend([
        W::GlobalGet(map),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::GlobalGet(map),
    ]);
    field(class, ID, receiver, c);
    c.extend([Call(virtual_call(MAP, "containsKey", HAS, l)?), W::End]);
    Ok(())
}
