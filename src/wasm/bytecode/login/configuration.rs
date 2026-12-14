//! Process-wide Configuration selection and ConfigurationSpi delegation.

use super::*;
use security_domain::Class as Security;

const SECURITY: Builtin = Builtin::SecurityDomain(Security::Security);
const PROVIDER: Builtin = Builtin::SecurityDomain(Security::Provider);
const SERVICE: Builtin = Builtin::SecurityDomain(Security::ProviderService);
const LOOKUP: &str = "(Ljava/lang/String;)Ljava/security/Provider;";
const NO_ALGORITHM: Builtin = Builtin::Crypto(crypto::Class::NoAlgorithm);

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match method.name {
        "<init>" | "engineRefresh" => {}
        "getConfiguration" | "setConfiguration" => {
            let global = match l.login_configuration {
                Some(global) => global,
                None => {
                    let slot = Value::Ref(l.classes.load_builtin(CFG));
                    let global = l.builtin_global(
                        "javax/security/auth/login/Configuration/configuration",
                        slot,
                    );
                    l.login_configuration = Some(global);
                    global
                }
            };
            if method.name == "getConfiguration" {
                c.extend([
                    W::GlobalGet(global),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(ty(ConfigImpl, l)),
                    W::GlobalSet(global),
                    W::End,
                    W::GlobalGet(global),
                ]);
            } else {
                l.publish_shared_object(0, c);
                c.extend([W::LocalGet(0), W::GlobalSet(global)]);
            }
        }
        "getInstance" => return instance(method.desc, class, l, c),
        "getProvider" | "getParameters" | "getType" => {
            if method.owner == Configuration {
                c.push(NIL)
            } else {
                field(
                    class,
                    match method.name {
                        "getProvider" => 0,
                        "getType" => 1,
                        _ => 2,
                    },
                    0,
                    c,
                )
            }
        }
        "refresh" if method.owner == Configuration => {}
        "refresh" | "getAppConfigurationEntry" => {
            let read = method.name == "getAppConfigurationEntry";
            field(class, 3, 0, c);
            c.extend([
                W::RefIsNull,
                W::If(if read {
                    BlockType::Result(PAYLOAD)
                } else {
                    BlockType::Empty
                }),
            ]);
            if read {
                c.push(NIL)
            }
            c.push(W::Else);
            field(class, 3, 0, c);
            if read {
                c.push(W::LocalGet(1))
            }
            let (name, desc) = if read {
                ("engineGetAppConfigurationEntry", ENTRIES)
            } else {
                ("engineRefresh", "()V")
            };
            let target = crate::java::classfile::MethodRef {
                class: ConfigSpi.name().into(),
                name: name.into(),
                descriptor: desc.into(),
            };
            // Configuration declares this SPI bridge in the same package as
            // ConfigurationSpi. Use its access context for protected dispatch.
            let caller = l.classes.load_builtin(CFG);
            c.extend([W::Call(l.virtual_call(caller, &target, false)?.0), W::End]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn instance<R: Read + Seek>(
    desc: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let named = desc.contains("Parameters;Ljava/lang/String;");
    let explicit = desc.contains("Parameters;Ljava/security/Provider;");
    let provider = if named || explicit { 3 } else { 2 };
    let spi = provider + 1;
    nonnull(0, l, c);
    if named || explicit {
        c.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
        throw(Builtin::IllegalArgumentException, l, c);
        c.push(W::End);
    }
    if named {
        c.extend([
            W::LocalGet(2),
            literal("", l),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalArgumentException, l, c);
        c.push(W::End);
    }
    if explicit {
        c.push(W::LocalGet(2))
    } else {
        c.extend([
            if named {
                W::LocalGet(2)
            } else {
                literal("SUN", l)
            },
            W::Call(static_call(class, SECURITY, "getProvider", LOOKUP, l)?),
        ]);
    }
    c.extend([W::LocalTee(provider), W::RefIsNull, W::If(BlockType::Empty)]);
    throw(
        if named {
            Builtin::Crypto(crypto::Class::NoProvider)
        } else {
            NO_ALGORITHM
        },
        l,
        c,
    );
    c.push(W::End);
    let sun = l
        .classes
        .load_builtin(Builtin::SecurityDomain(Security::SunProvider));
    c.push(W::LocalGet(provider));
    l.type_test(sun, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        literal("JavaLoginConfig", l),
        W::Call(virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(NO_ALGORITHM, l, c);
    c.extend([
        W::End,
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([
        W::End,
        W::Else,
        W::LocalGet(provider),
        literal("Configuration", l),
        W::LocalGet(0),
        W::Call(virtual_call(
            PROVIDER,
            "getService",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/security/Provider$Service;",
            l,
        )?),
        W::LocalTee(spi),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    throw(NO_ALGORITHM, l, c);
    c.extend([
        W::End,
        W::LocalGet(spi),
        W::LocalGet(1),
        W::Call(virtual_call(
            SERVICE,
            "newInstance",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(spi),
    ]);
    let base = l.classes.load_builtin(Builtin::Login(ConfigSpi));
    l.type_test(base, c);
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw(NO_ALGORITHM, l, c);
    c.extend([
        W::End,
        W::End,
        W::LocalGet(provider),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(spi),
        W::StructNew(ty(ConfigImpl, l)),
    ]);
    Ok(vec![PAYLOAD; 2])
}
