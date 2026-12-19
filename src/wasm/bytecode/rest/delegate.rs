//! REST factories backed by an explicitly installed application delegate.
use super::*;
use crate::wasm::bytecode::{
    Value,
    documents::{throw, virtual_call},
    instant::static_call,
};
use W::*;

const DELEGATE: &str = "jakarta/ws/rs/ext/RuntimeDelegate";
const CONFIG: &str = "jakarta/ws/rs/SeBootstrap$Configuration";
const BUILDER: &str = "jakarta/ws/rs/SeBootstrap$Configuration$Builder";
const CONFIG_FACTORY: &str = "()Ljakarta/ws/rs/SeBootstrap$Configuration$Builder;";

pub(super) fn emit<R: Read + Seek>(
    owner: &str,
    name: &str,
    desc: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let delegate = builtin(DELEGATE);
    if owner == DELEGATE {
        let slot = match l.rest_delegate {
            Some(slot) => slot,
            None => {
                let ty = l.builtin_instance(delegate);
                let slot =
                    l.builtin_global("jakarta/ws/rs/ext/RuntimeDelegate/instance", Value::Ref(ty));
                l.rest_delegate = Some(slot);
                slot
            }
        };
        if name == "setInstance" {
            l.publish_shared_object(0, c);
            c.extend([LocalGet(0), GlobalSet(slot)]);
        } else {
            c.extend([GlobalGet(slot), RefIsNull, If(BlockType::Empty)]);
            throw(Builtin::RuntimeException, l, c);
            c.extend([End, GlobalGet(slot)]);
        }
        return Ok(vec![]);
    }
    if owner == "jakarta/ws/rs/core/Application" {
        let factory = if name == "getProperties" {
            "emptyMap"
        } else {
            "emptySet"
        };
        c.push(Call(static_call(
            id,
            builtin("java/util/Collections"),
            factory,
            desc,
            l,
        )?));
        return Ok(vec![]);
    }
    if owner == "jakarta/ws/rs/core/Response" {
        c.extend([
            LocalGet(0),
            Call(virtual_call(builtin(owner), "getMetadata", desc, l)?),
        ]);
        return Ok(vec![]);
    }

    // Building a default configuration may itself replace the delegate.
    let implicit = owner == "jakarta/ws/rs/SeBootstrap" && !desc.contains("$Configuration;");
    if implicit {
        c.extend([
            Call(static_call(
                id,
                builtin(CONFIG),
                "builder",
                CONFIG_FACTORY,
                l,
            )?),
            Call(virtual_call(
                builtin(BUILDER),
                "build",
                "()Ljakarta/ws/rs/SeBootstrap$Configuration;",
                l,
            )?),
            LocalSet(1),
        ]);
    }
    c.push(Call(static_call(
        id,
        delegate,
        "getInstance",
        "()Ljakarta/ws/rs/ext/RuntimeDelegate;",
        l,
    )?));
    match owner {
        CONFIG => c.push(Call(virtual_call(
            delegate,
            "createConfigurationBuilder",
            CONFIG_FACTORY,
            l,
        )?)),
        "jakarta/ws/rs/SeBootstrap" => {
            let sig = if desc.starts_with("(Ljava/lang/Class;") {
                "(Ljava/lang/Class;Ljakarta/ws/rs/SeBootstrap$Configuration;)Ljava/util/concurrent/CompletionStage;"
            } else {
                "(Ljakarta/ws/rs/core/Application;Ljakarta/ws/rs/SeBootstrap$Configuration;)Ljava/util/concurrent/CompletionStage;"
            };
            c.extend([
                LocalGet(0),
                LocalGet(1),
                Call(virtual_call(delegate, "bootstrap", sig, l)?),
            ]);
            if implicit {
                return Ok(vec![PAYLOAD]);
            }
        }
        "jakarta/ws/rs/core/EntityPart" => {
            c.extend([
                LocalGet(0),
                Call(virtual_call(delegate, "createEntityPartBuilder", desc, l)?),
            ]);
            if name == "withFileName" {
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(
                        builtin("jakarta/ws/rs/core/EntityPart$Builder"),
                        "fileName",
                        desc,
                        l,
                    )?),
                ]);
            }
        }
        "jakarta/ws/rs/core/Link" => {
            let builder = builtin("jakarta/ws/rs/core/Link$Builder");
            let (method, sig) = match name {
                "fromUri" => ("uri", desc),
                "fromUriBuilder" => ("uriBuilder", desc),
                "fromLink" => ("link", desc),
                "valueOf" => (
                    "link",
                    "(Ljava/lang/String;)Ljakarta/ws/rs/core/Link$Builder;",
                ),
                _ => unreachable!(),
            };
            c.extend([
                Call(virtual_call(
                    delegate,
                    "createLinkBuilder",
                    "()Ljakarta/ws/rs/core/Link$Builder;",
                    l,
                )?),
                LocalTee(1),
                LocalGet(0),
                Call(virtual_call(builder, method, sig, l)?),
                Drop,
                LocalGet(1),
            ]);
            if name == "valueOf" {
                c.extend([
                    I32Const(0),
                    ArrayNewDefault(l.classes.load("[Ljava/lang/Object;")?),
                    Call(virtual_call(
                        builder,
                        "build",
                        "([Ljava/lang/Object;)Ljakarta/ws/rs/core/Link;",
                        l,
                    )?),
                ]);
            }
            return Ok(vec![PAYLOAD]);
        }
        _ => anyhow::bail!("unsupported REST factory {owner}.{name}{desc}"),
    }
    Ok(vec![])
}
