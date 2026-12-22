//! A pseudo-scoped bean is the Java receiver, including for direct field
//! accesses. Each @Delegate carries the receiver and starts after its own
//! layer. No mutable "current decorator" cursor is shared between invocations.
use super::*;

#[derive(Clone)]
pub(in crate::wasm::bytecode) struct Layer {
    pub(in crate::wasm::bytecode) decorator: u32,
    interface: u32,
    pub(in crate::wasm::bytecode) forwarder: u32,
}

#[derive(Clone)]
pub(in crate::wasm::bytecode) struct Plan {
    pub(in crate::wasm::bytecode) class: u32,
    pub(in crate::wasm::bytecode) layers: Rc<[Layer]>,
}

#[derive(Default)]
pub(super) struct Plans {
    beans: HashMap<Bean, Plan>,
    instances: BTreeMap<u32, Plan>,
    delegates: HashMap<u32, (u32, usize)>,
}

impl<R: Read + Seek> Linker<R> {
    pub(in crate::wasm::bytecode) fn direct_bean(&self, bean: &Bean) -> Option<Plan> {
        let plans = &self.interception.direct.beans;
        if plans.is_empty() {
            return None;
        }
        plans.get(&bean.decoration_key()).cloned()
    }

    pub(in crate::wasm::bytecode) fn prepare_direct_bean(
        &mut self,
        bean: &Bean,
        ordered: &[(u32, u32)],
    ) {
        if self.direct_bean(bean).is_some() {
            return;
        }
        let class = self.classes.define_decorator(bean.class, ordered.len());
        let layers = ordered
            .iter()
            .map(|&(decorator, interface)| {
                let forwarder =
                    self.classes
                        .define_lambda(decorator, vec![interface], &[Value::Ref(OBJECT)]);
                Layer {
                    decorator,
                    interface,
                    forwarder,
                }
            })
            .collect::<Vec<_>>();
        self.interception.direct.beans.insert(
            bean.decoration_key(),
            Plan {
                class,
                layers: layers.into(),
            },
        );
    }

    pub(in crate::wasm::bytecode) fn direct_implementation(&mut self, class: u32, plan: &Plan) {
        let direct = &mut self.interception.direct;
        direct.instances.insert(class, plan.clone());
        for (index, layer) in plan.layers.iter().enumerate() {
            self.allocated.insert(layer.forwarder);
            direct.delegates.insert(layer.forwarder, (class, index + 1));
        }
    }

    fn handles(&self, interface: u32, method: &MethodRef) -> bool {
        self.find_method(interface, method, false)
            .is_ok_and(|m| m.access & (STATIC | PRIVATE) == 0 && m.owner != OBJECT)
    }

    pub(in crate::wasm::bytecode::link) fn direct_decorator_target(
        &mut self,
        receiver: u32,
        method: &MethodRef,
    ) -> Option<u32> {
        let direct = &self.interception.direct;
        if direct.instances.is_empty() {
            return None;
        }
        let start = if let Some(&(_, start)) = direct.delegates.get(&receiver) {
            if method.class == "java/lang/Object" {
                return None;
            }
            start
        } else {
            let plan = direct.instances.get(&receiver)?;
            if !plan
                .layers
                .iter()
                .any(|layer| self.handles(layer.interface, method))
            {
                return None;
            }
            0
        };
        Some(self.request(Task::DirectDecorator(receiver, start, method.clone())))
    }

    pub(in crate::wasm::bytecode) fn decorator_self_call(
        &mut self,
        owner: u32,
        current: &MethodRef,
        function: u32,
        method: &MethodRef,
    ) -> Option<u32> {
        let direct = &self.interception.direct;
        if direct.instances.is_empty()
            || !direct.instances.iter().any(|(&class, plan)| {
                self.classes.is_assignable(class, owner)
                    && plan
                        .layers
                        .iter()
                        .any(|layer| self.handles(layer.interface, method))
            })
            || self
                .declared_method(owner, current)
                .is_none_or(|m| m.access & STATIC != 0)
        {
            return None;
        }
        Some(self.request(Task::DecoratorSelf(owner, function, method.clone())))
    }
}

fn invoke_raw<R: Read + Seek>(instance: u32, method: &MethodRef, l: &mut Linker<R>) -> Result<u32> {
    let owner = l.classes.load(&method.class)?;
    let declaration = l.resolve_method(owner, method, false)?;
    let resolved = l
        .select_virtual(instance, declaration.owner, &declaration.method)?
        .map_err(|_| {
            anyhow::anyhow!("missing decorated method {}.{}", method.class, method.name)
        })?;
    ensure!(
        resolved.access & ABSTRACT == 0,
        "abstract decorated method {}",
        method.name
    );
    Ok(l.request(Task::Method(resolved.method)))
}

pub(in crate::wasm::bytecode::link) fn dispatch<R: Read + Seek>(
    receiver: u32,
    start: usize,
    method: &MethodRef,
    l: &mut Linker<R>,
) -> Result<Definition> {
    let sig = signature(method, l)?;
    let args = || (1..sig.params.len() as u32).map(W::LocalGet);
    let mut code = vec![];
    let instance = if start == 0 {
        receiver
    } else {
        field(receiver, 0, 0, &mut code);
        code.push(W::LocalSet(0));
        l.interception.direct.delegates[&receiver].0
    };
    let plan = l.interception.direct.instances[&instance].clone();
    for (index, layer) in plan.layers.iter().enumerate().skip(start) {
        if !l.handles(layer.interface, method) {
            continue;
        }
        let target = MethodRef {
            class: l.classes.name(layer.interface).into(),
            name: method.name.clone(),
            descriptor: method.descriptor.clone(),
        };
        let invoke = l.virtual_call(layer.interface, &target, true)?.0;
        // During construction an earlier layer may not exist yet.
        field(
            plan.class,
            l.classes.field_index(plan.class, index),
            0,
            &mut code,
        );
        code.extend([
            W::LocalTee(sig.params.len() as u32),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(sig.params.len() as u32),
        ]);
        code.extend(args());
        code.extend([W::Call(invoke), W::Return, W::End]);
        break;
    }
    let raw = invoke_raw(instance, method, l)?;
    let implementation = l.intercept_method(instance, raw, method);
    code.push(W::LocalGet(0));
    code.extend(args());
    code.extend([W::Call(implementation), W::End]);
    Ok(Definition::Method(sig, Body::new([PAYLOAD], code)))
}

// Only a call on the same receiver bypasses decoration. Another instance
// of the same Java class still runs its own chain, including in recursion.
pub(in crate::wasm::bytecode::link) fn self_call<R: Read + Seek>(
    owner: u32,
    original: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
) -> Result<Definition> {
    let mut sig = signature(method, l)?;
    let caller = sig.params.len() as u32;
    sig.params.push(Value::Ref(OBJECT));
    let args = || (0..caller).map(W::LocalGet);
    let target = l.classes.load(&method.class)?;
    let mut code = vec![
        W::LocalGet(0),
        W::LocalGet(caller),
        W::RefEq,
        W::If(BlockType::Empty),
    ];
    let instances = l
        .interception
        .direct
        .instances
        .keys()
        .copied()
        .collect::<Vec<_>>();
    for class in instances {
        if !l.classes.is_assignable(class, owner) || !l.classes.is_assignable(class, target) {
            continue;
        }
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::If(BlockType::Empty),
        ]);
        code.extend(args());
        code.extend([W::Call(invoke_raw(class, method, l)?), W::Return, W::End]);
    }
    code.push(W::End);
    code.extend(args());
    code.extend([W::Call(original), W::End]);
    Ok(Definition::Method(sig, Body::new([], code)))
}
