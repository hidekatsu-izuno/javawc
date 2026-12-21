//! Equality, hash and diagnostic text use the public layout of each color model.
use super::*;
const INT: ValType = ValType::I32;
pub(super) fn identity<R: Read + Seek>(
    class: u32,
    owner: Class,
    hash: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::{
        desktop::image_op::{begin, end},
        documents::cast,
    };
    use W::*;
    const E: BlockType = BlockType::Empty;
    const N: u32 = 2;
    const I: u32 = 3;
    const HASH: u32 = 4;
    const ARRAY_HASH: u32 = 5;
    const LIMIT: u32 = 6;
    const LEFT: u32 = 7;
    const RIGHT: u32 = 8;
    if owner == ColorModel {
        c.push(LocalGet(0));
        if hash {
            c.push(Call(static_call(
                class,
                Builtin::System,
                "identityHashCode",
                "(Ljava/lang/Object;)I",
                l,
            )?));
        } else {
            c.extend([LocalGet(1), RefEq]);
        }
        return Ok(vec![]);
    }
    let model = Builtin::Desktop(owner);
    let ints = l.classes.load("[I")?;
    let unequal = [I32Ne, If(E), I32Const(0), Return, End];
    if hash {
        c.extend([I32Const(7), LocalSet(HASH)]);
    } else {
        c.extend([
            LocalGet(1),
            RefTestNonNull(HeapType::Concrete(class)),
            I32Eqz,
            If(E),
            I32Const(0),
            Return,
            End,
        ]);
    }
    let mut names = vec![
        "getPixelSize",
        "getComponentSize",
        "getTransparency",
        "hasAlpha",
        "isAlphaPremultiplied",
        "getNumComponents",
        "getColorSpace",
        "getTransferType",
    ];
    if owner == IndexColorModel {
        names.extend(["getRGBs", "getMapSize", "getTransparentPixel"]);
    } else if owner == PackedColorModel {
        names.push("getMasks");
    }
    for name in names {
        if hash {
            c.extend([LocalGet(HASH), I32Const(89), I32Mul]);
        }
        match name {
            "getComponentSize" | "getMasks" => {
                let get = virtual_call(model, name, "()[I", l)?;
                let arrays = Builtin::Streams(crate::wasm::bytecode::streams::Class::Arrays);
                c.extend([LocalGet(0), Call(get)]);
                if hash {
                    c.push(Call(static_call(class, arrays, "hashCode", "([I)I", l)?));
                } else {
                    c.extend([
                        LocalGet(1),
                        Call(get),
                        Call(static_call(class, arrays, "equals", "([I[I)Z", l)?),
                        I32Eqz,
                        If(E),
                        I32Const(0),
                        Return,
                        End,
                    ]);
                }
            }
            "getColorSpace" => {
                let get = virtual_call(model, name, "()Ljava/awt/color/ColorSpace;", l)?;
                c.extend([LocalGet(0), Call(get)]);
                if hash {
                    c.push(Call(virtual_call(
                        color_space::SPACE,
                        "hashCode",
                        "()I",
                        l,
                    )?));
                } else {
                    c.extend([
                        LocalGet(1),
                        Call(get),
                        RefEq,
                        I32Eqz,
                        If(E),
                        I32Const(0),
                        Return,
                        End,
                    ]);
                }
            }
            "getRGBs" => {
                let rgb = virtual_call(model, "getRGBs", "([I)V", l)?;
                let size = virtual_call(model, "getMapSize", "()I", l)?;
                let depth = virtual_call(model, "getPixelSize", "()I", l)?;
                c.extend([LocalGet(0), Call(size), LocalSet(N)]);

                if !hash {
                    c.extend([LocalGet(1), Call(size), LocalGet(N)]);
                    c.extend(unequal.clone());
                }
                for (receiver, slot) in
                    [(0, LEFT), (1, RIGHT)]
                        .into_iter()
                        .take(if hash { 1 } else { 2 })
                {
                    c.extend([
                        LocalGet(receiver),
                        LocalGet(N),
                        ArrayNewDefault(ints),
                        LocalTee(slot),
                        Call(rgb),
                    ]);
                }
                if hash {
                    // The JDK hashes the padded table, including unused zero entries.
                    c.extend([
                        I32Const(1),
                        LocalSet(ARRAY_HASH),
                        I32Const(1),
                        LocalGet(0),
                        Call(depth),
                        I32Shl,
                        LocalSet(LIMIT),
                    ]);
                    for minimum in [I32Const(256), LocalGet(N)] {
                        c.extend([
                            minimum.clone(),
                            LocalGet(LIMIT),
                            I32GtU,
                            If(E),
                            minimum,
                            LocalSet(LIMIT),
                            End,
                        ]);
                    }
                    begin(I, LIMIT, c);
                    c.extend([
                        LocalGet(ARRAY_HASH),
                        I32Const(31),
                        I32Mul,
                        LocalGet(I),
                        LocalGet(N),
                        I32LtU,
                        If(BlockType::Result(INT)),
                        LocalGet(LEFT),
                        cast(ints),
                        LocalGet(I),
                        ArrayGet(ints),
                        Else,
                        I32Const(0),
                        End,
                        I32Add,
                        LocalSet(ARRAY_HASH),
                    ]);
                    end(I, c);
                    c.push(LocalGet(ARRAY_HASH));
                } else {
                    begin(I, N, c);
                    for slot in [LEFT, RIGHT] {
                        c.extend([LocalGet(slot), cast(ints), LocalGet(I), ArrayGet(ints)]);
                    }
                    c.extend(unequal.clone());
                    let valid = virtual_call(model, "isValid", "(I)Z", l)?;
                    for slot in [0, 1] {
                        c.extend([LocalGet(slot), LocalGet(I), Call(valid)]);
                    }
                    c.extend(unequal.clone());
                    end(I, c);
                    continue;
                }
            }
            _ => {
                let desc = if matches!(name, "hasAlpha" | "isAlphaPremultiplied") {
                    "()Z"
                } else {
                    "()I"
                };
                let get = virtual_call(model, name, desc, l)?;
                c.extend([LocalGet(0), Call(get)]);
                if !hash {
                    c.extend([LocalGet(1), Call(get)]);
                    c.extend(unequal.clone());
                }
            }
        }
        if hash {
            c.extend([I32Add, LocalSet(HASH)]);
        }
    }
    c.push(if hash { LocalGet(HASH) } else { I32Const(1) });
    let mut locals = vec![INT; if hash { 6 } else { 5 }];
    locals.extend([PAYLOAD; 2]);
    Ok(locals)
}

pub(super) fn text<R: Read + Seek>(
    class: u32,
    owner: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use W::*;
    let model = Builtin::Desktop(owner);
    if owner == DirectColorModel {
        let hex = static_call(
            class,
            Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int),
            "toHexString",
            "(I)Ljava/lang/String;",
            l,
        )?;
        for (label, name) in [
            ("DirectColorModel: rmask=", "getRedMask"),
            (" gmask=", "getGreenMask"),
            (" bmask=", "getBlueMask"),
            (" amask=", "getAlphaMask"),
        ] {
            c.extend([
                literal(label, l),
                LocalGet(0),
                Call(virtual_call(model, name, "()I", l)?),
                Call(hex),
            ]);
        }
        c.push(Call(l.concatenate_strings(8)));
    } else {
        let indexed = owner == IndexColorModel;
        let mut parts = vec![
            (
                if indexed {
                    "IndexColorModel: #pixelBits = "
                } else {
                    "ColorModel: #pixelBits = "
                },
                "getPixelSize",
                "I",
            ),
            (" numComponents = ", "getNumComponents", "I"),
            (
                " color space = ",
                "getColorSpace",
                "Ljava/awt/color/ColorSpace;",
            ),
            (" transparency = ", "getTransparency", "I"),
        ];
        if indexed {
            parts.push((" transIndex   = ", "getTransparentPixel", "I"));
        }
        parts.extend([
            (" has alpha = ", "hasAlpha", "Z"),
            (" isAlphaPre = ", "isAlphaPremultiplied", "Z"),
        ]);
        let count = parts.len() as u32;
        for (label, name, ty) in parts {
            let arg = if ty.starts_with('L') {
                "Ljava/lang/Object;"
            } else {
                ty
            };
            c.extend([
                literal(label, l),
                LocalGet(0),
                Call(virtual_call(model, name, &format!("(){ty}"), l)?),
                Call(static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    &format!("({arg})Ljava/lang/String;"),
                    l,
                )?),
            ]);
        }
        c.push(Call(l.concatenate_strings(count * 2)));
    }
    Ok(())
}
