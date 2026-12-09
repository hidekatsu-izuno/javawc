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

pub(super) const COMPARATOR: Sam = Sam {
    name: "java/util/Comparator",
    parent: None,
    method: "compare",
    descriptor: "(Ljava/lang/Object;Ljava/lang/Object;)I",
};

pub(super) const CONSUMER: Sam = function!("Consumer", "accept", "(Ljava/lang/Object;)V");
pub(super) const FUNCTION: Sam = function!(
    "Function",
    "apply",
    "(Ljava/lang/Object;)Ljava/lang/Object;"
);
pub(super) const FUNCTION_FACTORY: &str = "()Ljava/util/function/Function;";

const INTERFACES: &[Sam] = &[
    RUNNABLE,
    COMPARABLE,
    Sam {
        name: "java/security/PrivilegedAction",
        parent: None,
        method: "run",
        descriptor: "()Ljava/lang/Object;",
    },
    CALLABLE,
    COMPARATOR,
    function!(
        "BiConsumer",
        "accept",
        "(Ljava/lang/Object;Ljava/lang/Object;)V"
    ),
    function!(
        "BiFunction",
        "apply",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;"
    ),
    function!(
        "BiPredicate",
        "test",
        "(Ljava/lang/Object;Ljava/lang/Object;)Z"
    ),
    function!(
        "BinaryOperator",
        "apply",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        "BiFunction"
    ),
    function!("BooleanSupplier", "getAsBoolean", "()Z"),
    CONSUMER,
    function!("DoubleBinaryOperator", "applyAsDouble", "(DD)D"),
    function!("DoubleConsumer", "accept", "(D)V"),
    function!("DoubleFunction", "apply", "(D)Ljava/lang/Object;"),
    function!("DoublePredicate", "test", "(D)Z"),
    function!("DoubleSupplier", "getAsDouble", "()D"),
    function!("DoubleToIntFunction", "applyAsInt", "(D)I"),
    function!("DoubleToLongFunction", "applyAsLong", "(D)J"),
    function!("DoubleUnaryOperator", "applyAsDouble", "(D)D"),
    FUNCTION,
    function!("IntBinaryOperator", "applyAsInt", "(II)I"),
    function!("IntConsumer", "accept", "(I)V"),
    function!("IntFunction", "apply", "(I)Ljava/lang/Object;"),
    function!("IntPredicate", "test", "(I)Z"),
    function!("IntSupplier", "getAsInt", "()I"),
    function!("IntToDoubleFunction", "applyAsDouble", "(I)D"),
    function!("IntToLongFunction", "applyAsLong", "(I)J"),
    function!("IntUnaryOperator", "applyAsInt", "(I)I"),
    function!("LongBinaryOperator", "applyAsLong", "(JJ)J"),
    function!("LongConsumer", "accept", "(J)V"),
    function!("LongFunction", "apply", "(J)Ljava/lang/Object;"),
    function!("LongPredicate", "test", "(J)Z"),
    function!("LongSupplier", "getAsLong", "()J"),
    function!("LongToDoubleFunction", "applyAsDouble", "(J)D"),
    function!("LongToIntFunction", "applyAsInt", "(J)I"),
    function!("LongUnaryOperator", "applyAsLong", "(J)J"),
    function!("ObjDoubleConsumer", "accept", "(Ljava/lang/Object;D)V"),
    function!("ObjIntConsumer", "accept", "(Ljava/lang/Object;I)V"),
    function!("ObjLongConsumer", "accept", "(Ljava/lang/Object;J)V"),
    function!("Predicate", "test", "(Ljava/lang/Object;)Z"),
    function!("Supplier", "get", "()Ljava/lang/Object;"),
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
    function!(
        "UnaryOperator",
        "apply",
        "(Ljava/lang/Object;)Ljava/lang/Object;",
        "Function"
    ),
];
