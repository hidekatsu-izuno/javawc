//! DirectMethodHandle class initialization paths in the reference OpenJDK builds.
use crate::wasm::{
    archive_runtime::stack_trace::PlatformFrame,
    bytecode::{reflection::Kind, resource::lookup::platform_frame},
};

pub(in crate::wasm::bytecode) fn frames(kind: Kind, release: u16) -> Vec<PlatformFrame> {
    let line = |eight, eleven, twenty_one, twenty_five| match release {
        8 => eight,
        11 => eleven,
        21 => twenty_one,
        25 => twenty_five,
        _ => -1,
    };
    let mut frames = Vec::new();
    let mut add = |class: &str, method: &str, location| {
        let file = (release != 17).then(|| {
            let name = class.rsplit('.').next().unwrap().split('$').next().unwrap();
            format!("{name}.java")
        });
        frames.push(platform_frame(release, class, method, file, location));
    };
    let unsafe_class = if release == 8 {
        "sun.misc.Unsafe"
    } else {
        "jdk.internal.misc.Unsafe"
    };
    let direct = "java.lang.invoke.DirectMethodHandle";
    if kind == Kind::Constructor {
        add(unsafe_class, "allocateInstance", -2);
        add(direct, "allocateInstance", line(439, 482, 501, 500));
        return frames;
    }
    if release == 8 {
        add(unsafe_class, "ensureClassInitialized", -2);
    } else {
        add(unsafe_class, "ensureClassInitialized0", -2);
        add(
            unsafe_class,
            "ensureClassInitialized",
            line(0, 1042, 1160, 1169),
        );
    }
    if release <= 17 {
        let ensure = "java.lang.invoke.DirectMethodHandle$EnsureInitialized";
        add(ensure, "computeValue", line(330, 357, 0, 0));
        add(ensure, "computeValue", line(327, 354, 0, 0));
        add(
            "java.lang.ClassValue",
            "getFromHashMap",
            line(229, 228, 0, 0),
        );
        add(
            "java.lang.ClassValue",
            "getFromBackup",
            line(211, 210, 0, 0),
        );
        add("java.lang.ClassValue", "get", line(117, 116, 0, 0));
    }
    add(direct, "checkInitialized", line(351, 378, 383, 382));
    add(direct, "ensureInitialized", line(341, 368, 371, 370));
    if kind == Kind::Field {
        add(direct, "ensureInitialized", line(373, 400, 393, 392));
    } else {
        add(
            direct,
            "internalMemberNameEnsureInit",
            line(291, 318, 336, 335),
        );
    }
    frames
}
