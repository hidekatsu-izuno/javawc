//! JVM declarations for standard functional interfaces provided by the runtime.

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct Sam {
    pub name: &'static str,
    pub parent: Option<&'static str>,
    pub method: &'static str,
    pub descriptor: &'static str,
}

impl Sam {
    pub const ALL: &'static [Self] = INTERFACES;

    pub fn by_name(name: &str) -> Option<Self> {
        INTERFACES.iter().copied().find(|sam| sam.name == name)
    }

    pub fn declares(self, name: &str, descriptor: &str) -> bool {
        self.parent.is_none() && self.method == name && self.descriptor == descriptor
    }
}

macro_rules! function {
    ($name:literal, $method:literal, $descriptor:literal $(, $parent:literal)?) => {
        Sam {
            name: concat!("java/util/function/", $name),
            parent: function!(@parent $($parent)?),
            method: $method,
            descriptor: $descriptor,
        }
    };
    (@parent $parent:literal) => { Some(concat!("java/util/function/", $parent)) };
    (@parent) => { None };
}

pub(super) const RUNNABLE: Sam = Sam {
    name: "java/lang/Runnable",
    parent: None,
    method: "run",
    descriptor: "()V",
};

pub(super) const UNCAUGHT_EXCEPTION_HANDLER: Sam = Sam {
    name: "java/lang/Thread$UncaughtExceptionHandler",
    parent: None,
    method: "uncaughtException",
    descriptor: "(Ljava/lang/Thread;Ljava/lang/Throwable;)V",
};

pub(super) const FILE_FILTER: Sam = Sam {
    name: "java/io/FileFilter",
    parent: None,
    method: "accept",
    descriptor: "(Ljava/io/File;)Z",
};

pub(super) const FILENAME_FILTER: Sam = Sam {
    name: "java/io/FilenameFilter",
    parent: None,
    method: "accept",
    descriptor: "(Ljava/io/File;Ljava/lang/String;)Z",
};

pub(super) const COMPARABLE: Sam = Sam {
    name: "java/lang/Comparable",
    parent: None,
    method: "compareTo",
    descriptor: "(Ljava/lang/Object;)I",
};

pub(super) const CALLABLE: Sam = Sam {
    name: "java/util/concurrent/Callable",
    parent: None,
    method: "call",
    descriptor: "()Ljava/lang/Object;",
};

pub(super) const SUPPLIER: Sam = Sam {
    name: "java/util/function/Supplier",
    parent: None,
    method: "get",
    descriptor: "()Ljava/lang/Object;",
};

pub(super) const SCOPED_CALLABLE: Sam = Sam {
    name: "java/lang/ScopedValue$CallableOp",
    ..CALLABLE
};

pub(super) const EXECUTOR: Sam = Sam {
    name: "java/util/concurrent/Executor",
    parent: None,
    method: "execute",
    descriptor: "(Ljava/lang/Runnable;)V",
};

pub(super) const THREAD_FACTORY: Sam = Sam {
    name: "java/util/concurrent/ThreadFactory",
    parent: None,
    method: "newThread",
    descriptor: "(Ljava/lang/Runnable;)Ljava/lang/Thread;",
};

pub(super) const INVOCATION_HANDLER: Sam = Sam {
    name: "java/lang/reflect/InvocationHandler",
    parent: None,
    method: "invoke",
    descriptor: "(Ljava/lang/Object;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;",
};

pub(super) const COMPARATOR: Sam = Sam {
    name: "java/util/Comparator",
    parent: None,
    method: "compare",
    descriptor: "(Ljava/lang/Object;Ljava/lang/Object;)I",
};

pub(super) const CONSUMER: Sam = function!("Consumer", "accept", "(Ljava/lang/Object;)V");
pub(super) const PREDICATE: Sam = function!("Predicate", "test", "(Ljava/lang/Object;)Z");
pub(super) const LONG_SUPPLIER: Sam = function!("LongSupplier", "getAsLong", "()J");
pub(super) const INT_CONSUMER: Sam = function!("IntConsumer", "accept", "(I)V");
pub(super) const DOUBLE_CONSUMER: Sam = function!("DoubleConsumer", "accept", "(D)V");
pub(super) const LONG_CONSUMER: Sam = function!("LongConsumer", "accept", "(J)V");
pub(super) const INT_FUNCTION: Sam = function!("IntFunction", "apply", "(I)Ljava/lang/Object;");
pub(super) const FUNCTION: Sam = function!(
    "Function",
    "apply",
    "(Ljava/lang/Object;)Ljava/lang/Object;"
);
pub(super) const UNARY_OPERATOR: Sam = function!(
    "UnaryOperator",
    "apply",
    "(Ljava/lang/Object;)Ljava/lang/Object;",
    "Function"
);
pub(super) const BI_CONSUMER: Sam = function!(
    "BiConsumer",
    "accept",
    "(Ljava/lang/Object;Ljava/lang/Object;)V"
);
pub(super) const BINARY_OPERATOR: Sam = function!(
    "BinaryOperator",
    "apply",
    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
    "BiFunction"
);
pub(super) const BI_FUNCTION: Sam = function!(
    "BiFunction",
    "apply",
    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;"
);
pub(super) const FUNCTION_FACTORY: &str = "()Ljava/util/function/Function;";
pub(super) const FUNCTION_CHAIN: &str =
    "(Ljava/util/function/Function;)Ljava/util/function/Function;";

const INTERFACES: &[Sam] = &[
    RUNNABLE,
    UNCAUGHT_EXCEPTION_HANDLER,
    COMPARABLE,
    FILE_FILTER,
    FILENAME_FILTER,
    Sam {
        name: "java/security/PrivilegedAction",
        parent: None,
        method: "run",
        descriptor: "()Ljava/lang/Object;",
    },
    CALLABLE,
    SCOPED_CALLABLE,
    EXECUTOR,
    THREAD_FACTORY,
    INVOCATION_HANDLER,
    COMPARATOR,
    BI_CONSUMER,
    BI_FUNCTION,
    function!(
        "BiPredicate",
        "test",
        "(Ljava/lang/Object;Ljava/lang/Object;)Z"
    ),
    BINARY_OPERATOR,
    function!("BooleanSupplier", "getAsBoolean", "()Z"),
    CONSUMER,
    function!("DoubleBinaryOperator", "applyAsDouble", "(DD)D"),
    DOUBLE_CONSUMER,
    function!("DoubleFunction", "apply", "(D)Ljava/lang/Object;"),
    function!("DoublePredicate", "test", "(D)Z"),
    function!("DoubleSupplier", "getAsDouble", "()D"),
    function!("DoubleToIntFunction", "applyAsInt", "(D)I"),
    function!("DoubleToLongFunction", "applyAsLong", "(D)J"),
    function!("DoubleUnaryOperator", "applyAsDouble", "(D)D"),
    FUNCTION,
    function!("IntBinaryOperator", "applyAsInt", "(II)I"),
    INT_CONSUMER,
    INT_FUNCTION,
    function!("IntPredicate", "test", "(I)Z"),
    function!("IntSupplier", "getAsInt", "()I"),
    function!("IntToDoubleFunction", "applyAsDouble", "(I)D"),
    function!("IntToLongFunction", "applyAsLong", "(I)J"),
    function!("IntUnaryOperator", "applyAsInt", "(I)I"),
    function!("LongBinaryOperator", "applyAsLong", "(JJ)J"),
    LONG_CONSUMER,
    function!("LongFunction", "apply", "(J)Ljava/lang/Object;"),
    function!("LongPredicate", "test", "(J)Z"),
    LONG_SUPPLIER,
    function!("LongToDoubleFunction", "applyAsDouble", "(J)D"),
    function!("LongToIntFunction", "applyAsInt", "(J)I"),
    function!("LongUnaryOperator", "applyAsLong", "(J)J"),
    function!("ObjDoubleConsumer", "accept", "(Ljava/lang/Object;D)V"),
    function!("ObjIntConsumer", "accept", "(Ljava/lang/Object;I)V"),
    function!("ObjLongConsumer", "accept", "(Ljava/lang/Object;J)V"),
    PREDICATE,
    SUPPLIER,
    function!(
        "ToDoubleBiFunction",
        "applyAsDouble",
        "(Ljava/lang/Object;Ljava/lang/Object;)D"
    ),
    function!("ToDoubleFunction", "applyAsDouble", "(Ljava/lang/Object;)D"),
    function!(
        "ToIntBiFunction",
        "applyAsInt",
        "(Ljava/lang/Object;Ljava/lang/Object;)I"
    ),
    function!("ToIntFunction", "applyAsInt", "(Ljava/lang/Object;)I"),
    function!(
        "ToLongBiFunction",
        "applyAsLong",
        "(Ljava/lang/Object;Ljava/lang/Object;)J"
    ),
    function!("ToLongFunction", "applyAsLong", "(Ljava/lang/Object;)J"),
    UNARY_OPERATOR,
    Sam {
        name: super::security_domain::privileged::CHECKED,
        parent: None,
        method: "run",
        descriptor: "()Ljava/lang/Object;",
    },
];
