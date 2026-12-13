//! Java frames between a reflective accessor and the class initializer.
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
        if modern || matches!(self, Self::Get(_) | Self::Set(_)) {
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
                    add(accessor, "newConstructorAccessor", line(0, 0, 103, 104));
                    add(&factory, "newConstructorAccessor", line(0, 0, 200, 138));
                    add(ctor, "acquireConstructorAccessor", line(0, 0, 549, 546));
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
                    add(ctor, "newInstanceWithCaller", line(0, 0, 499, 496));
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
