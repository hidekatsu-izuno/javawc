//! Resolve the management interface in the archive, retaining only its public
//! methods. Application code is called through interface dispatch, including
//! overrides in subclasses. There is no reflective scan at registration time.
use super::factory::Method as Action;
use super::*;
use crate::{
    java::classfile::{BRIDGE, INTERFACE, PUBLIC, STATIC},
    wasm::bytecode::{
        documents::cast,
        reflection::{InvokeHelper, Type},
    },
};
use std::collections::{BTreeMap, BTreeSet};
mod constructors;
use super::super::monitor::Class as MonitorClass;
use super::super::relation::Class as RelationClass;
const OPTIONAL_BEANS: &[(Class, Class)] = &[
    (
        Monitor(MonitorClass::CounterMonitor),
        Monitor(MonitorClass::CounterMonitorMBean),
    ),
    (
        Monitor(MonitorClass::GaugeMonitor),
        Monitor(MonitorClass::GaugeMonitorMBean),
    ),
    (
        Monitor(MonitorClass::StringMonitor),
        Monitor(MonitorClass::StringMonitorMBean),
    ),
    (
        Relation(RelationClass::RelationSupport),
        Relation(RelationClass::RelationSupportMBean),
    ),
    (
        Relation(RelationClass::RelationService),
        Relation(RelationClass::RelationServiceMBean),
    ),
];

const NULL: W<'static> = W::RefNull(NULL_REF);
const OBJECTS: &str = "[Ljava/lang/Object;";
const STRINGS: &str = "[Ljava/lang/String;";

struct Member {
    thread_array: Option<bool>,
    reference: MethodRef,
    params: Vec<Type>,
    result: Type,
}

#[derive(Default)]
struct Property {
    read: Option<Member>,
    write: Option<Member>,
}

#[derive(Default)]
struct Contract {
    api: u32,
    attributes: BTreeMap<String, Property>,
    operations: Vec<Member>,
    invalid: bool,
}

impl Contract {
    fn add<R: Read + Seek>(&mut self, reference: MethodRef, l: &mut Linker<R>) -> Result<()> {
        let mut desc = reference
            .descriptor
            .strip_prefix('(')
            .context("management method descriptor")?;
        let mut params = vec![];
        while !desc.starts_with(')') {
            params.push(Type::parse(&mut desc, l)?);
        }
        desc = &desc[1..];
        let result = Type::parse(&mut desc, l)?;
        let name = reference.name.clone();
        let member = Member {
            thread_array: None,
            reference,
            params,
            result,
        };
        let void = result == Type::Primitive(Primitive::Void);
        let getter = if member.params.is_empty() && !void {
            name.strip_prefix("get").or_else(|| {
                name.strip_prefix("is")
                    .filter(|_| result == Type::Primitive(Primitive::Boolean))
            })
        } else {
            None
        };
        if let Some(key) = getter.filter(|k| !k.is_empty()) {
            let attr = self.attributes.entry(key.into()).or_default();
            self.invalid |= attr.read.is_some()
                || attr
                    .write
                    .as_ref()
                    .is_some_and(|write| write.params[0] != result);
            attr.read = Some(member);
        } else if let Some(key) = name
            .strip_prefix("set")
            .filter(|k| !k.is_empty() && void && member.params.len() == 1)
        {
            let attr = self.attributes.entry(key.into()).or_default();
            self.invalid |= attr.write.is_some()
                || attr
                    .read
                    .as_ref()
                    .is_some_and(|read| read.result != member.params[0]);
            attr.write = Some(member);
        } else {
            self.operations.push(member);
        }
        Ok(())
    }
}

// Avoid linking standard dispatch into small DynamicMBean-only archives.
// Keep the general path for split images, reflection and unknown definitions.
pub(super) fn possible<R: Read + Seek>(l: &mut Linker<R>) -> bool {
    if !l.classes.archive_linkage_enabled() || crate::wasm::split::enabled() {
        return true;
    }
    let names = l.classes.classpath_class_names();
    if names.is_empty() || names.len() > 128 || names.iter().any(|n| n.ends_with("MBean")) {
        return true;
    }
    names.iter().any(|name| {
        l.classes.bean_file(name).is_none_or(|file| {
            file.may_instantiate_any(&[
                builtin(Timer).name(),
                MonitorClass::CounterMonitor.name(),
                MonitorClass::GaugeMonitor.name(),
                MonitorClass::StringMonitor.name(),
                RelationClass::RelationService.name(),
                RelationClass::RelationSupport.name(),
                builtin(ConnectorServer).name(),
                "java/util/ServiceLoader",
                "java/beans/Beans",
                "java/io/ObjectInputStream",
            ])
        })
    })
}

fn contracts<R: Read + Seek>(l: &mut Linker<R>, explicit: bool) -> Result<Vec<(u32, Contract)>> {
    let mut result = Vec::new();
    let mut names = l.classes.classpath_class_names();
    names.sort();
    // Wrappers may expose an interface with any name. Include class constants
    // from wrapper call sites without pulling all interfaces of a WAR into Wasm.
    let mut selected = BTreeSet::new();
    if explicit {
        for name in &names {
            let Some(file) = l.classes.bean_file(name) else {
                continue;
            };
            if file.may_instantiate_any(&[StandardBean.name(), EmitterBean.name()]) {
                selected.extend(file.referenced_classes());
            }
        }
    }
    for interface in &names {
        let base = if explicit {
            if !(interface.ends_with("MBean")
                || interface.ends_with("MXBean")
                || selected.contains(interface))
            {
                continue;
            }
            interface.as_str()
        } else {
            let Some(base) = interface.strip_suffix("MBean") else {
                continue;
            };
            if names.binary_search_by(|n| n.as_str().cmp(base)).is_err() {
                continue;
            }
            base
        };
        let Some(file) = l.classes.bean_file(interface) else {
            continue;
        };
        if file.access & (PUBLIC | INTERFACE) != (PUBLIC | INTERFACE) {
            continue;
        }
        let (Ok(owner), Ok(api)) = (l.classes.load(base), l.classes.load(interface)) else {
            continue;
        };
        if !explicit && (!l.classes.is_assignable(owner, api) || l.classes.is_interface(owner)) {
            continue;
        }
        let mut contract = Contract {
            api,
            ..Contract::default()
        };
        let mut seen = BTreeSet::new();
        let mut interfaces = vec![api];
        interfaces.extend(l.classes.superinterfaces(api));
        for parent in interfaces {
            let Some(file) = l.classes.file(parent) else {
                continue;
            };
            for method in &file.methods {
                if method.access & (PUBLIC | STATIC | BRIDGE) != PUBLIC {
                    continue;
                }
                if !seen.insert((method.name.clone(), method.descriptor.clone())) {
                    continue;
                }
                contract.add(
                    MethodRef {
                        class: file.name.clone(),
                        name: method.name.clone(),
                        descriptor: method.descriptor.clone(),
                    },
                    l,
                )?;
            }
        }
        result.push((owner, contract));
    }
    let mut builtins = vec![(Timer, TimerMBean), (ConnectorServer, ConnectorServerMBean)];
    // bean_file may decompress and parse a class. Check all optional beans
    // during the same visit, and stop once every contract is needed.
    let mut needed = [false; OPTIONAL_BEANS.len()];
    for (slot, &(bean, _)) in needed.iter_mut().zip(OPTIONAL_BEANS) {
        *slot = l.classes.loaded(bean.name()).is_some();
    }
    for name in &names {
        if needed.iter().all(|&found| found) {
            break;
        }
        let Some(file) = l.classes.bean_file(name) else {
            needed.fill(true);
            break;
        };
        for (slot, &(bean, _)) in needed.iter_mut().zip(OPTIONAL_BEANS) {
            *slot = *slot || file.may_instantiate_any(&[bean.name()]);
        }
    }
    for (found, &(bean, api)) in needed.into_iter().zip(OPTIONAL_BEANS) {
        if found {
            builtins.push((bean, api));
        }
    }
    for (owner, api) in builtins {
        let mut contract = Contract {
            api: l.classes.load_builtin(builtin(api)),
            ..Contract::default()
        };
        let inherited = match api {
            Monitor(_) => Some(Monitor(MonitorClass::MonitorMBean)),
            Relation(RelationClass::RelationSupportMBean) => {
                Some(Relation(RelationClass::Relation))
            }
            _ => None,
        };
        for api in [Some(api), inherited].into_iter().flatten() {
            for (name, descriptor) in
                super::super::Method::signatures(super::super::Management::Jmx(api))
            {
                contract.add(
                    MethodRef {
                        class: builtin(api).name().into(),
                        name: name.into(),
                        descriptor: descriptor.into(),
                    },
                    l,
                )?;
            }
        }
        result.push((l.classes.load_builtin(builtin(owner)), contract));
    }
    // Prefer the closest management interface in the superclass chain.
    result.sort_by_key(|(owner, _)| std::cmp::Reverse(l.classes.ancestors(*owner).count()));
    Ok(result)
}

fn type_name<R: Read + Seek>(ty: Type, l: &Linker<R>) -> String {
    match ty {
        Type::Reference(id) => l.classes.binary_name(id),
        Type::Primitive(p) => p.name().into(),
    }
}

fn info<R: Read + Seek>(
    contract: &Contract,
    receiver: u32,
    wrapper: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(KEY),
        W::Call(word(
            "Information on the management interface of the MBean",
            l,
        )),
    ]);
    for (name, property) in &contract.attributes {
        let ty = property
            .read
            .as_ref()
            .map(|m| m.result)
            .unwrap_or_else(|| property.write.as_ref().unwrap().params[0]);
        let is = property
            .read
            .as_ref()
            .is_some_and(|m| m.reference.name.starts_with("is"));
        c.extend([
            W::Call(word(name, l)),
            W::Call(word("Attribute exposed for management", l)),
            W::RefNull(NULL_REF),
            W::Call(word(&type_name(ty, l), l)),
            W::I32Const(property.read.is_some() as i32),
            W::I32Const(property.write.is_some() as i32),
            W::I32Const(is as i32),
            W::StructNew(l.builtin_instance(builtin(AttributeInfo))),
        ]);
    }
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljavax/management/MBeanAttributeInfo;")?,
            array_size: contract.attributes.len() as u32,
        },
        W::LocalGet(CONSTRUCTORS),
    ]);
    operations(&contract.operations, l, c)?;
    c.extend([W::LocalGet(receiver)]);
    let broadcaster = builtin(NotificationBroadcaster);
    let ty = l.classes.load_builtin(broadcaster);
    l.type_test(ty, c);
    c.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(receiver),
        W::Call(virtual_call(
            broadcaster,
            "getNotificationInfo",
            "()[Ljavax/management/MBeanNotificationInfo;",
            l,
        )?),
        W::Else,
        NULL,
        W::End,
        // The three standard descriptor values are strings, including both flags.
        W::Call(word("immutableInfo", l)),
        W::Call(word("interfaceClassName", l)),
        W::Call(word("mxbean", l)),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/String;")?,
            array_size: 3,
        },
        W::LocalGet(IMMUTABLE),
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("true", l)),
        W::Else,
        W::Call(word("false", l)),
        W::End,
        W::Call(word(&l.classes.binary_name(contract.api), l)),
    ]);
    if let Some(id) = wrapper {
        field(id, 3, 0, c);
        c.extend([
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word("true", l)),
            W::Else,
            W::Call(word("false", l)),
            W::End,
        ]);
    } else {
        c.push(W::Call(word("false", l)));
    }
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: 3,
        },
        W::I32Const(0),
        W::StructNew(l.builtin_instance(builtin(ImmutableDescriptor))),
        W::StructNew(l.builtin_instance(builtin(Info))),
    ]);
    c.push(if wrapper.is_some() {
        W::Br(1)
    } else {
        W::Return
    });
    Ok(())
}

// Locals follow the receiver and the largest DynamicMBean signature (invoke).
const BEAN: u32 = 4;
const KEY: u32 = 5;
const CAUSE: u32 = 6;
// The metadata path never invokes a managed method.
const CONSTRUCTORS: u32 = CAUSE;
const WRAPPER: u32 = 7;
const ENTERED: u32 = 8;
const IMMUTABLE: u32 = ENTERED;

pub(super) fn emit<R: Read + Seek>(
    action: Action,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let params = match action {
        Action::Get | Action::Set => 2,
        Action::Info => 1,
        Action::Invoke => 4,
        _ => unreachable!(),
    };
    let mut locals = vec![PAYLOAD; (ENTERED - params) as usize];
    locals.push(ValType::I32);
    field(class, 0, 0, c);
    c.push(W::LocalSet(BEAN));
    if !matches!(action, Action::Info) {
        c.push(W::LocalGet(1));
        if matches!(action, Action::Set) {
            c.push(W::Call(virtual_call(
                builtin(Attribute),
                "getName",
                STR,
                l,
            )?));
        }
        c.push(W::LocalSet(KEY));
    }
    let explicit = l.classes.builtin(class) == Some(builtin(StandardBean));
    let contracts = contracts(l, explicit)?;
    if matches!(action, Action::Info) {
        if explicit {
            super::super::standard::cached(class, WRAPPER, l, c)?;
        }
        c.extend([
            W::LocalGet(BEAN),
            W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::Call(virtual_call(Builtin::Class, "getName", STR, l)?),
            W::LocalSet(KEY),
        ]);
        let broadcaster = l.classes.load_builtin(builtin(NotificationBroadcaster));
        c.push(W::LocalGet(BEAN));
        l.type_test(broadcaster, c);
        c.extend([W::I32Eqz, W::LocalSet(IMMUTABLE)]);
        constructors::emit(&contracts, l, c)?;
        if explicit {
            c.extend([
                W::I32Const(1),
                W::LocalSet(IMMUTABLE),
                W::Block(BlockType::Result(PAYLOAD)),
            ]);
        }
    }
    for (owner, contract) in contracts {
        if explicit {
            field(class, 1, 0, c);
            c.extend([W::Call(l.class_mirror(contract.api).1), W::RefEq]);
        } else {
            c.push(W::LocalGet(BEAN));
            l.type_test(owner, c);
        }
        c.push(W::If(BlockType::Empty));
        if contract.invalid {
            c.extend(exceptions::throw_new(l.exception(builtin(NotCompliant))));
        } else if matches!(action, Action::Info) {
            info(
                &contract,
                if explicit { 0 } else { BEAN },
                explicit.then_some(class),
                l,
                c,
            )?;
        } else {
            if matches!(action, Action::Invoke) {
                for method in &contract.operations {
                    dispatch(action, class, &method.reference.name, method, l, c)?;
                }
                c.extend([
                    W::StructNewDefault(l.exception(Builtin::NoSuchMethodException)),
                    W::LocalSet(CAUSE),
                ]);
                wrap(class, ReflectionException, "(Ljava/lang/Exception;)V", l, c)?;
            } else {
                for (name, attr) in &contract.attributes {
                    if let Some(method) = if matches!(action, Action::Get) {
                        &attr.read
                    } else {
                        &attr.write
                    } {
                        dispatch(action, class, name, method, l, c)?;
                    }
                }
                exceptions::throw_new_with_message(
                    l.exception(builtin(AttributeNotFound)),
                    W::LocalGet(KEY),
                    c,
                );
            }
        }
        c.push(W::End);
    }
    c.extend(exceptions::throw_new(l.exception(builtin(NotCompliant))));
    if explicit && matches!(action, Action::Info) {
        c.push(W::End);
        super::super::standard::customize(class, WRAPPER, ENTERED + 1, l, c)?;
        locals.extend([
            PAYLOAD,
            ValType::I32,
            PAYLOAD,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
        ]);
    }
    Ok(locals)
}

fn wrap<R: Read + Seek>(
    class: u32,
    kind: Class,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    allocate(class, builtin(kind), desc, &[CAUSE], WRAPPER, l, c)?;
    c.push(W::Throw(TAG));
    Ok(())
}

fn dispatch<R: Read + Seek>(
    action: Action,
    class: u32,
    key: &str,
    m: &Member,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
    c.extend([
        W::Block(BlockType::Empty),
        W::Call(word(key, l)),
        W::LocalGet(KEY),
        W::Call(equals),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    let invoke = matches!(action, Action::Invoke);
    if invoke {
        let strings = l.classes.load(STRINGS)?;
        c.extend([
            W::LocalGet(3),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
            W::LocalGet(3),
            cast(strings),
            W::ArrayLen,
            W::End,
            W::I32Const(m.params.len() as i32),
            W::I32Ne,
            W::BrIf(0),
        ]);
        for (index, &ty) in m.params.iter().enumerate() {
            c.extend([
                W::Call(word(&type_name(ty, l), l)),
                W::LocalGet(3),
                cast(strings),
                W::I32Const(index as i32),
                W::ArrayGet(strings),
                W::Call(equals),
                W::I32Eqz,
                W::BrIf(0),
            ]);
        }
    }
    exceptions::open_catch(c);
    if invoke {
        c.extend([
            W::LocalGet(2),
            W::I32Const(m.params.len() as i32),
            W::Call(l.reflect_helper(InvokeHelper::Arity)),
        ]);
    }
    c.push(W::LocalGet(BEAN));
    for (index, &ty) in m.params.iter().enumerate() {
        if invoke {
            let objects = l.classes.load(OBJECTS)?;
            c.extend([
                W::LocalGet(2),
                cast(objects),
                W::I32Const(index as i32),
                W::ArrayGet(objects),
            ]);
        } else {
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(builtin(Attribute), "getValue", ITEM, l)?),
            ]);
        }
        c.push(W::Call(l.reflect_helper(InvokeHelper::Argument(ty))));
    }
    let target = if m.reference.class == Management::ThreadBean.name() {
        // OpenJDK 8 exposes the depth overloads only through the extended bean.
        let owner = l.classes.load(&m.reference.class)?;
        l.special_call(owner, &m.reference, false)?.0
    } else {
        l.virtual_call(class, &m.reference, true)?.0
    };
    c.extend([W::I32Const(1), W::LocalSet(ENTERED), W::Call(target)]);
    if let Some(array) = m.thread_array {
        use crate::wasm::bytecode::language::management::open_data::{Mapping, Shape};
        c.push(W::Call(l.management_data(if array {
            Mapping::Array(Shape::Thread)
        } else {
            Mapping::Value(Shape::Thread)
        })));
    }
    if let Type::Primitive(ty) = m.result {
        if ty == Primitive::Void {
            if invoke {
                c.push(NULL);
            }
        } else {
            c.push(W::Call(l.wrapper_factory(ty)));
        }
    }
    c.push(W::Return);
    exceptions::close_catch(c);
    c.extend([
        W::LocalSet(CAUSE),
        W::LocalGet(ENTERED),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    if invoke {
        wrap(class, ReflectionException, "(Ljava/lang/Exception;)V", l, c)?;
    } else {
        c.extend(exceptions::throw_new(
            l.exception(builtin(InvalidAttribute)),
        ));
    }
    c.push(W::End);
    management_failure(class, true, l, c)?;
    c.push(W::End);
    Ok(())
}

pub(super) const SET_LOCALS: usize = WRAPPER as usize - 1;

pub(super) fn attribute_failure<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::LocalSet(CAUSE));
    management_failure(class, false, l, c)
}

fn management_failure<R: Read + Seek>(
    class: u32,
    wrap_checked: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for (base, wrapper, desc) in [
        (
            Builtin::RuntimeException,
            RuntimeMBeanException,
            "(Ljava/lang/RuntimeException;)V",
        ),
        (
            Builtin::Error,
            RuntimeErrorException,
            "(Ljava/lang/Error;)V",
        ),
        (
            Builtin::Exception,
            MBeanException,
            "(Ljava/lang/Exception;)V",
        ),
    ] {
        if !wrap_checked && base == Builtin::Exception {
            // Attribute validation already produced a checked JMX exception.
            continue;
        }
        let ty = l.classes.load_builtin(base);
        c.push(W::LocalGet(CAUSE));
        l.type_test(ty, c);
        c.push(W::If(BlockType::Empty));
        wrap(class, wrapper, desc, l, c)?;
        c.push(W::End);
    }
    c.extend([W::LocalGet(CAUSE), W::Throw(TAG)]);
    Ok(())
}

// Select and validate the interface before publishing a new implementation.
pub(in crate::wasm::bytecode::language::management::jmx) fn select<R: Read + Seek>(
    bean: u32,
    api: u32,
    mx: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let error = if mx.is_some() {
        Builtin::IllegalArgumentException
    } else {
        builtin(NotCompliant)
    };
    let explicit = contracts(l, true)?;
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(api),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    if let Some(mx) = mx {
        c.extend([W::LocalGet(mx), W::If(BlockType::Empty)]);
        for (_, contract) in explicit.iter().filter(|(_, x)| !x.invalid) {
            let ty = contract.api;
            c.push(W::LocalGet(bean));
            l.type_test(ty, c);
            c.extend([
                W::If(BlockType::Empty),
                W::Call(l.class_mirror(ty).1),
                W::Call(crate::wasm::bytecode::instant::static_call(
                    ty,
                    builtin(JmxApi),
                    "isMXBeanInterface",
                    "(Ljava/lang/Class;)Z",
                    l,
                )?),
                W::If(BlockType::Empty),
                W::Call(l.class_mirror(ty).1),
                W::LocalSet(api),
                W::Br(4),
                W::End,
                W::End,
            ]);
        }
        c.extend(exceptions::throw_new(l.exception(error)));
        c.push(W::End);
    }
    for (owner, contract) in contracts(l, false)? {
        c.push(W::LocalGet(bean));
        l.type_test(owner, c);
        c.push(W::If(BlockType::Empty));
        if contract.invalid {
            c.extend(exceptions::throw_new(l.exception(error)));
        } else {
            c.extend([
                W::Call(l.class_mirror(contract.api).1),
                W::LocalSet(api),
                W::Br(2),
            ]);
        }
        c.push(W::End);
    }
    c.push(W::Else);
    for (_, contract) in explicit.into_iter().filter(|(_, x)| !x.invalid) {
        c.extend([
            W::LocalGet(api),
            W::Call(l.class_mirror(contract.api).1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(bean),
        ]);
        l.type_test(contract.api, c);
        c.extend([W::BrIf(2), W::End]);
    }
    c.push(W::End);
    c.extend(exceptions::throw_new(l.exception(error)));
    c.push(W::End);
    Ok(())
}

fn operations<R: Read + Seek>(
    members: &[Member],
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for method in members {
        c.extend([
            W::Call(word(&method.reference.name, l)),
            W::Call(word("Operation exposed for management", l)),
            W::RefNull(NULL_REF),
        ]);
        for (i, &param) in method.params.iter().enumerate() {
            c.extend([
                W::Call(word(&format!("p{}", i + 1), l)),
                W::Call(word("", l)),
                W::RefNull(NULL_REF),
                W::Call(word(&type_name(param, l), l)),
                W::StructNew(l.builtin_instance(builtin(ParameterInfo))),
            ]);
        }
        c.extend([
            W::ArrayNewFixed {
                array_type_index: l.classes.load("[Ljavax/management/MBeanParameterInfo;")?,
                array_size: method.params.len() as u32,
            },
            W::Call(word(&type_name(method.result, l), l)),
            W::I32Const(3),
            W::StructNew(l.builtin_instance(builtin(OperationInfo))),
        ]);
    }
    c.extend([W::ArrayNewFixed {
        array_type_index: l.classes.load("[Ljavax/management/MBeanOperationInfo;")?,
        array_size: members.len() as u32,
    }]);
    Ok(())
}

use crate::wasm::bytecode::language::management::{Class as Management, Method as Managed};

// Keep the operation table used by MBeanInfo and invoke identical. The
// ThreadInfo results require a separate conversion to CompositeData.
fn platform_operations<R: Read + Seek>(bean: Management, l: &mut Linker<R>) -> Result<Vec<Member>> {
    let contract = match bean {
        Management::ThreadBean => Management::ThreadContract,
        Management::MemoryPoolBean => Management::MemoryPoolContract,
        Management::MemoryBean => Management::MemoryContract,
        Management::PlatformLoggingBean => Management::PlatformLoggingContract,
        _ => return Ok(Vec::new()),
    };
    let mut methods = Contract::default();
    for (name, descriptor) in Managed::signatures(contract) {
        let thread = matches!(name, "getThreadInfo" | "dumpAllThreads");
        let owner = if Managed::find(contract, name, descriptor)
            .is_some_and(|m| m.since() <= l.classes.target_release())
        {
            contract
        } else if thread && l.classes.target_release() == 8 {
            Management::ThreadBean
        } else {
            continue;
        };
        methods.add(
            MethodRef {
                class: owner.name().into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            l,
        )?;
        if thread {
            methods
                .operations
                .last_mut()
                .expect("thread operation")
                .thread_array = Some(descriptor.contains(")["));
        }
    }
    Ok(methods.operations)
}

pub(super) fn platform_info<R: Read + Seek>(
    bean: Option<Management>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if let Some(bean) = bean {
        let methods = platform_operations(bean, l)?;
        for method in &methods {
            let params: Vec<_> = method
                .params
                .iter()
                .map(|&param| type_name(param, l))
                .collect();
            factory::descriptor::operation(
                &method.reference.name,
                &type_name(method.result, l),
                &params,
                l,
                c,
            )?;
        }
        c.push(W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljavax/management/MBeanOperationInfo;")?,
            array_size: methods.len() as u32,
        });
        Ok(())
    } else {
        c.push(NULL);
        Ok(())
    }
}

pub(super) fn platform_invoke<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::language::Class as Language;
    field(class, 0, 0, c);
    c.extend([W::LocalSet(BEAN), W::LocalGet(1), W::LocalSet(KEY)]);
    for bean in [
        Management::MemoryBean,
        Management::ThreadBean,
        Management::MemoryPoolBean,
        Management::PlatformLoggingBean,
    ] {
        c.push(W::LocalGet(BEAN));
        if bean == Management::MemoryBean {
            c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
            factory::memory(class, l, c)?;
            c.push(W::LocalSet(BEAN));
        } else {
            let ty = l
                .classes
                .load_builtin(Builtin::Language(Language::Management(bean)));
            c.extend([
                W::RefTestNonNull(HeapType::Concrete(ty)),
                W::If(BlockType::Empty),
            ]);
        }
        for method in platform_operations(bean, l)? {
            dispatch(Action::Invoke, class, &method.reference.name, &method, l, c)?;
        }
        c.push(W::End);
    }
    c.extend([
        W::StructNewDefault(l.exception(Builtin::NoSuchMethodException)),
        W::LocalSet(CAUSE),
    ]);
    wrap(class, ReflectionException, "(Ljava/lang/Exception;)V", l, c)?;
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
