//! Jakarta Validation bootstrap. The caller's resolver and the fallback
//! resolver remain distinct even when both return the same provider.
use super::*;
use crate::wasm::bytecode::exceptions;

const CREATE: &str = "(Ljakarta/validation/spi/BootstrapState;)Ljakarta/validation/Configuration;";
const RESOLVER: &str = "()Ljakarta/validation/ValidationProviderResolver;";
const PROVIDERS: &str = "()Ljava/util/List;";
const LIST: Builtin = J(C::List);
const STATE: u32 = 1;
const RES: u32 = 2;
const CANDIDATES: u32 = 3;
const SELECTED: u32 = 4;
const REQUESTED: u32 = 5;
const FAILURE: u32 = 6;

fn set(ty: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: ty,
        field_index: index,
    }
}

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match method {
        Method::ByProvider => {
            let specific = l.builtin_instance(B(SpecificBootstrapImpl));
            c.extend([W::RefNull(NULL_REF), W::LocalGet(0), W::StructNew(specific)]);
        }
        Method::Resolver => c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            set(class, 0),
            W::LocalGet(0),
        ]),
        Method::CurrentResolver => field(class, 0, 0, c),
        Method::DefaultResolver => {
            field(class, 1, 0, c);
            c.extend([
                W::RefIsNull,
                W::If(EMPTY),
                W::LocalGet(0),
                cast(class),
                W::StructNewDefault(l.builtin_instance(B(DefaultResolver))),
                set(class, 1),
                W::End,
            ]);
            field(class, 1, 0, c);
        }
        Method::Configure => return configure(class, l, c),
        Method::ProviderFactory => return build(class, l, c),
        _ => unreachable!(),
    }
    Ok(vec![])
}

// Catch only the exceptions covered by the bootstrap contract. In
// particular a provider's linkage error must propagate unchanged.
fn wrap<R: Read + Seek>(
    message: &str,
    preserve: bool,
    ty: Builtin,
    l: &mut Linker<R>,
    c: &mut Code,
) {
    exceptions::close_catch(c);
    c.push(W::LocalSet(FAILURE));
    for test in [ty, ERROR] {
        if test == ERROR && !preserve {
            break;
        }
        c.push(W::LocalGet(FAILURE));
        let id = l.classes.load_builtin(test);
        l.type_test(id, c);
        if test == ty {
            c.push(W::I32Eqz);
        }
        c.extend([
            W::If(EMPTY),
            W::LocalGet(FAILURE),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    c.extend(exceptions::new_throwable(
        l.exception(ERROR),
        W::LocalGet(FAILURE),
        W::Call(concat::word(message, l)),
        true,
    ));
    c.push(W::Throw(exceptions::TAG));
}

fn configure<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    let specific = l.classes.builtin(class) == Some(B(SpecificBootstrapImpl));
    let generic = l.builtin_instance(B(GenericBootstrapImpl));
    let create = virtual_call_from(
        class,
        B(Provider),
        if specific {
            "createSpecializedConfiguration"
        } else {
            "createGenericConfiguration"
        },
        CREATE,
        l,
    )?;
    let list = virtual_call_from(
        class,
        B(ProviderResolver),
        "getValidationProviders",
        PROVIDERS,
        l,
    )?;
    field(class, 0, 0, c);
    c.push(W::LocalSet(RES));
    if specific {
        field(class, 1, 0, c);
        c.extend([W::LocalTee(REQUESTED), W::RefIsNull, W::If(EMPTY)]);
        exceptions::throw_new_with_message(
            l.exception(ERROR),
            W::Call(concat::word(
                "builder is mandatory. Use Validation.byDefaultProvider() to use the generic provider discovery mechanism",
                l,
            )),
            c,
        );
        c.extend([
            W::End,
            W::LocalGet(RES),
            W::RefNull(NULL_REF),
            W::StructNew(generic),
            W::LocalSet(STATE),
            W::LocalGet(RES),
            W::RefIsNull,
            W::If(EMPTY),
            W::Block(EMPTY),
        ]);
        exceptions::open_catch(c);
        c.extend([
            W::LocalGet(REQUESTED),
            W::Call(virtual_call_from(
                class,
                Builtin::Class,
                "newInstance",
                OBJECT,
                l,
            )?),
            W::LocalSet(SELECTED),
            W::Br(2),
        ]);
        wrap(
            "Unable to instantiate provider.",
            false,
            Builtin::ReflectiveOperationException,
            l,
            c,
        );
        c.extend([
            W::End,
            W::LocalGet(SELECTED),
            W::LocalGet(STATE),
            W::Call(create),
            W::Return,
            W::End,
        ]);
    } else {
        c.extend([
            W::LocalGet(0),
            W::LocalSet(STATE),
            W::LocalGet(RES),
            W::RefIsNull,
            W::If(EMPTY),
            W::LocalGet(0),
            W::Call(virtual_call(
                B(BootstrapState),
                "getDefaultValidationProviderResolver",
                RESOLVER,
                l,
            )?),
            W::LocalSet(RES),
            W::End,
        ]);
    }
    c.push(W::Block(EMPTY));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(RES),
        W::Call(list),
        W::LocalSet(CANDIDATES),
        W::Br(2),
    ]);
    wrap(
        "Unable to get available provider resolvers.",
        !specific,
        Builtin::RuntimeException,
        l,
        c,
    );
    c.push(W::End);
    if specific {
        c.extend([
            W::LocalGet(CANDIDATES),
            W::Call(virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", l)?),
            W::LocalSet(CANDIDATES),
            W::Block(EMPTY),
            W::Loop(EMPTY),
            W::LocalGet(CANDIDATES),
            W::Call(virtual_call(J(C::Iterator), "hasNext", "()Z", l)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(REQUESTED),
            W::LocalGet(CANDIDATES),
            W::Call(virtual_call(J(C::Iterator), "next", OBJECT, l)?),
            W::LocalTee(SELECTED),
            W::Call(virtual_call(
                Builtin::Class,
                "isInstance",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
            W::I32Eqz,
            W::BrIf(0),
            W::LocalGet(SELECTED),
            W::LocalGet(STATE),
            W::Call(create),
            W::Return,
            W::End,
            W::End,
        ]);
        exceptions::throw_new_with_detail(
            l.exception(ERROR),
            [
                W::Call(concat::word("Unable to find provider: ", l)),
                W::LocalGet(REQUESTED),
                W::Call(virtual_call(Builtin::Class, "toString", STRING, l)?),
                W::Call(l.concatenate_strings(2)),
            ],
            c,
        );
    } else {
        c.extend([
            W::LocalGet(CANDIDATES),
            W::Call(virtual_call(LIST, "isEmpty", "()Z", l)?),
            W::If(EMPTY),
        ]);
        exceptions::throw_new_with_message(
            l.exception(B(NoProvider)),
            W::Call(concat::word(
                "Unable to create a Configuration, because no Jakarta Validation provider could be found. Add a provider like Hibernate Validator (RI) to your classpath.",
                l,
            )),
            c,
        );
        c.push(W::End);
        // GenericBootstrap queries twice. A custom resolver can observe this.
        exceptions::open_catch(c);
        c.extend([
            W::LocalGet(RES),
            W::Call(list),
            W::I32Const(0),
            W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
            W::LocalGet(STATE),
            W::Call(create),
            W::Return,
        ]);
        wrap(
            "Unable to instantiate Configuration.",
            false,
            Builtin::RuntimeException,
            l,
            c,
        );
    }
    Ok(vec![PAYLOAD; 6])
}

fn build<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    nonnull_with(1, ILLEGAL, l, c);
    let build = virtual_call_from(class, B(Configuration), "buildValidatorFactory", FACTORY, l)?;
    let config = l.builtin_instance(B(ConfigurationImpl));
    c.push(W::LocalGet(1));
    l.type_test(config, c);
    c.extend([
        W::If(EMPTY),
        W::LocalGet(1),
        W::Call(build),
        W::Return,
        W::End,
    ]);
    // A third-party ConfigurationState can supply the same provider overrides
    // as the fluent API. Copy them into a fresh configuration before snapshot.
    extractor::context::create(ConfigurationImpl, l, c)?;
    c.extend([
        W::LocalSet(2),
        W::LocalGet(1),
        W::Call(virtual_call(
            B(ConfigurationState),
            "isIgnoreXmlConfiguration",
            "()Z",
            l,
        )?),
        W::If(EMPTY),
        W::LocalGet(2),
        W::Call(virtual_call(
            B(Configuration),
            "ignoreXmlConfiguration",
            "()Ljakarta/validation/Configuration;",
            l,
        )?),
        W::Drop,
        W::End,
    ]);
    for (name, slot) in [
        ("MessageInterpolator", 6),
        ("ClockProvider", 2),
        ("ConstraintValidatorFactory", 4),
        ("ParameterNameProvider", 3),
        ("TraversableResolver", 9),
    ] {
        c.extend([
            W::LocalGet(2),
            cast(config),
            W::LocalGet(1),
            W::Call(virtual_call(
                B(ConfigurationState),
                &format!("get{name}"),
                &format!("()Ljakarta/validation/{name};"),
                l,
            )?),
            set(config, slot),
        ]);
    }
    c.extend([W::LocalGet(1),W::Call(virtual_call(B(ConfigurationState),"getValueExtractors","()Ljava/util/Set;",l)?),
        W::Call(virtual_call(J(C::Set),"iterator","()Ljava/util/Iterator;",l)?),W::LocalSet(3),
        W::Block(EMPTY),W::Loop(EMPTY),W::LocalGet(3),W::Call(virtual_call(J(C::Iterator),"hasNext","()Z",l)?),W::I32Eqz,W::BrIf(1),
        W::LocalGet(2),W::LocalGet(3),W::Call(virtual_call(J(C::Iterator),"next",OBJECT,l)?),
        W::Call(virtual_call(B(Configuration),"addValueExtractor","(Ljakarta/validation/valueextraction/ValueExtractor;)Ljakarta/validation/Configuration;",l)?),W::Drop,W::Br(0),W::End,W::End,
        W::LocalGet(2),W::Call(build)]);
    Ok(vec![PAYLOAD; 2])
}
