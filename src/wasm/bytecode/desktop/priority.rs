//! Image owns a protected float. The raster and image codecs use the same
//! logical indices for width, height, format, pixels, stride and offset.
//! Resolve these indices only for native image subclasses, before encoding.
//! User bytecode and reflection already use physical Java field slots.
use super::*;

pub(in crate::wasm::bytecode) fn resolve<R: Read + Seek>(l: &Linker<R>, code: &mut [W<'static>]) {
    let classes = [
        BufferedImage.name(),
        VolatileImage.name(),
        SunVolatileImage.name(),
        BaseMultiResolutionImage.name(),
        Builtin::Renderable(crate::wasm::bytecode::renderable::Class::ToolkitImage).name(),
    ]
    .map(|name| l.classes.loaded(name));
    for op in code {
        if let W::StructGet {
            struct_type_index,
            field_index,
        }
        | W::StructSet {
            struct_type_index,
            field_index,
        } = op
            && classes.contains(&Some(*struct_type_index))
        {
            *field_index += 1;
        }
    }
}

pub(super) fn initialize<R: Read + Seek>(
    receiver: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let image = l.classes.load_builtin(Builtin::Desktop(Image));
    c.extend([
        W::LocalGet(receiver),
        W::RefCastNonNull(HeapType::Concrete(image)),
        W::F32Const(0.5.into()),
        W::StructSet {
            struct_type_index: image,
            field_index: 0,
        },
    ]);
}
