//! CDI context SPI. The SPI declares only abstract methods. Interface calls
//! dispatch to the context and contextual objects supplied by the application.
use super::{B, Builtin, Class, Class::*};

pub(super) fn name(class: Class) -> &'static str {
    match class {
        Context => "jakarta/enterprise/context/spi/Context",
        AlterableContext => "jakarta/enterprise/context/spi/AlterableContext",
        Contextual => "jakarta/enterprise/context/spi/Contextual",
        CreationalContext => "jakarta/enterprise/context/spi/CreationalContext",
        _ => unreachable!(),
    }
}

pub(super) fn interfaces(class: Class) -> Vec<Builtin> {
    match class {
        AlterableContext => vec![B(Context)],
        Context | Contextual | CreationalContext => vec![],
        _ => unreachable!(),
    }
}

pub(super) fn signatures(class: Class) -> &'static [(&'static str, &'static str)] {
    match class {
        Context => &[
            ("getScope", "()Ljava/lang/Class;"),
            (
                "get",
                "(Ljakarta/enterprise/context/spi/Contextual;Ljakarta/enterprise/context/spi/CreationalContext;)Ljava/lang/Object;",
            ),
            (
                "get",
                "(Ljakarta/enterprise/context/spi/Contextual;)Ljava/lang/Object;",
            ),
            ("isActive", "()Z"),
        ],
        AlterableContext => &[("destroy", "(Ljakarta/enterprise/context/spi/Contextual;)V")],
        Contextual => &[
            (
                "create",
                "(Ljakarta/enterprise/context/spi/CreationalContext;)Ljava/lang/Object;",
            ),
            (
                "destroy",
                "(Ljava/lang/Object;Ljakarta/enterprise/context/spi/CreationalContext;)V",
            ),
        ],
        CreationalContext => &[("push", "(Ljava/lang/Object;)V"), ("release", "()V")],
        _ => unreachable!(),
    }
}
