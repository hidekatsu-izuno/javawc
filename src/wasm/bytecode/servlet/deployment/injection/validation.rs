//! Default Validation beans live in this deployment. They use the same
//! bootstrap as explicit calls and share one factory across injection sites.
use super::*;
use crate::wasm::bytecode::{
    bean_validation::Class as ValidationClass, documents::virtual_call, instant::static_call,
};
use Builtin::BeanValidation as B;
use ValidationClass::{Factory, Validation, Validator};

pub(super) fn supported<R: Read + Seek>(class: u32, l: &Linker<R>) -> bool {
    matches!(l.classes.builtin(class), Some(B(Factory | Validator)))
}

// BeanManager starts from @Any Object and narrows that view at run time.
// Check each default independently: an @Any result may already contain
// qualified producers without containing an unqualified provider.
pub(super) fn add_defaults<R: Read + Seek>(
    request: &Request,
    beans: &mut Vec<(selection::Rank, selection::Candidate)>,
    l: &mut Linker<R>,
) -> Result<()> {
    if !request.arguments.is_empty()
        || !request
            .qualifiers
            .event_types()
            .all(|name| name == "jakarta/enterprise/inject/Default")
    {
        return Ok(());
    }
    let any = request.qualifiers == Qualifiers::any();
    if supported(request.ty, l) && !any {
        if beans.is_empty() {
            beans.push((selection::Rank::Ordinary, (request.ty, None, None)));
        }
        return Ok(());
    }
    if request.ty == OBJECT {
        // Do not pull validation into every deployment that uses CDI.
        if !l.bean_discovery.validation_services && !l.classes.has_validation_xml() {
            return Ok(());
        }
    } else if !supported(request.ty, l) {
        return Ok(());
    }
    for kind in [Factory, Validator] {
        let ty = l.classes.load_builtin(B(kind));
        if request.ty != OBJECT && request.ty != ty {
            continue;
        }
        let default = Request {
            archive: request.archive,
            ty,
            qualifiers: Qualifiers::read(&[], l)?,
            arguments: vec![],
        };
        // The typed, unqualified branch above handles this lookup. An
        // application producer or synthetic default already occurs in beans.
        for (rank, (class, producer, synthetic)) in selection::ranked(&default, l)? {
            if class == ty && producer.is_none() && synthetic.is_none() {
                beans.push((rank, (ty, None, None)));
            }
        }
    }
    Ok(())
}

pub(super) fn factory<R: Read + Seek>(bean: Bean, l: &mut Linker<R>) -> Result<u32> {
    let slot = l.global(Value::Ref(bean.class));
    let mut code = vec![W::GlobalGet(slot), W::RefIsNull, W::If(BlockType::Empty)];
    if l.classes.builtin(bean.class) == Some(B(Factory)) {
        code.push(W::Call(static_call(
            bean.class,
            B(Validation),
            "buildDefaultValidatorFactory",
            "()Ljakarta/validation/ValidatorFactory;",
            l,
        )?));
    } else {
        let factory = Bean {
            class: l.classes.load_builtin(B(Factory)),
            ..bean.clone()
        };
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(build(factory, l)?),
            W::Call(virtual_call(
                B(Factory),
                "getValidator",
                "()Ljakarta/validation/Validator;",
                l,
            )?),
        ]);
    }
    code.extend([W::GlobalSet(slot), W::End, W::GlobalGet(slot), W::End]);
    Ok(l.register_bean_factory(bean, Body::new([], code)))
}

// The invocation chain owns a reference to the deployment's built-in validator.
// Its callback receives the same InvocationContext as application interceptors.
pub(super) fn stage<R: Read + Seek>(
    name: &str,
    targets: Vec<interceptor::InterceptedMethod>,
    l: &mut Linker<R>,
) -> Result<Stage> {
    let class = l.classes.load_builtin(B(Validator));
    let factory = build(
        Bean {
            class,
            arguments: Default::default(),
            producer: None,
            synthetic: None,
            origin: None,
            delegate: None,
        },
        l,
    )?;
    Ok(Stage {
        factory,
        callback: MethodRef {
            class: ValidationClass::Engine.name().into(),
            name: name.into(),
            descriptor: crate::wasm::bytecode::bean_validation::INTERCEPT_DESCRIPTOR.into(),
        },
        targets,
        lifecycle: None,
        bindings: Default::default(),
    })
}
