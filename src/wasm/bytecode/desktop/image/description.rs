//! BufferedImage delegates the model and raster descriptions to their
//! runtime classes. The raster offset is measured in transfer elements.
use super::*;
use W::*;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    owner: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        l,
    )?;
    if owner == BufferedImage {
        let image = Builtin::Desktop(BufferedImage);
        let object = static_call(
            class,
            Builtin::String,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?;
        let hex = static_call(
            class,
            Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int),
            "toHexString",
            "(I)Ljava/lang/String;",
            l,
        )?;
        c.extend([
            literal("BufferedImage@", l),
            LocalGet(0),
            Call(virtual_call(Builtin::Object, "hashCode", "()I", l)?),
            Call(hex),
            literal(": type = ", l),
            LocalGet(0),
            Call(virtual_call(image, "getType", "()I", l)?),
            Call(number),
        ]);
        for (name, desc) in [
            ("getColorModel", "()Ljava/awt/image/ColorModel;"),
            ("getRaster", "()Ljava/awt/image/WritableRaster;"),
        ] {
            c.extend([
                literal(" ", l),
                LocalGet(0),
                Call(virtual_call(image, name, desc, l)?),
                Call(object),
            ]);
        }
        c.push(Call(l.concatenate_strings(8)));
        return Ok(());
    }
    let raster = Builtin::Desktop(Raster);
    let prefix = match owner {
        IntegerInterleavedRaster => "IntegerInterleavedRaster: width = ",
        ByteInterleavedRaster => "ByteInterleavedRaster: width = ",
        ShortInterleavedRaster => "ShortInterleavedRaster: width = ",
        BytePackedRaster => "BytePackedRaster: width = ",
        _ => unreachable!(),
    };
    let mut fields = vec![(prefix, "getWidth"), (" height = ", "getHeight")];
    match owner {
        IntegerInterleavedRaster => fields.push((" #Bands = ", "getNumBands")),
        BytePackedRaster => fields.push((" #channels ", "getNumBands")),
        _ => fields.push((" #numDataElements ", "getNumDataElements")),
    }
    if matches!(owner, IntegerInterleavedRaster | BytePackedRaster) {
        fields.extend([
            (" xOff = ", "getSampleModelTranslateX"),
            (" yOff = ", "getSampleModelTranslateY"),
        ]);
    }
    let mut parts = 2 * fields.len() as u32;
    for (label, name) in fields {
        c.extend([
            literal(label, l),
            LocalGet(0),
            Call(virtual_call(raster, name, "()I", l)?),
            Call(number),
        ]);
    }
    if matches!(owner, IntegerInterleavedRaster | ByteInterleavedRaster) {
        let byte = owner == ByteInterleavedRaster;
        c.push(literal(
            if byte {
                " dataOff[0] = "
            } else {
                " dataOffset[0] "
            },
            l,
        ));
        read(class, PIXEL_BASE, c);
        if byte {
            let component = Builtin::Desktop(ComponentSampleModel);
            let model = virtual_call(
                raster,
                "getSampleModel",
                "()Ljava/awt/image/SampleModel;",
                l,
            )?;
            let ints = l.classes.load("[I")?;
            c.extend([
                LocalGet(0),
                Call(model),
                Call(virtual_call(component, "getPixelStride", "()I", l)?),
                I32Mul,
                LocalGet(0),
                Call(model),
                Call(virtual_call(component, "getBandOffsets", "()[I", l)?),
                RefCastNonNull(HeapType::Concrete(ints)),
                I32Const(0),
                ArrayGet(ints),
                I32Add,
            ]);
        }
        c.push(Call(number));
        parts += 2;
    }
    c.push(Call(l.concatenate_strings(parts)));
    Ok(())
}
