//! Java frames for reflective initialization, invocation and exception wrapping.
//! Source locations follow the reference builds used by compare-runtime.sh.
use super::{Call, FIELD_PRIMITIVES};
use crate::wasm::{
    archive_runtime::stack_trace::PlatformFrame, bytecode::resource::lookup::platform_frame,
};

impl Call {
    pub(in crate::wasm::bytecode) fn initialization_frames(
        self,
        release: u16,
        class_new: bool,
    ) -> Vec<PlatformFrame> {
        self.accessor_frames(release, class_new, None)
    }

    pub(in crate::wasm::bytecode) fn invocation_frames(
        self,
        release: u16,
        class_new: bool,
        wrapping: bool,
    ) -> Vec<PlatformFrame> {
        if self == Self::Invoke {
            use super::super::command::boot::Phase;
            let phase = if wrapping { Phase::Wrap } else { Phase::Invoke };
            return phase.reflection(release, false);
        }
        debug_assert_eq!(self, Self::Construct);
        self.accessor_frames(release, class_new, Some(wrapping))
    }

    // Constructor acquisition and invocation share the public caller path.
    fn accessor_frames(
        self,
        release: u16,
        class_new: bool,
        invocation: Option<bool>,
    ) -> Vec<PlatformFrame> {
        let line = |a, b, c, d| match release {
            8 => a,
            11 => b,
            21 => c,
            25 => d,
            _ => -1,
        };
        let mut frames = Vec::new();
        let mut add = |class: &str, method: &str, location: i32| {
            let file =
                (release != 17).then(|| format!("{}.java", class.rsplit('.').next().unwrap()));
            frames.push(platform_frame(release, class, method, file, location));
        };
        let internal = if release == 8 {
            "sun.reflect"
        } else {
            "jdk.internal.reflect"
        };
        let factory = format!("{internal}.ReflectionFactory");
        let modern = release >= 21;
        let accessor = "jdk.internal.reflect.MethodHandleAccessorFactory";
        if invocation.is_none() && (modern || matches!(self, Self::Get(_) | Self::Set(_))) {
            if release == 8 {
                add("sun.misc.Unsafe", "ensureClassInitialized", -2);
            } else {
                let unsafe_class = "jdk.internal.misc.Unsafe";
                add(unsafe_class, "ensureClassInitialized0", -2);
                add(
                    unsafe_class,
                    "ensureClassInitialized",
                    line(0, 1042, 1160, 1169),
                );
            }
            if modern {
                add(accessor, "ensureClassInitialized", line(0, 0, 300, 341));
            }
        }
        match self {
            Self::Get(primitive) | Self::Set(primitive) => {
                if modern {
                    add(accessor, "newFieldAccessor", line(0, 0, 140, 181));
                } else {
                    add(
                        &format!("{internal}.UnsafeFieldAccessorFactory"),
                        "newFieldAccessor",
                        line(43, 43, 0, 0),
                    );
                }
                add(&factory, "newFieldAccessor", line(156, 186, 145, 109));
                let field = "java.lang.reflect.Field";
                add(field, "acquireFieldAccessor", line(1088, 1105, 1185, 1180));
                add(field, "getFieldAccessor", line(1069, 1086, 1164, 1159));
                let (suffix, slot) = primitive.map_or(("", 0), |p| {
                    let index = FIELD_PRIMITIVES
                        .iter()
                        .position(|&(_, ty)| ty == p)
                        .unwrap();
                    (FIELD_PRIMITIVES[index].0, index + 1)
                });
                // Object, boolean, byte, short, char, int, long, float, double.
                let (prefix, lines) = if self.writes() {
                    (
                        "set",
                        [
                            [764, 801, 838, 912, 875, 949, 986, 1023, 1060],
                            [780, 816, 852, 924, 888, 960, 996, 1032, 1068],
                            [834, 873, 912, 990, 951, 1029, 1068, 1107, 1146],
                            [830, 869, 908, 986, 947, 1025, 1064, 1103, 1142],
                        ],
                    )
                } else {
                    (
                        "get",
                        [
                            [393, 428, 463, 537, 500, 574, 611, 648, 685],
                            [418, 452, 486, 558, 522, 594, 630, 666, 702],
                            [442, 478, 514, 590, 552, 628, 666, 704, 742],
                            [438, 474, 510, 586, 548, 624, 662, 700, 738],
                        ],
                    )
                };
                add(
                    field,
                    &format!("{prefix}{suffix}"),
                    line(
                        lines[0][slot],
                        lines[1][slot],
                        lines[2][slot],
                        lines[3][slot],
                    ),
                );
            }
            Self::Invoke => {
                let method = "java.lang.reflect.Method";
                if modern {
                    add(accessor, "newMethodAccessor", line(0, 0, 71, 72));
                    add(&factory, "newMethodAccessor", line(0, 0, 159, 119));
                    add(method, "acquireMethodAccessor", line(0, 0, 726, 711));
                } else {
                    let native = format!("{internal}.NativeMethodAccessorImpl");
                    add(&native, "invoke0", -2);
                    add(&native, "invoke", line(62, 62, 0, 0));
                    add(
                        &format!("{internal}.DelegatingMethodAccessorImpl"),
                        "invoke",
                        line(43, 43, 0, 0),
                    );
                }
                add(method, "invoke", line(498, 566, 577, 562));
            }
            Self::Construct => {
                let ctor = "java.lang.reflect.Constructor";
                if modern {
                    if let Some(wrapping) = invocation {
                        add(
                            "jdk.internal.reflect.DirectConstructorHandleAccessor",
                            "newInstance",
                            if wrapping { 74 } else { 62 },
                        );
                    } else {
                        add(accessor, "newConstructorAccessor", line(0, 0, 103, 104));
                        add(&factory, "newConstructorAccessor", line(0, 0, 200, 138));
                        add(ctor, "acquireConstructorAccessor", line(0, 0, 549, 546));
                    }
                } else {
                    let native = format!("{internal}.NativeConstructorAccessorImpl");
                    add(&native, "newInstance0", -2);
                    add(&native, "newInstance", line(62, 62, 0, 0));
                    add(
                        &format!("{internal}.DelegatingConstructorAccessorImpl"),
                        "newInstance",
                        line(45, 45, 0, 0),
                    );
                }
                if release >= 17 {
                    let site = if invocation.is_some() {
                        line(0, 0, 502, 499)
                    } else {
                        line(0, 0, 499, 496)
                    };
                    add(ctor, "newInstanceWithCaller", site);
                }
                if class_new && release >= 17 {
                    add(
                        "java.lang.reflect.ReflectAccess",
                        "newInstance",
                        line(0, 0, 128, 79),
                    );
                    add(&factory, "newInstance", line(0, 0, 304, 189));
                } else {
                    add(ctor, "newInstance", line(423, 490, 486, 483));
                }
                if class_new {
                    add("java.lang.Class", "newInstance", line(442, 584, 725, 715));
                }
            }
            Self::CanAccess => {}
        }
        frames
    }
}

impl super::InvokeHelper {
    /// The accessor checks its arguments before entering the target. Only
    /// expose these locations when an application reflection dispatcher
    /// uses the helper, since method handles can share the adapter.
    pub(in crate::wasm::bytecode) fn failure_frames(
        self,
        release: u16,
    ) -> Option<Vec<PlatformFrame>> {
        if release < 21 {
            return None;
        }
        let line = |old, new| if release == 21 { old } else { new };
        let accessor = "jdk.internal.reflect.DirectMethodHandleAccessor";
        let mut frames = match self {
            Self::ConversionFailure(call, null_target) => {
                let mut frames = call.invocation_frames(release, false, false);
                frames[0].line = match (call, null_target.is_some()) {
                    (Call::Invoke, false) => line(107, 108),
                    (Call::Invoke, true) => line(113, 114),
                    (_, false) => 65,
                    (_, true) => 70,
                };
                return Some(frames);
            }
            Self::WrapNull(call) | Self::WrapCast(call) => {
                let mut frames = call.invocation_frames(release, false, true);
                frames[0].line = match (self, call) {
                    (Self::WrapNull(_), Call::Invoke) => line(115, 116),
                    (Self::WrapCast(_), Call::Invoke) => line(109, 110),
                    (Self::WrapNull(_), _) => 72,
                    _ => 67,
                };
                return Some(frames);
            }
            Self::ExecutableArity(Call::Construct) => {
                let mut frames = Call::Construct.invocation_frames(release, false, false);
                frames[0].line = 59;
                return Some(frames);
            }
            Self::NullReceiver { accessible: false } => {
                return Some(vec![platform_frame(
                    release,
                    "java.lang.reflect.Method",
                    "invoke",
                    Some("Method.java".into()),
                    line(572, 557),
                )]);
            }
            Self::NullReceiver { accessible: true }
            | Self::InvalidReceiver
            | Self::ExecutableArity(Call::Invoke) => {
                Call::Invoke.invocation_frames(release, false, false)
            }
            _ => return None,
        };
        let (method, check, invoke) = match self {
            Self::ExecutableArity(_) => ("checkArgumentCount", line(329, 324), line(101, 102)),
            Self::InvalidReceiver => ("checkReceiver", line(197, 199), line(99, 100)),
            _ => ("checkReceiver", line(196, 197), line(99, 100)),
        };
        frames[0].line = invoke;
        frames.insert(
            0,
            platform_frame(
                release,
                accessor,
                method,
                Some("DirectMethodHandleAccessor.java".into()),
                check,
            ),
        );
        Some(frames)
    }
}

impl super::InvokeHelper {
    pub(in crate::wasm::bytecode) fn conversion_frames(self, release: u16) -> Vec<PlatformFrame> {
        use super::Primitive;
        let conversion = |method: &str, line| {
            platform_frame(
                release,
                "sun.invoke.util.ValueConversions",
                method,
                Some("ValueConversions.java".into()),
                line,
            )
        };
        match self {
            Self::UnboxCause(target) => {
                let line = match target {
                    Primitive::Int => 81,
                    Primitive::Byte => 90,
                    Primitive::Short => 99,
                    Primitive::Boolean => 108,
                    Primitive::Char => 117,
                    Primitive::Long => 126,
                    Primitive::Float => 135,
                    Primitive::Double => 144,
                    Primitive::Void => unreachable!(),
                };
                let wrapper = target.wrapper().rsplit('/').next().unwrap();
                vec![conversion(&format!("unbox{wrapper}"), line)]
            }
            Self::NumberCastCause => vec![conversion("primitiveConversion", 247)],
            Self::CastCause { unboxing } => {
                let mut frames = vec![platform_frame(
                    release,
                    "java.lang.Class",
                    "cast",
                    Some("Class.java".into()),
                    if release == 21 { 4067 } else { 3492 },
                )];
                if unboxing {
                    frames.push(conversion("primitiveConversion", 252));
                }
                frames
            }
            _ => Vec::new(),
        }
    }
}
