//! Point2D methods that work with virtual coordinates.

use super::*;

pub(super) const POINT: Builtin = Builtin::Desktop(Point2D);
pub(super) const OBJECT: &str = "(Ljava/awt/geom/Point2D;)V";
pub(super) const MEASURE_POINT: &str = "(Ljava/awt/geom/Point2D;)D";
pub(super) const MEASURE_COORDINATES: &str = "(DD)D";
pub(super) const MEASURE_PAIR: &str = "(DDDD)D";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Target {
    Point,
    Coordinates,
    Pair,
}

pub(super) fn distance<R: Read + Seek>(
    target: Target,
    squared: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let delta = match target {
        Target::Pair => 4,
        Target::Point => 2,
        Target::Coordinates => 3,
    };
    if matches!(target, Target::Point) {
        require_argument(
            r#"invoke "java.awt.geom.Point2D.getX()""#,
            "pt",
            linker,
            code,
        );
    }
    for (axis, name) in ["getX", "getY"].into_iter().enumerate() {
        let axis = axis as u32;
        match target {
            Target::Pair => code.extend([W::LocalGet(axis), W::LocalGet(axis + 2)]),
            Target::Point | Target::Coordinates => {
                let getter = virtual_call(POINT, name, "()D", linker)?;
                if matches!(target, Target::Point) {
                    code.extend([W::LocalGet(1), W::Call(getter)]);
                } else {
                    code.push(W::LocalGet(axis + 1));
                }
                code.extend([W::LocalGet(0), W::Call(getter)]);
            }
        }
        code.extend([W::F64Sub, W::LocalTee(delta), W::LocalGet(delta), W::F64Mul]);
    }
    code.push(W::F64Add);
    if !squared {
        code.push(W::F64Sqrt);
    }
    Ok(vec![ValType::F64])
}

pub(super) fn copy_location<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    require_argument(
        r#"invoke "java.awt.geom.Point2D.getX()""#,
        "p",
        linker,
        code,
    );
    let setter = virtual_call(POINT, "setLocation", "(DD)V", linker)?;
    code.push(W::LocalGet(0));
    for name in ["getX", "getY"] {
        let getter = virtual_call(POINT, name, "()D", linker)?;
        code.extend([W::LocalGet(1), W::Call(getter)]);
    }
    code.push(W::Call(setter));
    Ok(())
}

pub(in crate::wasm::bytecode::desktop) fn clone<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (clone, _) = linker.special_call(
        class,
        &crate::java::classfile::MethodRef {
            class: Builtin::Object.name().into(),
            name: "clone".into(),
            descriptor: "()Ljava/lang/Object;".into(),
        },
        false,
    )?;
    code.extend([W::LocalGet(0), W::Call(clone)]);
    Ok(())
}
