use super::*;
const AVAILABLE: &str = "(Ljava/beans/beancontext/BeanContextServiceAvailableEvent;)V";
const REVOKED: &str = "(Ljava/beans/beancontext/BeanContextServiceRevokedEvent;)V";
const GET_SERVICE: &str = "(Ljava/beans/beancontext/BeanContextChild;Ljava/lang/Object;Ljava/lang/Class;Ljava/lang/Object;Ljava/beans/beancontext/BeanContextServiceRevokedListener;)Ljava/lang/Object;";
const RELEASE: &str =
    "(Ljava/beans/beancontext/BeanContextChild;Ljava/lang/Object;Ljava/lang/Object;)V";
const PROVIDER_SELECTORS: &str =
    "(Ljava/beans/beancontext/BeanContextServices;Ljava/lang/Class;)Ljava/util/Iterator;";
const PROVIDER_GET: &str = "(Ljava/beans/beancontext/BeanContextServices;Ljava/lang/Object;Ljava/lang/Class;Ljava/lang/Object;)Ljava/lang/Object;";
const PROVIDER: Builtin = Builtin::BeanContext(ServiceProvider);
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Method(k, n, d, _) = m;
    if k == BCSSProxyServiceProvider {
        if n == "serviceRevoked" {
            field(class, 1, 0, c);
            c.extend([
                W::LocalGet(1),
                call(bean(ServiceRevokedListener), n, REVOKED, l)?,
            ]);
        } else {
            field(class, 0, 0, c);
            if n != "getCurrentServiceSelectors" {
                field(class, 1, 0, c)
            }
            c.push(W::LocalGet(2));
            if n != "getCurrentServiceSelectors" {
                c.push(W::LocalGet(3))
            }
            if n == "getService" {
                c.extend([W::LocalGet(4), W::LocalGet(0)])
            }
            c.push(call(
                bean(Services),
                n,
                match n {
                    "getService" => GET_SERVICE,
                    "releaseService" => RELEASE,
                    _ => "(Ljava/lang/Class;)Ljava/util/Iterator;",
                },
                l,
            )?);
        }
        return Ok(vec![]);
    }
    match n {
        "<init>" => {
            let args = d.matches(';').count() + d.matches('Z').count();
            let (_, init) = collections::constructor(
                class,
                bean(Support),
                &d.replace("BeanContextServices;", "BeanContext;"),
                l,
            )?;
            for i in 0..=args {
                c.push(W::LocalGet(i as u32))
            }
            c.push(W::Call(init))
        }
        "initialize" => {
            init_slot(
                class,
                PROVIDERS,
                Builtin::Collections(Coll::HashMap),
                1,
                l,
                c,
            )?;
            init_slot(class, LISTENERS, LIST, 1, l, c)?;
            init_slot(class, REQUESTS, LIST, 1, l, c)?;
            return Ok(vec![PAYLOAD]);
        }
        "getBeanContextServicesPeer" => field(class, PEER, 0, c),
        "createBCSChild" => c.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::StructNew(ty(BCSSChild, l)),
        ]),
        "createBCSSServiceProvider" => {
            c.extend([W::LocalGet(2), W::StructNew(ty(BCSSServiceProvider, l))])
        }
        "addBeanContextServicesListener" | "removeBeanContextServicesListener" => {
            listeners(class, LISTENERS, n, l, c)?
        }
        "hasService" => {
            nonnull(1, l, c);
            field(class, PROVIDERS, 0, c);
            c.extend([
                W::LocalGet(1),
                call(MAP, "containsKey", HAS, l)?,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
            ]);
            field(class, 12, 0, c);
            c.extend([
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            field(class, CONTEXT, 0, c);
            c.extend([W::LocalGet(1), call(bean(Services), n, d, l)?])
        }
        "addService" => {
            nonnull(1, l, c);
            nonnull(2, l, c);
            field(class, PROVIDERS, 0, c);
            c.extend([
                W::LocalGet(1),
                call(MAP, "containsKey", HAS, l)?,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            field(class, PROVIDERS, 0, c);
            c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                call(MAP, "put", PUT, l)?,
                W::Drop,
            ]);
            if d.ends_with("Z)Z") {
                c.extend([W::LocalGet(3), W::If(BlockType::Empty)])
            }
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                call(
                    bean(ServicesSupport),
                    "fireServiceAdded",
                    "(Ljava/lang/Class;)V",
                    l,
                )?,
            ]);
            if d.ends_with("Z)Z") {
                c.push(W::End)
            }
            c.push(W::I32Const(1))
        }
        "revokeService" => {
            nonnull(1, l, c);
            nonnull(2, l, c);
            field(class, PROVIDERS, 0, c);
            c.extend([
                W::LocalGet(1),
                call(MAP, "get", GET, l)?,
                W::LocalTee(4),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Return,
                W::End,
                W::LocalGet(4),
                W::LocalGet(2),
                W::RefEq,
                W::I32Eqz,
            ]);
            reject(Builtin::IllegalArgumentException, l, c);
            field(class, PROVIDERS, 0, c);
            c.extend([W::LocalGet(1), call(MAP, "remove", GET, l)?, W::Drop]);
            field(class, PEER, 0, c);
            c.extend([
                NIL,
                W::LocalGet(1),
                W::LocalGet(3),
                W::StructNew(ty(ServiceRevokedEvent, l)),
                W::LocalSet(4),
            ]);
            scan(class, n, 5, l, c)?;
            c.extend([
                W::LocalGet(0),
                W::LocalGet(4),
                call(bean(ServicesSupport), "fireServiceRevoked", REVOKED, l)?,
            ]);
            return Ok(vec![PAYLOAD; 3]);
        }
        "getCurrentServiceClasses" => {
            field(class, PROVIDERS, 0, c);
            c.extend([
                call(MAP, "keySet", "()Ljava/util/Set;", l)?,
                call(COLLECTION, "iterator", ITERATOR, l)?,
            ])
        }
        "getCurrentServiceSelectors" => {
            nonnull(1, l, c);
            field(class, PROVIDERS, 0, c);
            c.extend([
                W::LocalGet(1),
                call(MAP, "get", GET, l)?,
                W::LocalTee(2),
                W::RefIsNull,
                W::If(BlockType::Empty),
                NIL,
                W::Return,
                W::End,
                W::LocalGet(2),
            ]);
            field(class, PEER, 0, c);
            c.extend([W::LocalGet(1), call(PROVIDER, n, PROVIDER_SELECTORS, l)?]);
            return Ok(vec![PAYLOAD]);
        }
        "getService" | "releaseService" => {
            nonnull(1, l, c);
            nonnull(2, l, c);
            nonnull(3, l, c);
            field(class, CHILDREN, 0, c);
            c.extend([W::LocalGet(1), call(MAP, "containsKey", HAS, l)?, W::I32Eqz]);
            reject(Builtin::IllegalArgumentException, l, c);
            if n == "releaseService" {
                scan(class, n, 4, l, c)?;
                return Ok(vec![PAYLOAD; 2]);
            }
            nonnull(5, l, c);
            field(class, PROVIDERS, 0, c);
            c.extend([
                W::LocalGet(3),
                call(MAP, "get", GET, l)?,
                W::LocalTee(6),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            field(class, 12, 0, c);
            c.extend([
                W::LocalTee(6),
                W::RefIsNull,
                W::If(BlockType::Empty),
                NIL,
                W::Return,
                W::End,
                W::End,
                W::LocalGet(6),
            ]);
            field(class, PEER, 0, c);
            c.extend([
                W::LocalGet(2),
                W::LocalGet(3),
                W::LocalGet(4),
                call(PROVIDER, n, PROVIDER_GET, l)?,
                W::LocalTee(7),
                W::RefIsNull,
                W::If(BlockType::Empty),
                NIL,
                W::Return,
                W::End,
            ]);
            field(class, REQUESTS, 0, c);
            for i in [1, 2, 3, 5, 6, 7] {
                c.push(W::LocalGet(i))
            }
            c.extend([
                W::ArrayNewFixed {
                    array_type_index: l.classes.load("[Ljava/lang/Object;")?,
                    array_size: 6,
                },
                call(LIST, "add", HAS, l)?,
                W::Drop,
                W::LocalGet(7),
            ]);
            return Ok(vec![PAYLOAD; 2]);
        }
        "fireServiceAdded" | "fireServiceRevoked" | "serviceAvailable" | "serviceRevoked" => {
            let add = n.ends_with("Added") || n.ends_with("Available");
            let event = if add { AVAILABLE } else { REVOKED };
            if d.starts_with("(Ljava/lang/Class;") {
                c.push(W::LocalGet(0));
                field(class, PEER, 0, c);
                c.extend([NIL, W::LocalGet(1)]);
                if !add {
                    c.push(W::LocalGet(2))
                }
                c.extend([
                    W::StructNew(ty(
                        if add {
                            ServiceAvailableEvent
                        } else {
                            ServiceRevokedEvent
                        },
                        l,
                    )),
                    call(bean(ServicesSupport), n, event, l)?,
                ])
            } else {
                field(class, LISTENERS, 0, c);
                c.push(W::LocalSet(2));
                for_listener(
                    2,
                    3,
                    bean(if add {
                        ServicesListener
                    } else {
                        ServiceRevokedListener
                    }),
                    if add {
                        "serviceAvailable"
                    } else {
                        "serviceRevoked"
                    },
                    event,
                    1,
                    l,
                    c,
                )?;
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        "getChildBeanContextServicesListener" => {
            let t = l.classes.load_builtin(bean(ServicesListener));
            c.push(W::LocalGet(0));
            l.type_test(t, c);
            c.extend([
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(0),
                W::Else,
                NIL,
                W::End,
            ])
        }
        "childJustRemovedHook" => {
            scan(class, n, 3, l, c)?;
            return Ok(vec![PAYLOAD; 2]);
        }
        "releaseBeanContextResources" => set(class, 12, NIL, c),
        "initializeBeanContextResources" => {
            field(class, CONTEXT, 0, c);
            let t = l.classes.load_builtin(bean(Services));
            l.type_test(t, c);
            c.extend([W::If(BlockType::Empty), W::LocalGet(0), cast(class)]);
            field(class, CONTEXT, 0, c);
            field(class, PEER, 0, c);
            c.extend([
                W::StructNew(ty(BCSSProxyServiceProvider, l)),
                store(class, 12),
                W::End,
            ])
        }
        _ => unreachable!("{n}"),
    }
    Ok(vec![])
}
// A lease retains the original provider after a non-invalidating revocation.
fn scan<R: Read + Seek>(
    class: u32,
    n: &str,
    it: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let arr = l.classes.load("[Ljava/lang/Object;")?;
    let get = |idx, c: &mut Vec<W<'static>>| {
        c.extend([
            W::LocalGet(it + 1),
            cast(arr),
            W::I32Const(idx),
            W::ArrayGet(arr),
        ])
    };
    field(class, REQUESTS, 0, c);
    c.extend([
        call(LIST, "iterator", ITERATOR, l)?,
        W::LocalSet(it),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(it),
        call(ITER, "hasNext", "()Z", l)?,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(it),
        call(ITER, "next", "()Ljava/lang/Object;", l)?,
        W::LocalSet(it + 1),
    ]);
    if n == "revokeService" {
        get(2, c);
        c.extend([W::LocalGet(1), W::RefEq, W::I32Eqz, W::BrIf(0)]);
        get(3, c);
        c.extend([
            W::LocalGet(4),
            call(bean(ServiceRevokedListener), "serviceRevoked", REVOKED, l)?,
            W::LocalGet(3),
            W::I32Eqz,
            W::BrIf(0),
        ]);
    } else {
        get(0, c);
        c.extend([W::LocalGet(1), W::RefEq, W::I32Eqz, W::BrIf(0)]);
        if n == "releaseService" {
            for (i, j) in [(1, 2), (5, 3)] {
                get(i, c);
                c.extend([W::LocalGet(j), W::RefEq, W::I32Eqz, W::BrIf(0)])
            }
        }
        get(4, c);
        field(class, PEER, 0, c);
        get(1, c);
        get(5, c);
        c.push(call(
            PROVIDER,
            "releaseService",
            "(Ljava/beans/beancontext/BeanContextServices;Ljava/lang/Object;Ljava/lang/Object;)V",
            l,
        )?)
    }
    c.extend([
        W::LocalGet(it),
        call(ITER, "remove", "()V", l)?,
        W::Br(if n == "releaseService" { 1 } else { 0 }),
        W::End,
        W::End,
    ]);
    Ok(())
}
