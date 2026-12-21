//! An extension describes a bean in the build store. The creator is linked
//! into the application and runs only when the contextual instance is needed.
use super::*;
use crate::wasm::bytecode::link::SyntheticParam as Param;
use crate::wasm::bytecode::{cdi, concat::word, documents::virtual_call};
use std::rc::Rc;

pub(in crate::wasm::bytecode) struct Definition {
    pub class: String,
    pub types: Vec<String>,
    pub qualifiers: Vec<String>,
    pub scope: Option<String>,
    pub creator: String,
    pub name: Option<String>,
    pub priority: Option<i32>,
    pub alternative: bool,
    pub params: Vec<(String, Param)>,
    pub disposer: Option<String>,
}

pub(super) struct Component {
    pub(super) class: u32,
    types: Vec<u32>,
    creator: u32,
    disposer: Option<u32>,
    pub(super) annotations: Vec<RuntimeAnnotation>,
    pub(super) rank: selection::Rank,
    pub(super) scope: BeanScope,
    definition: Definition,
}

impl Component {
    pub(super) fn matches<R: Read + Seek>(
        &self,
        request: &Request,
        l: &mut Linker<R>,
    ) -> Result<bool> {
        Ok(self.types.contains(&request.ty)
            && request.arguments.is_empty()
            && request
                .qualifiers
                .accepts(&self.annotations, self.class, None, l)?)
    }
}

pub(super) fn marker(name: &str) -> RuntimeAnnotation {
    RuntimeAnnotation {
        descriptor: format!("L{};", name.replace('.', "/")),
        elements: Default::default(),
    }
}

pub(in crate::wasm::bytecode) fn install<R: Read + Seek>(
    l: &mut Linker<R>,
    definition: Definition,
) -> Result<()> {
    let class = l.classes.load(&definition.class.replace('.', "/"))?;
    let creator = l.classes.load(&definition.creator.replace('.', "/"))?;
    let contract = l
        .classes
        .load("jakarta/enterprise/inject/build/compatible/spi/SyntheticBeanCreator")?;
    ensure!(
        l.classes.is_assignable(creator, contract),
        "invalid CDI synthetic creator {}",
        definition.creator
    );
    let disposer = if let Some(name) = &definition.disposer {
        let id = l.classes.load(&name.replace('.', "/"))?;
        let contract = l
            .classes
            .load("jakarta/enterprise/inject/build/compatible/spi/SyntheticBeanDisposer")?;
        ensure!(
            l.classes.is_assignable(id, contract),
            "invalid CDI synthetic disposer {name}"
        );
        Some(id)
    } else {
        None
    };
    let scope = match &definition.scope {
        None => BeanScope::Dependent,
        Some(name) => BeanScope::from_descriptor(&marker(name).descriptor)
            .with_context(|| format!("unsupported synthetic scope {name}"))?,
    };
    let mut types = vec![OBJECT];
    let mut declared = vec![];
    for ty in &definition.types {
        let id = l.classes.load(&ty.replace('.', "/"))?;
        ensure!(
            l.classes.is_assignable(class, id),
            "synthetic bean {} is not assignable to {ty}",
            definition.class
        );
        if !types.contains(&id) {
            types.push(id);
            declared.push(AnnotationValue::Class(marker(ty).descriptor));
        }
    }
    let mut annotations: Vec<_> = definition.qualifiers.iter().map(|q| marker(q)).collect();
    let mut typed = marker("jakarta.enterprise.inject.Typed");
    typed
        .elements
        .insert("value".into(), AnnotationValue::Array(declared));
    annotations.push(typed);
    if let Some(name) = &definition.name {
        let mut named = marker("jakarta.inject.Named");
        named.elements.insert(
            "value".into(),
            AnnotationValue::String(name.encode_utf16().collect()),
        );
        annotations.push(named);
    }
    let rank = if definition.alternative {
        let Some(priority) = definition.priority else {
            return Ok(());
        };
        annotations.push(marker("jakarta.enterprise.inject.Alternative"));
        selection::Rank::Alternative(priority)
    } else {
        selection::Rank::Ordinary
    };
    l.bean_discovery.synthetic.push(Rc::new(Component {
        class,
        creator,
        disposer,
        scope,
        rank,
        definition,
        types,
        annotations,
    }));
    Ok(())
}

pub(in crate::wasm::bytecode) fn registrations<R: Read + Seek>(
    l: &mut Linker<R>,
    types: &[String],
) -> Result<Vec<RegistrationBean>> {
    let filters = types
        .iter()
        .map(|ty| l.classes.load(ty))
        .collect::<Result<Vec<_>>>()?;
    Ok(l.bean_discovery
        .synthetic
        .iter()
        .filter(|bean| {
            bean.types.iter().any(|&ty| {
                filters
                    .iter()
                    .any(|&filter| l.classes.is_assignable(ty, filter))
            })
        })
        .map(|bean| RegistrationBean {
            declaring: bean.definition.class.clone(),
            access: l.classes.access(bean.class),
            producer: None,
            scope: bean.scope.name().replace('/', "."),
            normal: !matches!(bean.scope, BeanScope::Dependent | BeanScope::Singleton),
            name: bean.definition.name.clone(),
            priority: bean.definition.priority,
            alternative: bean.definition.alternative,
        })
        .collect())
}

pub(super) fn initialize<R: Read + Seek>(
    id: u32,
    local: u32,
    l: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let name = l.classes.name(id).to_owned();
    l.allocate(id, &name)?;
    let constructor = MethodRef {
        class: name,
        name: CONSTRUCTOR.into(),
        descriptor: "()V".into(),
    };
    let init = l
        .construct(id, &constructor, id, id)?
        .context("missing no-argument constructor for CDI synthesis")?;
    code.extend([
        W::Call(l.initialize(id)),
        l.new_object(id),
        W::LocalTee(local),
        W::Call(init),
    ]);
    Ok(())
}

fn parameter<R: Read + Seek>(
    value: &Param,
    boxed: bool,
    l: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let primitive = match value {
        Param::Boolean(v) => Some((W::I32Const(i32::from(*v)), Primitive::Boolean)),
        Param::Int(v) => Some((W::I32Const(*v), Primitive::Int)),
        Param::Long(v) => Some((W::I64Const(*v), Primitive::Long)),
        Param::Double(bits) => Some((W::F64Const(f64::from_bits(*bits).into()), Primitive::Double)),
        _ => None,
    };
    if let Some((constant, kind)) = primitive {
        code.push(constant);
        if boxed {
            code.push(W::Call(l.wrapper_factory(kind)));
        }
        return Ok(());
    }
    match value {
        Param::String(text) => code.push(W::Call(word(text, l))),
        Param::Class(name) => {
            let mirror = if let Some(kind) = Primitive::VALUES
                .into_iter()
                .chain([Primitive::Void])
                .find(|p| p.name() == name)
            {
                l.primitive_mirror(kind).1
            } else {
                let id = l.classes.load(&name.replace('.', "/"))?;
                l.class_mirror(id).1
            };
            code.push(W::Call(mirror));
        }
        Param::Null => code.push(W::RefNull(crate::wasm::bytecode::link::NULL_REF)),
        Param::Enum(class, name) => {
            let constant = crate::wasm::bytecode::annotation::instances::enum_constant(
                &format!("L{class};"),
                name,
                l,
                code,
            )?;
            code.push(constant);
        }
        Param::Array {
            descriptor,
            values,
            slot,
        } => {
            // Keep one array per synthetic parameter in this deployment.
            // Creation and disposal can observe each other's element updates.
            let ty = l.classes.load(descriptor)?;
            let global = *slot.get_or_init(|| l.global(Value::Ref(ty)));
            code.extend([
                W::GlobalGet(global),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            if values.len() <= 256 {
                for value in values {
                    parameter(value, false, l, code)?;
                }
                code.extend([
                    W::ArrayNewFixed {
                        array_type_index: ty,
                        array_size: values.len() as u32,
                    },
                    W::GlobalSet(global),
                ]);
            } else {
                // Avoid growing the Wasm operand stack with the input size.
                code.extend([
                    W::I32Const(values.len() as i32),
                    l.new_array(ty),
                    W::GlobalSet(global),
                ]);
                for (i, value) in values.iter().enumerate() {
                    code.extend([
                        W::GlobalGet(global),
                        W::RefCastNonNull(HeapType::Concrete(ty)),
                        W::I32Const(i as i32),
                    ]);
                    parameter(value, false, l, code)?;
                    code.push(W::ArraySet(ty));
                }
            }
            code.extend([W::End, W::GlobalGet(global)]);
        }
        _ => unreachable!(),
    }
    Ok(())
}

pub(super) fn parameters<R: Read + Seek>(
    params: &[(String, Param)],
    local: u32,
    l: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let map = l.classes.load("java/util/HashMap")?;
    initialize(map, local, l, code)?;
    for (key, value) in params {
        code.extend([W::LocalGet(local), W::Call(word(key, l))]);
        parameter(value, true, l, code)?;
        code.extend([
            W::Call(virtual_call(
                Builtin::by_name("java/util/Map").unwrap(),
                "put",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            W::Drop,
        ]);
    }
    Ok(())
}

pub(super) fn factory<R: Read + Seek>(bean: Bean, index: usize, l: &mut Linker<R>) -> Result<u32> {
    let component = l.bean_discovery.synthetic[index].clone();
    let scope = component.scope;
    let proxy = client_proxy(&bean, scope, l)?;
    let lookup = cdi_instance(selection::archive(component.creator, l), l)?;
    let storage = Storage::new(scope, bean.class, 2, 5, l)?;
    let mut code = vec![];
    storage.lookup(&mut code, &[]);
    initialize(component.creator, 3, l, &mut code)?;
    parameters(&component.definition.params, 4, l, &mut code)?;
    let mut callbacks = vec![];
    if let Some(id) = component.disposer {
        let mut body = vec![];
        initialize(id, 1, l, &mut body)?;
        parameters(&component.definition.params, 2, l, &mut body)?;
        body.extend([W::LocalGet(1), W::LocalGet(0), W::LocalGet(0)]);
        body.extend_from_slice(&lookup);
        body.extend([
            W::LocalGet(2),
            W::StructNew(l.builtin_instance(Builtin::Cdi(cdi::Class::Parameters))),
            W::Call(virtual_call(
                Builtin::CdiSpi(cdi::spi::Class::BceSyntheticBeanDisposer),
                "dispose",
                "(Ljava/lang/Object;Ljakarta/enterprise/inject/Instance;Ljakarta/enterprise/inject/build/compatible/spi/Parameters;)V",
                l,
            )?),
            W::End,
        ]);
        callbacks.push(l.synthetic_disposer(Body::new([PAYLOAD; 2], body)));
    }
    code.extend([W::LocalGet(3), W::LocalGet(0)]);
    code.extend(lookup);
    code.extend([W::LocalGet(4),W::StructNew(l.builtin_instance(Builtin::Cdi(cdi::Class::Parameters))),
        W::Call(virtual_call(Builtin::CdiSpi(cdi::spi::Class::BceSyntheticBeanCreator),"create",
        "(Ljakarta/enterprise/inject/Instance;Ljakarta/enterprise/inject/build/compatible/spi/Parameters;)Ljava/lang/Object;",l)?)]);
    l.checked_cast(bean.class, 2, &mut code);
    code.push(W::LocalSet(2));
    if scope != BeanScope::Dependent {
        code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            l.exception(Builtin::IllegalProductException),
        ));
        code.push(W::End);
    }
    if scope == BeanScope::Dependent && !callbacks.is_empty() {
        // Different synthetic beans may produce the same Java class. Give
        // each callback its own dispatch key and retain the actual product.
        let tag = l
            .classes
            .define_hidden(bean.class, "SyntheticDisposer", vec![], &[]);
        code.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        l.dependents()?
            .register(tag, std::mem::take(&mut callbacks), 2, &mut code);
        code.push(W::End);
    }
    storage.publish(&bean, &[], callbacks, proxy.map(|p| p.2), l, &mut code)?;
    code.extend([W::LocalGet(2), W::End]);
    let locals = [PAYLOAD; 3]
        .into_iter()
        .chain((scope == BeanScope::Session).then_some(ValType::I64));
    let actual = l.register_bean_factory(bean, Body::new(locals, code));
    if let Some((class, get, _)) = proxy {
        l.client_factories.insert(class, (actual, true));
        Ok(get)
    } else {
        Ok(actual)
    }
}
