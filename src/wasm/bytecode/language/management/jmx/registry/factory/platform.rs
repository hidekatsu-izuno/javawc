//! Adapt local platform beans to the JMX attribute API. Attribute metadata
//! and dispatch come from the same release-filtered management signatures.
use super::*;
use crate::wasm::bytecode::language::management::Method as Managed;

struct Bean {
    name: &'static str,
    implementation: Management,
    reported: &'static str,
}

fn beans(release: u16) -> [Bean; 9] {
    [
        Bean {
            name: "PlatformLogging",
            implementation: Management::PlatformLoggingBean,
            reported: "sun.management.ManagementFactoryHelper$PlatformLoggingImpl",
        },
        Bean {
            name: "ClassLoading",
            implementation: Management::ClassLoadingBean,
            reported: "sun.management.ClassLoadingImpl",
        },
        Bean {
            name: "Compilation",
            implementation: Management::CompilationBean,
            reported: "sun.management.CompilationImpl",
        },
        Bean {
            name: "Runtime",
            implementation: Management::RuntimeBean,
            reported: "sun.management.RuntimeImpl",
        },
        Bean {
            name: "OperatingSystem",
            implementation: Management::Bean,
            reported: if release == 8 {
                "sun.management.OperatingSystemImpl"
            } else {
                "com.sun.management.internal.OperatingSystemImpl"
            },
        },
        Bean {
            name: "Thread",
            implementation: Management::ThreadBean,
            reported: if release == 8 {
                "sun.management.ThreadImpl"
            } else {
                "com.sun.management.internal.HotSpotThreadImpl"
            },
        },
        Bean {
            name: "GarbageCollector",
            implementation: Management::CollectorBean,
            reported: if release == 8 {
                "sun.management.GarbageCollectorImpl"
            } else {
                "com.sun.management.internal.GarbageCollectorExtImpl"
            },
        },
        Bean {
            name: "BufferPool",
            implementation: Management::BufferPoolBean,
            reported: "javawc.internal.BufferPoolMXBean",
        },
        Bean {
            name: "MemoryPool",
            implementation: Management::MemoryPoolBean,
            reported: "sun.management.MemoryPoolImpl",
        },
    ]
}

pub(super) fn register<R: Read + Seek>(
    caller: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const ITER: u32 = 5;
    for bean in beans(l.classes.target_release()) {
        let kind = bean.name;
        let group = matches!(
            bean.implementation,
            Management::CollectorBean | Management::MemoryPoolBean | Management::BufferPoolBean
        );
        if bean.implementation == Management::PlatformLoggingBean {
            crate::wasm::bytecode::language::management::platform_logging::singleton(l, c);
        } else if group {
            let list = Builtin::Collections(collections::Class::List);
            if bean.implementation == Management::BufferPoolBean {
                crate::wasm::bytecode::language::management::buffer_pool::list(caller, ITER, l, c)?;
            } else {
                c.push(W::Call(static_method(caller, FACTORY, &format!("get{kind}MXBeans"), "()Ljava/util/List;", l)?));
            }
            c.extend([
                W::Call(virtual_call(list, "iterator", "()Ljava/util/Iterator;", l)?),
                W::LocalSet(ITER),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(ITER),
                W::Call(virtual_call(ITERATOR, "hasNext", "()Z", l)?),
                W::I32Eqz,
                W::BrIf(1),
                W::LocalGet(ITER),
                W::Call(virtual_call(ITERATOR, "next", ITEM, l)?),
            ]);
        } else {
            c.push(W::Call(static_method(
                caller,
                FACTORY,
                &format!("get{kind}MXBean"),
                &format!("()Ljava/lang/management/{kind}MXBean;"),
                l,
            )?));
        }
        let target = Builtin::Language(Language::Management(Management::Platform));
        c.extend([
            W::LocalTee(0),
            W::Call(virtual_call(
                target,
                "getObjectName",
                "()Ljavax/management/ObjectName;",
                l,
            )?),
            W::LocalSet(4),
            W::LocalGet(1),
            W::LocalGet(4),
            W::LocalGet(0),
            W::LocalGet(4),
            W::Call(word(bean.reported, l)),
            W::StructNew(l.builtin_instance(builtin(Instance))),
            W::RefNull(NULL_REF),
            W::LocalGet(0),
            W::StructNew(l.builtin_instance(builtin(PlatformAdapter))),
            W::StructNew(l.builtin_instance(builtin(Record))),
            W::Call(virtual_call(MAP, "put", PUT, l)?),
            W::Drop,
        ]);
        if group {
            c.extend([W::Br(0), W::End, W::End]);
        }
    }
    // Account for all platform registrations before application notifications.
    let server = l.classes.load_builtin(SERVER);
    c.extend([
        W::LocalGet(3),
        cast(server),
        W::LocalGet(1),
        W::Call(virtual_call(MAP, "size", "()I", l)?),
        W::I64ExtendI32U,
        W::StructSet {
            struct_type_index: server,
            field_index: DELEGATE_SEQUENCE,
        },
    ]);
    Ok(())
}

struct Property {
    owner: Builtin,
    name: &'static str,
    getter: &'static str,
    descriptor: &'static str,
    ty: &'static str,
    writable: bool,
}
fn properties(bean: Management, release: u16) -> Vec<Property> {
    let mut result = Vec::new();
    for &owner in bean.interfaces() {
        let Builtin::Language(Language::Management(contract)) = owner else {
            continue;
        };
        result.extend(properties(contract, release));
        result.extend(
            Managed::signatures(contract).filter_map(|(getter, descriptor)| {
                let result = descriptor.strip_prefix("()")?;
                let name = getter
                    .strip_prefix("get")
                    .or_else(|| getter.strip_prefix("is"))?;
                if Managed::find(contract, getter, descriptor)?.since() > release {
                    return None;
                }
                let ty = match result {
                    "Ljava/lang/String;" => "java.lang.String",
                    "Ljavax/management/ObjectName;" => "javax.management.ObjectName",
                    "[J" => "[J",
                    "[Ljava/lang/String;" => "[Ljava.lang.String;",
                    "Ljava/lang/management/MemoryType;" => "java.lang.String",
                    "Ljava/lang/management/MemoryUsage;" => {
                        "javax.management.openmbean.CompositeData"
                    }
                    "Ljava/util/List;" if matches!(name, "InputArguments" | "LoggerNames") => {
                        "[Ljava.lang.String;"
                    }
                    "Ljava/util/Map;" if name == "SystemProperties" => {
                        "javax.management.openmbean.TabularData"
                    }
                    _ if result.len() == 1 => Primitive::of(result.as_bytes()[0])?.name(),
                    _ => return None,
                };
                let writable = matches!(result, "Z" | "J")
                    && Managed::find(contract, &format!("set{name}"), &format!("({result})V"))
                        .is_some_and(|m| m.since() <= release);
                Some(Property {
                    owner,
                    name,
                    getter,
                    descriptor,
                    ty,
                    writable,
                })
            }),
        );
    }
    result
}

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if !matches!(method, Method::Get | Method::Set | Method::Info) {
        return Ok(());
    }
    let release = l.classes.target_release();
    let access = matches!(method, Method::Get | Method::Set);
    if access {
        c.push(W::Block(BlockType::Empty));
        exceptions::open_catch(c);
    }
    for bean in beans(release) {
        let target = Builtin::Language(Language::Management(bean.implementation));
        let props = properties(bean.implementation, release);
        field(class, 0, 0, c);
        c.extend([
            W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(target))),
            W::If(BlockType::Empty),
        ]);
        match method {
            Method::Info => {
                let attrs: Vec<_> = props
                    .iter()
                    .map(|p| (p.name, p.ty, p.writable, p.getter.starts_with("is")))
                    .collect();
                metadata(bean.reported, &attrs, Some(bean.implementation), l, c)?;
                c.push(W::Return);
            }
            Method::Get => {
                for prop in props {
                    equals(1, prop.name, l, c)?;
                    field(class, 0, 0, c);
                    c.push(W::Call(virtual_call(
                        prop.owner,
                        prop.getter,
                        prop.descriptor,
                        l,
                    )?));
                    if prop.descriptor.len() == 3
                        && let Some(ty) = Primitive::of(prop.descriptor.as_bytes()[2])
                    {
                        c.push(W::Call(static_method(
                            class,
                            Builtin::Wrapper(ty),
                            "valueOf",
                            &ty.factory_descriptor(),
                            l,
                        )?));
                    } else if prop.descriptor == "()Ljava/lang/management/MemoryType;" {
                        c.push(W::Call(virtual_call(Builtin::Enum, "name", STR, l)?));
                    } else if prop.descriptor == "()Ljava/lang/management/MemoryUsage;" {
                        super::usage::convert(l, c);
                    } else if prop.name == "SystemProperties" {
                        super::properties::table(class, l, c)?;
                    } else if matches!(prop.name, "InputArguments" | "LoggerNames") {
                        let list = Builtin::Collections(collections::Class::List);
                        c.extend([
                            W::ArrayNewFixed {
                                array_type_index: l.classes.load("[Ljava/lang/String;")?,
                                array_size: 0,
                            },
                            W::Call(virtual_call(
                                list,
                                "toArray",
                                "([Ljava/lang/Object;)[Ljava/lang/Object;",
                                l,
                            )?),
                        ]);
                    }
                    c.extend([W::Return, W::End]);
                }
            }
            Method::Set => {
                for prop in props.iter().filter(|p| p.writable) {
                    let attr = l.classes.load_builtin(builtin(Attribute));
                    field(attr, 0, 1, c);
                    c.push(W::LocalSet(2));
                    equals(2, prop.name, l, c)?;
                    let (primitive, unbox, setter) = match prop.descriptor {
                        "()Z" => (Primitive::Boolean, "booleanValue", "(Z)V"),
                        "()J" => (Primitive::Long, "longValue", "(J)V"),
                        _ => unreachable!("platform setter"),
                    };
                    let wrapper = Builtin::Wrapper(primitive);
                    field(attr, 1, 1, c);
                    c.push(W::LocalTee(2));
                    let ty = l.classes.load_builtin(wrapper);
                    l.type_test(ty, c);
                    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                    c.extend(exceptions::throw_new(
                        l.exception(builtin(InvalidAttribute)),
                    ));
                    c.push(W::End);
                    field(class, 0, 0, c);
                    c.extend([
                        W::LocalGet(2),
                        W::Call(virtual_call(wrapper, unbox, prop.descriptor, l)?),
                        W::Call(virtual_call(
                            prop.owner,
                            &format!("set{}", prop.name),
                            setter,
                            l,
                        )?),
                        W::Return,
                        W::End,
                    ]);
                }
            }
            _ => unreachable!(),
        }
        if !matches!(method, Method::Info) {
            c.extend(exceptions::throw_new(
                l.exception(builtin(AttributeNotFound)),
            ));
        }
        c.push(W::End);
    }
    if access {
        // Fall through to the separate MemoryMXBean and delegate handlers.
        c.push(W::Br(2));
        exceptions::close_catch(c);
        standard::attribute_failure(class, l, c)?;
        c.push(W::End);
    }
    Ok(())
}
