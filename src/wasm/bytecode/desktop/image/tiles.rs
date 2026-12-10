//! The single writable tile exposed by a BufferedImage.

use super::*;

const RASTER: &str = "(II)Ljava/awt/image/WritableRaster;";
const INDICES: &str = "()[Ljava/awt/Point;";
const OBSERVER: &str = "(Ljava/awt/image/TileObserver;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Noop,
    Writers,
    Writable,
    View,
    Indices,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
        (TileObserver, "tileUpdate", "(Ljava/awt/image/WritableRenderedImage;IIZ)V") => Self::Abstract,
        (WritableRenderedImage, "addTileObserver" | "removeTileObserver", OBSERVER) => Self::Abstract,
        (WritableRenderedImage, "releaseWritableTile", "(II)V") => Self::Abstract,
        (WritableRenderedImage, "hasTileWriters", "()Z") => Self::Abstract,
        (WritableRenderedImage, "isTileWritable", "(II)Z") => Self::Abstract,
        (WritableRenderedImage, "getWritableTile", RASTER) => Self::Abstract,
        (WritableRenderedImage, "getWritableTileIndices", INDICES) => Self::Abstract,
        (BufferedImage, "addTileObserver" | "removeTileObserver", OBSERVER) => Self::Noop,
        (BufferedImage, "releaseWritableTile", "(II)V") => Self::Noop,
        (BufferedImage, "hasTileWriters", "()Z") => Self::Writers,
        (BufferedImage, "isTileWritable", "(II)Z") => Self::Writable,
        (BufferedImage, "getWritableTile", RASTER) => Self::View,
        (BufferedImage, "getWritableTileIndices", INDICES) => Self::Indices,
    }

    pub(in crate::wasm::bytecode::desktop) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Abstract) {
                ABSTRACT
            } else {
                0
            }
    }

    pub(in crate::wasm::bytecode::desktop) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Noop => {}
            Self::Writers => code.push(W::I32Const(1)),
            Self::Writable => {
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::I32Or,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    literal("Only 1 tile in image", linker),
                    code,
                );
                code.extend([W::End, W::I32Const(1)]);
            }
            Self::View => {
                read(class, KIND, code);
                code.push(W::LocalSet(3));
                raster::ensure_view(class, 3, linker, code);
                return Ok(vec![ValType::I32]);
            }
            Self::Indices => {
                let array = linker.classes.load("[Ljava/awt/Point;")?;
                let point = linker.builtin_instance(point::OWNER);
                code.extend([
                    W::StructNewDefault(point),
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 1,
                    },
                ]);
            }
        }
        Ok(Vec::new())
    }
}
