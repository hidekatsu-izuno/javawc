//! Java 25 defers static VarHandle initialization to the first supported
//! operation. Adapted calls go through the method handle filter instead of
//! the type-specific VarHandle.target() entry.
use super::*;
use crate::wasm::{
    archive_runtime::stack_trace::PlatformFrame, bytecode::resource::lookup::platform_frame,
};

#[derive(Clone, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Path {
    Adapted,
    Direct(String, Option<Primitive>),
}

impl Path {
    pub(super) fn select(
        mode: &str,
        primitive: Option<Primitive>,
        types: impl Iterator<Item = Type>,
    ) -> Self {
        if types.into_iter().all(|ty| match ty {
            Type::Primitive(p) => primitive == Some(p),
            Type::Reference(_) => primitive.is_none(),
        }) {
            Self::Direct(mode.into(), primitive)
        } else {
            Self::Adapted
        }
    }

    pub(in crate::wasm::bytecode) fn frames(&self) -> Vec<PlatformFrame> {
        let mut frames = Vec::new();
        let mut add = |class: &str, method: &str, line| {
            let file = class.rsplit('.').next().unwrap().split('$').next().unwrap();
            frames.push(platform_frame(
                25,
                class,
                method,
                Some(format!("{file}.java")),
                line,
            ));
        };
        let unsafe_class = "jdk.internal.misc.Unsafe";
        let lazy = "java.lang.invoke.LazyInitializingVarHandle";
        add(unsafe_class, "ensureClassInitialized0", -2);
        add(unsafe_class, "ensureClassInitialized", 1169);
        add(lazy, "initialize", 114);
        add(lazy, "ensureInitialized", 110);
        if let Self::Direct(mode, primitive) = self {
            add(lazy, "target", 71);
            let (ty, index) = match primitive {
                Some(Primitive::Boolean) => ("Booleans", 0),
                Some(Primitive::Byte) => ("Bytes", 1),
                Some(Primitive::Short) => ("Shorts", 2),
                Some(Primitive::Char) => ("Chars", 3),
                Some(Primitive::Int) => ("Ints", 4),
                Some(Primitive::Long) => ("Longs", 5),
                Some(Primitive::Float) => ("Floats", 6),
                Some(Primitive::Double) => ("Doubles", 7),
                Some(Primitive::Void) => unreachable!(),
                None => ("References", 8),
            };
            let access = match mode.as_str() {
                "get" | "getOpaque" | "getAcquire" | "getVolatile" => "ReadOnly",
                _ => "ReadWrite",
            };
            let class = format!("java.lang.invoke.VarHandle{ty}$FieldStatic{access}");
            // First executable lines in the Java 25 reference build.
            let lines = match mode.as_str() {
                "get" => [400, 425, 425, 425, 425, 425, 353, 353, 332],
                "set" => [456, 481, 481, 481, 481, 481, 409, 409, 388],
                "getVolatile" => [407, 432, 432, 432, 432, 432, 360, 360, 339],
                "setVolatile" => [464, 489, 489, 489, 489, 489, 417, 417, 396],
                "getAcquire" => [421, 446, 446, 446, 446, 446, 374, 374, 353],
                "setRelease" => [480, 505, 505, 505, 505, 505, 433, 433, 412],
                "getOpaque" => [414, 439, 439, 439, 439, 439, 367, 367, 346],
                "setOpaque" => [472, 497, 497, 497, 497, 497, 425, 425, 404],
                "compareAndSet" => [488, 513, 513, 513, 513, 513, 441, 441, 420],
                "compareAndExchange" => [498, 523, 523, 523, 523, 523, 451, 451, 430],
                "compareAndExchangeAcquire" => [507, 532, 532, 532, 532, 532, 460, 460, 439],
                "compareAndExchangeRelease" => [516, 541, 541, 541, 541, 541, 469, 469, 448],
                "weakCompareAndSetPlain" => [525, 550, 550, 550, 550, 550, 478, 478, 457],
                "weakCompareAndSet" => [534, 559, 559, 559, 559, 559, 487, 487, 466],
                "weakCompareAndSetAcquire" => [543, 568, 568, 568, 568, 568, 496, 496, 475],
                "weakCompareAndSetRelease" => [552, 577, 577, 577, 577, 577, 505, 505, 484],
                "getAndSet" => [561, 586, 586, 586, 586, 586, 514, 514, 493],
                "getAndSetAcquire" => [569, 594, 594, 594, 594, 594, 522, 522, 501],
                "getAndSetRelease" => [577, 602, 602, 602, 602, 602, 530, 530, 509],
                "getAndAdd" => [0, 610, 610, 610, 610, 610, 538, 538, 0],
                "getAndAddAcquire" => [0, 618, 618, 618, 618, 618, 546, 546, 0],
                "getAndAddRelease" => [0, 626, 626, 626, 626, 626, 554, 554, 0],
                "getAndBitwiseOr" => [585, 634, 634, 634, 634, 634, 0, 0, 0],
                "getAndBitwiseOrRelease" => [593, 642, 642, 642, 642, 642, 0, 0, 0],
                "getAndBitwiseOrAcquire" => [601, 650, 650, 650, 650, 650, 0, 0, 0],
                "getAndBitwiseAnd" => [609, 658, 658, 658, 658, 658, 0, 0, 0],
                "getAndBitwiseAndRelease" => [617, 666, 666, 666, 666, 666, 0, 0, 0],
                "getAndBitwiseAndAcquire" => [625, 674, 674, 674, 674, 674, 0, 0, 0],
                "getAndBitwiseXor" => [633, 682, 682, 682, 682, 682, 0, 0, 0],
                "getAndBitwiseXorRelease" => [641, 690, 690, 690, 690, 690, 0, 0, 0],
                "getAndBitwiseXorAcquire" => [649, 698, 698, 698, 698, 698, 0, 0, 0],
                _ => unreachable!("unknown access mode"),
            };
            add(&class, mode, lines[index]);
        }
        frames
    }
}
