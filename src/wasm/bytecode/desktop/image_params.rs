//! WasmGC state and validation for ImageIO parameter objects.
use super::*;
use crate::wasm::bytecode::{
    documents::{cast, field},
    link::NULL_REF,
};

const I: ValType = ValType::I32;
// Fields inherited by both readers and writers, in order: source region,
// subsampling periods and offsets, bands, destination type and offset, controller.
pub(super) const BASE: &[ValType] = &[PAYLOAD, I, I, I, I, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD];
// Destination image, bands, minimum pass and number of passes.
pub(super) const READ: &[ValType] = &[PAYLOAD, PAYLOAD, I, I];
// Codec (0 generic, 1 BMP, 2 JPEG, 3 TIFF, 4 PNG, 5 GIF), locale, progressive mode, compression
// mode, type, quality, then the codec-specific top-down or optimize flag.
pub(super) const WRITE: &[ValType] = &[I, PAYLOAD, I, I, PAYLOAD, ValType::F32, I];
pub(super) const GIF_CODEC: i32 = 5;
const BMP: &[&str] = &[
    "BI_RGB",
    "BI_RLE8",
    "BI_RLE4",
    "BI_BITFIELDS",
    "BI_JPEG",
    "BI_PNG",
];
const QT: &str = "[Ljavax/imageio/plugins/jpeg/JPEGQTable;";
const HT: &str = "[Ljavax/imageio/plugins/jpeg/JPEGHuffmanTable;";
const TABLES: &str = "([Ljavax/imageio/plugins/jpeg/JPEGQTable;[Ljavax/imageio/plugins/jpeg/JPEGHuffmanTable;[Ljavax/imageio/plugins/jpeg/JPEGHuffmanTable;)V";
const NULL: W<'static> = W::RefNull(NULL_REF);
const BAD: Builtin = Builtin::IllegalArgumentException;
const STATE: Builtin = Builtin::IllegalStateException;
const UNSUPPORTED: Builtin = Builtin::UnsupportedOperationException;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(Class, bool),
    Tiling(usize),
    TiffTypes(bool),
    Get(u32),
    Set(u32),
    False,
    Null,
    Unsupported(&'static str),
    SourceRegion(bool),
    Offset(bool),
    Bands(u32, bool),
    Sample,
    Passes,
    MaxPass,
    DestinationType,
    HasController,
    Activate,
    Abstract,
    Compressed,
    Progressive,
    ProgressMode(bool),
    Mode(bool),
    Types,
    CompressionType(bool),
    Localized,
    Unset,
    Quality(bool),
    Lossless,
    Rate,
    Descriptions,
    Values,
    HasTables(u32),
    Tables(u32, bool),
    Table(u32, &'static str),
}
// JPEG subclasses append three arrays after their inherited fields.
fn start(c: Class) -> u32 {
    (BASE.len()
        + if c == JPEGImageReadParam {
            READ.len()
        } else {
            WRITE.len()
        }) as u32
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (IIOParam | ImageReadParam | ImageWriteParam | BMPImageWriteParam | JPEGImageReadParam, "<init>", "()V") => Self::Init(class, false),
        (ImageWriteParam | BMPImageWriteParam | JPEGImageWriteParam, "<init>", "(Ljava/util/Locale;)V") => Self::Init(class, true),
        (IIOParam, "getSourceRegion", "()Ljava/awt/Rectangle;") => Self::SourceRegion(false),
        (IIOParam, "setSourceRegion", "(Ljava/awt/Rectangle;)V") => Self::SourceRegion(true),
        (IIOParam, "setSourceSubsampling", "(IIII)V") => Self::Sample,
        (IIOParam, "getSourceXSubsampling", "()I") => Self::Get(1),
        (IIOParam, "getSourceYSubsampling", "()I") => Self::Get(2),
        (IIOParam, "getSubsamplingXOffset", "()I") => Self::Get(3),
        (IIOParam, "getSubsamplingYOffset", "()I") => Self::Get(4),
        (IIOParam, "getSourceBands", "()[I") => Self::Bands(5, false),
        (IIOParam, "setSourceBands", "([I)V") => Self::Bands(5, true),
        (IIOParam, "getDestinationType", "()Ljavax/imageio/ImageTypeSpecifier;") => Self::Get(6),
        (IIOParam, "setDestinationType", "(Ljavax/imageio/ImageTypeSpecifier;)V") => Self::Set(6),
        (IIOParam, "getDestinationOffset", "()Ljava/awt/Point;") => Self::Offset(false),
        (IIOParam, "setDestinationOffset", "(Ljava/awt/Point;)V") => Self::Offset(true),
        (IIOParam, "getController", "()Ljavax/imageio/IIOParamController;") => Self::Get(8),
        (IIOParam, "setController", "(Ljavax/imageio/IIOParamController;)V") => Self::Set(8),
        (IIOParam, "getDefaultController", "()Ljavax/imageio/IIOParamController;") => Self::Null,
        (IIOParam, "hasController", "()Z") => Self::HasController,
        (IIOParam, "activateController", "()Z") => Self::Activate,
        (IIOParamController, "activate", "(Ljavax/imageio/IIOParam;)Z") => Self::Abstract,
        (ImageReadParam, "setDestinationType", "(Ljavax/imageio/ImageTypeSpecifier;)V") => Self::DestinationType,
        (ImageReadParam, "setDestination", "(Ljava/awt/image/BufferedImage;)V") => Self::Set(9),
        (ImageReadParam, "getDestination", "()Ljava/awt/image/BufferedImage;") => Self::Get(9),
        (ImageReadParam, "getDestinationBands", "()[I") => Self::Bands(10, false),
        (ImageReadParam, "setDestinationBands", "([I)V") => Self::Bands(10, true),
        (ImageReadParam, "setSourceProgressivePasses", "(II)V") => Self::Passes,
        (ImageReadParam, "getSourceMinProgressivePass", "()I") => Self::Get(11),
        (ImageReadParam, "getSourceNumProgressivePasses", "()I") => Self::Get(12),
        (ImageReadParam, "getSourceMaxProgressivePass", "()I") => Self::MaxPass,
        (ImageReadParam, "canSetSourceRenderSize", "()Z") => Self::False,
        (ImageReadParam, "getSourceRenderSize", "()Ljava/awt/Dimension;") => Self::Null,
        (ImageReadParam, "setSourceRenderSize", "(Ljava/awt/Dimension;)V") => Self::Unsupported("Can't set source render size!"),
        (TiffWriteParam,"<init>","()V")=>Self::Init(class,false),
        (TiffWriteParam,"canWriteTiles","()Z")=>Self::Tiling(0),
        (TiffWriteParam,"getPreferredTileSizes","()[Ljava/awt/Dimension;")=>Self::Null,
        (TiffWriteParam,"getTilingMode","()I")=>Self::Get(16),
        (TiffWriteParam,"setTilingMode","(I)V")=>Self::Tiling(1),
        (TiffWriteParam,"setTiling","(IIII)V")=>Self::Tiling(2),
        (TiffWriteParam,"unsetTiling","()V")=>Self::Tiling(3),
        (TiffWriteParam,"getTileWidth","()I")=>Self::Tiling(4),
        (TiffWriteParam,"getTileHeight","()I")=>Self::Tiling(5),
        (TiffWriteParam,"getTileGridXOffset" | "getTileGridYOffset","()I")=>Self::Tiling(6),
        (TiffWriteParam,"getCompressionTypes","()[Ljava/lang/String;")=>Self::TiffTypes(false),
        (TiffWriteParam,"setCompressionType","(Ljava/lang/String;)V")=>Self::TiffTypes(true),
        (ImageWriteParam, "getLocale", "()Ljava/util/Locale;") => Self::Get(10),
        (ImageWriteParam, "canWriteTiles" | "canOffsetTiles", "()Z") => Self::False,
        (ImageWriteParam, "getTilingMode", "()I") => Self::Unsupported("Tiling not supported"),
        (ImageWriteParam, "getTileWidth" | "getTileHeight" | "getTileGridXOffset" | "getTileGridYOffset", "()I") => Self::Unsupported("Tiling not supported!"),
        (ImageWriteParam, "setTilingMode", "(I)V") => Self::Unsupported("Tiling not supported!"),
        (ImageWriteParam, "setTiling", "(IIII)V") => Self::Unsupported("Tiling not supported!"),
        (ImageWriteParam, "unsetTiling", "()V") => Self::Unsupported("Tiling not supported!"),
        (ImageWriteParam, "getPreferredTileSizes", "()[Ljava/awt/Dimension;") => Self::Unsupported("Tiling not supported"),
        (ImageWriteParam, "canWriteProgressive", "()Z") => Self::Progressive,
        (ImageWriteParam, "getProgressiveMode", "()I") => Self::ProgressMode(false),
        (ImageWriteParam, "setProgressiveMode", "(I)V") => Self::ProgressMode(true),
        (ImageWriteParam, "canWriteCompressed", "()Z") => Self::Compressed,
        (ImageWriteParam, "getCompressionMode", "()I") => Self::Mode(false),
        (ImageWriteParam, "setCompressionMode", "(I)V") => Self::Mode(true),
        (ImageWriteParam, "getCompressionTypes", "()[Ljava/lang/String;") => Self::Types,
        (ImageWriteParam, "getCompressionType", STRING) => Self::CompressionType(false),
        (ImageWriteParam, "setCompressionType", "(Ljava/lang/String;)V") => Self::CompressionType(true),
        (ImageWriteParam, "getLocalizedCompressionTypeName", STRING) => Self::Localized,
        (ImageWriteParam | JPEGImageWriteParam, "unsetCompression", "()V") => Self::Unset,
        (ImageWriteParam | JPEGImageWriteParam, "isCompressionLossless", "()Z") => Self::Lossless,
        (ImageWriteParam, "getCompressionQuality", "()F") => Self::Quality(false),
        (ImageWriteParam, "setCompressionQuality", "(F)V") => Self::Quality(true),
        (ImageWriteParam, "getBitRate", "(F)F") => Self::Rate,
        (ImageWriteParam | JPEGImageWriteParam, "getCompressionQualityDescriptions", "()[Ljava/lang/String;") => Self::Descriptions,
        (ImageWriteParam | JPEGImageWriteParam, "getCompressionQualityValues", "()[F") => Self::Values,
        (BMPImageWriteParam, "isTopDown", "()Z") => Self::Get(15),
        (BMPImageWriteParam, "setTopDown", "(Z)V") => Self::Set(15),
        (JPEGImageWriteParam, "getOptimizeHuffmanTables", "()Z") => Self::Get(15),
        (JPEGImageWriteParam, "setOptimizeHuffmanTables", "(Z)V") => Self::Set(15),
        (JPEGImageReadParam | JPEGImageWriteParam, "areTablesSet", "()Z") => Self::HasTables(start(class)),
        (JPEGImageReadParam, "setDecodeTables", TABLES) => Self::Tables(start(class), true),
        (JPEGImageWriteParam, "setEncodeTables", TABLES) => Self::Tables(start(class), true),
        (JPEGImageReadParam, "unsetDecodeTables", "()V") => Self::Tables(start(class), false),
        (JPEGImageWriteParam, "unsetEncodeTables", "()V") => Self::Tables(start(class), false),
        (JPEGImageReadParam | JPEGImageWriteParam, "getQTables", "()[Ljavax/imageio/plugins/jpeg/JPEGQTable;") => Self::Table(start(class), QT),
        (JPEGImageReadParam | JPEGImageWriteParam, "getDCHuffmanTables", "()[Ljavax/imageio/plugins/jpeg/JPEGHuffmanTable;") => Self::Table(start(class) + 1, HT),
        (JPEGImageReadParam | JPEGImageWriteParam, "getACHuffmanTables", "()[Ljavax/imageio/plugins/jpeg/JPEGHuffmanTable;") => Self::Table(start(class) + 2, HT),
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init(IIOParam | ImageWriteParam, false) => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        c: u32,
        l: &mut Linker<R>,
        b: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use self::Method::*;
        let mut locals = vec![];
        match self {
            Tiling(op) => tiling(op, c, l, b),
            TiffTypes(setter) => {
                let names = &[
                    "CCITT RLE",
                    "CCITT T.4",
                    "CCITT T.6",
                    "LZW",
                    "JPEG",
                    "ZLib",
                    "PackBits",
                    "Deflate",
                    "Exif JPEG",
                ];
                if setter {
                    field(c, 12, 0, b);
                    b.extend([W::I32Const(2), W::I32Ne]);
                    check(STATE, "Compression mode not MODE_EXPLICIT!", l, b);
                    b.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                    ]);
                    for name in names {
                        b.extend([
                            W::LocalGet(1),
                            literal(name, l),
                            W::Call(l.string_equals()),
                            W::I32Or,
                        ]);
                    }
                    b.push(W::I32Eqz);
                    check(BAD, "Unknown compression type!", l, b);
                    b.push(W::End);
                    set(c, 13, W::LocalGet(1), b);
                } else {
                    strings(names, l, b)?;
                }
            }
            Init(owner, locale) => {
                set(c, 1, W::I32Const(1), b);
                set(c, 2, W::I32Const(1), b);
                set(
                    c,
                    7,
                    W::StructNewDefault(l.builtin_instance(Builtin::Desktop(Point))),
                    b,
                );
                if matches!(owner, ImageReadParam | JPEGImageReadParam) {
                    set(c, 12, W::I32Const(i32::MAX), b);
                }
                if locale {
                    set(c, 10, W::LocalGet(1), b);
                }
                if owner == TiffWriteParam {
                    for i in [9, 12, 16] {
                        set(c, i, W::I32Const(3), b);
                    }
                    set(c, 14, float(1.), b);
                }
                if matches!(owner, BMPImageWriteParam | JPEGImageWriteParam) {
                    let jpeg = owner == JPEGImageWriteParam;
                    set(c, 9, W::I32Const(if jpeg { 2 } else { 1 }), b);
                    set(c, 12, W::I32Const(3), b);
                    set(c, 13, literal(if jpeg { "JPEG" } else { BMP[0] }, l), b);
                    set(c, 14, float(if jpeg { 0.75 } else { 1. }), b);
                }
            }
            Get(n) => field(c, n, 0, b),
            Set(n) => set(c, n, W::LocalGet(1), b),
            False => b.push(W::I32Const(0)),
            Null => b.push(NULL),
            Abstract => b.push(W::Unreachable),
            Unsupported(m) => fail(UNSUPPORTED, m, l, b),
            DestinationType => {
                set(c, 6, W::LocalGet(1), b);
                set(c, 9, NULL, b);
            }
            HasController | HasTables(_) => {
                field(c, if let HasTables(n) = self { n } else { 8 }, 0, b);
                b.extend([W::RefIsNull, W::I32Eqz]);
            }
            Activate => {
                field(c, 8, 0, b);
                b.push(W::RefIsNull);
                check(STATE, "hasController() == false!", l, b);
                field(c, 8, 0, b);
                b.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::Desktop(IIOParamController),
                        "activate",
                        "(Ljavax/imageio/IIOParam;)Z",
                        l,
                    )?),
                ]);
            }
            Sample => {
                for (axis, m) in [
                    (1, "sourceXSubsampling <= 0!"),
                    (2, "sourceYSubsampling <= 0!"),
                ] {
                    b.extend([W::LocalGet(axis), W::I32Const(0), W::I32LeS]);
                    check(BAD, m, l, b);
                }
                for (axis, m) in [
                    (1, "subsamplingXOffset out of range!"),
                    (2, "subsamplingYOffset out of range!"),
                ] {
                    b.extend([W::LocalGet(axis + 2), W::LocalGet(axis), W::I32GeU]);
                    check(BAD, m, l, b);
                }
                field(c, 0, 0, b);
                b.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                let rect = l.builtin_instance(Builtin::Desktop(Rectangle));
                for n in 2..=3 {
                    field(c, 0, 0, b);
                    b.extend([cast(rect), get(rect, n), W::LocalGet(n + 1), W::I32LeS]);
                    check(STATE, "region contains no pixels!", l, b);
                }
                b.push(W::End);
                for n in 1..=4 {
                    set(c, n, W::LocalGet(n), b);
                }
            }
            Passes => {
                b.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
                check(BAD, "minPass < 0!", l, b);
                b.extend([W::LocalGet(2), W::I32Const(0), W::I32LeS]);
                check(BAD, "numPasses <= 0!", l, b);
                b.extend([
                    W::LocalGet(2),
                    W::I32Const(i32::MAX),
                    W::I32Ne,
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::I32Add,
                    W::I32Const(1),
                    W::I32Sub,
                    W::I32Const(0),
                    W::I32LtS,
                    W::I32And,
                ]);
                check(BAD, "minPass + numPasses - 1 > INTEGER.MAX_VALUE!", l, b);
                set(c, 11, W::LocalGet(1), b);
                set(c, 12, W::LocalGet(2), b);
            }
            MaxPass => {
                field(c, 12, 0, b);
                b.extend([
                    W::I32Const(i32::MAX),
                    W::I32Eq,
                    W::If(BlockType::Result(I)),
                    W::I32Const(i32::MAX),
                    W::Else,
                ]);
                field(c, 11, 0, b);
                field(c, 12, 0, b);
                b.extend([W::I32Add, W::I32Const(1), W::I32Sub, W::End]);
            }
            SourceRegion(setter) | Offset(setter) => {
                let region = matches!(self, SourceRegion(_));
                let t =
                    l.builtin_instance(Builtin::Desktop(if region { Rectangle } else { Point }));
                let index = if region { 0 } else { 7 };
                if setter {
                    b.extend([W::LocalGet(1), W::RefIsNull]);
                    if region {
                        b.extend([W::If(BlockType::Empty)]);
                        set(c, index, NULL, b);
                        b.extend([W::Return, W::End]);
                        for (n, m) in [
                            (0, "sourceRegion.x < 0!"),
                            (1, "sourceRegion.y < 0!"),
                            (2, "sourceRegion.width <= 0!"),
                            (3, "sourceRegion.height <= 0!"),
                        ] {
                            field(t, n, 1, b);
                            b.extend([W::I32Const(0), if n < 2 { W::I32LtS } else { W::I32LeS }]);
                            check(BAD, m, l, b);
                        }
                        for (n, m) in [
                            (2, "sourceRegion.width <= subsamplingXOffset!"),
                            (3, "sourceRegion.height <= subsamplingYOffset!"),
                        ] {
                            field(t, n, 1, b);
                            field(c, n + 1, 0, b);
                            b.push(W::I32LeS);
                            check(STATE, m, l, b);
                        }
                    } else {
                        check(BAD, "destinationOffset == null!", l, b);
                    }
                    b.extend([W::LocalGet(0), cast(c)]);
                } else {
                    field(c, index, 0, b);
                    b.extend([
                        W::LocalTee(1),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        NULL,
                        W::Return,
                        W::End,
                    ]);
                    locals.push(PAYLOAD);
                }
                for n in 0..if region { 4 } else { 2 } {
                    field(t, n, 1, b);
                }
                b.push(W::StructNew(t));
                if setter {
                    b.push(put(c, index));
                }
            }
            Bands(n, true) => {
                let a = l.classes.load("[I")?;
                locals.extend([PAYLOAD, I, I]);
                validate_bands(a, l, b);
                b.extend([W::LocalGet(0), cast(c)]);
                copy_array(a, 1, 2, b);
                b.push(put(c, n));
            }
            Bands(_, false) | Table(_, _) => {
                let (n, kind) = match self {
                    Bands(n, _) => (n, "[I"),
                    Table(n, k) => (n, k),
                    _ => unreachable!(),
                };
                locals.extend([PAYLOAD, PAYLOAD]);
                field(c, n, 0, b);
                b.push(W::LocalSet(1));
                copy_array(l.classes.load(kind)?, 1, 2, b);
            }
            Tables(base, setter) => {
                if setter {
                    let q = l.classes.load(QT)?;
                    let h = l.classes.load(HT)?;
                    for (n, a) in [(1, q), (2, h), (3, h)] {
                        b.extend([W::LocalGet(n), W::RefIsNull]);
                        check(BAD, "Invalid JPEG table arrays", l, b);
                        b.extend([
                            W::LocalGet(n),
                            cast(a),
                            W::ArrayLen,
                            W::I32Const(4),
                            W::I32GtU,
                        ]);
                        check(BAD, "Invalid JPEG table arrays", l, b);
                    }
                    b.extend([
                        W::LocalGet(2),
                        cast(h),
                        W::ArrayLen,
                        W::LocalGet(3),
                        cast(h),
                        W::ArrayLen,
                        W::I32Ne,
                    ]);
                    check(BAD, "Invalid JPEG table arrays", l, b);
                    locals.push(PAYLOAD);
                    for (n, a) in [(1, q), (2, h), (3, h)] {
                        b.extend([W::LocalGet(0), cast(c)]);
                        copy_array(a, n, 4, b);
                        b.push(put(c, base + n - 1));
                    }
                } else {
                    for n in 0..3 {
                        set(c, base + n, NULL, b);
                    }
                }
            }
            _ => self.compression(c, l, b)?,
        }
        Ok(locals)
    }

    fn compression<R: Read + Seek>(
        self,
        c: u32,
        l: &mut Linker<R>,
        b: &mut Vec<W<'static>>,
    ) -> Result<()> {
        use self::Method::*;
        match self {
            Compressed => {
                can_compress(c, l, b);
                return Ok(());
            }
            Progressive => {
                progressive(c, b);
                return Ok(());
            }
            ProgressMode(setter) => {
                progressive(c, b);
                b.push(W::I32Eqz);
                check(UNSUPPORTED, "Progressive output not supported", l, b);
                if setter {
                    validate_mode(l, b);
                    b.extend([W::LocalGet(1), W::I32Const(2), W::I32Eq]);
                    check(
                        BAD,
                        "MODE_EXPLICIT not supported for progressive output",
                        l,
                        b,
                    );
                    set(c, 11, W::LocalGet(1), b);
                } else {
                    field(c, 11, 0, b);
                }
                return Ok(());
            }
            _ => {}
        }
        can_compress(c, l, b);
        b.push(W::I32Eqz);
        let unsupported = match self {
            Types | CompressionType(true) | Unset | Lossless | Quality(true) => {
                "Compression not supported"
            }
            _ => "Compression not supported.",
        };
        check(UNSUPPORTED, unsupported, l, b);
        match self {
            Mode(setter) => {
                if setter {
                    is_gif(c, b);
                    b.extend([W::LocalGet(1), W::I32Eqz, W::I32And]);
                    check(UNSUPPORTED, "MODE_DISABLED is not supported.", l, b);
                    validate_mode(l, b);
                    set(c, 12, W::LocalGet(1), b);
                    b.extend([
                        W::LocalGet(1),
                        W::I32Const(2),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    reset(c, l, b);
                    b.push(W::End);
                } else {
                    field(c, 12, 0, b);
                }
                return Ok(());
            }
            Types => {
                is_jpeg(c, b);
                b.push(W::If(BlockType::Result(PAYLOAD)));
                strings(&["JPEG"], l, b)?;
                b.push(W::Else);
                is_png(c, b);
                b.push(W::If(BlockType::Result(PAYLOAD)));
                strings(&["Deflate"], l, b)?;
                b.push(W::Else);
                is_gif(c, b);
                b.push(W::If(BlockType::Result(PAYLOAD)));
                strings(gif_types(l.classes.target_release()), l, b)?;
                b.push(W::Else);
                strings(BMP, l, b)?;
                b.extend([W::End, W::End, W::End]);
                return Ok(());
            }
            _ => {}
        }
        field(c, 12, 0, b);
        b.extend([W::I32Const(2), W::I32Ne]);
        check(STATE, "Compression mode not MODE_EXPLICIT!", l, b);
        match self {
            CompressionType(true) => {
                b.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                is_jpeg(c, b);
                b.extend([
                    W::If(BlockType::Result(I)),
                    W::LocalGet(1),
                    literal("JPEG", l),
                    W::Call(l.string_equals()),
                    W::Else,
                ]);
                is_png(c, b);
                b.extend([
                    W::If(BlockType::Result(I)),
                    W::LocalGet(1),
                    literal("Deflate", l),
                    W::Call(l.string_equals()),
                    W::Else,
                ]);
                is_gif(c, b);
                b.push(W::If(BlockType::Result(I)));
                for (index, names) in [gif_types(l.classes.target_release()), BMP]
                    .into_iter()
                    .enumerate()
                {
                    if index != 0 {
                        b.push(W::Else);
                    }
                    b.push(W::I32Const(0));
                    for name in names {
                        b.extend([
                            W::LocalGet(1),
                            literal(name, l),
                            W::Call(l.string_equals()),
                            W::I32Or,
                        ]);
                    }
                }
                b.extend([W::End, W::End, W::End, W::I32Eqz]);
                check(BAD, "Unknown compression type!", l, b);
                b.push(W::End);
                set(c, 13, W::LocalGet(1), b);
                return Ok(());
            }
            CompressionType(false) => {
                field(c, 13, 0, b);
                return Ok(());
            }
            Unset => {
                reset(c, l, b);
                return Ok(());
            }
            Lossless => {
                is_jpeg(c, b);
                b.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
            }
            _ => {}
        }
        field(c, 13, 0, b);
        b.push(W::RefIsNull);
        check(STATE, "No compression type set!", l, b);
        match self {
            Localized => field(c, 13, 0, b),
            Lossless => b.push(W::I32Const(1)),
            Quality(false) => field(c, 14, 0, b),
            Quality(true) | Rate => {
                b.extend([
                    W::LocalGet(1),
                    float(0.),
                    W::F32Lt,
                    W::LocalGet(1),
                    float(1.),
                    W::F32Gt,
                    W::I32Or,
                ]);
                let message = if l.classes.target_release() == 8 {
                    "Quality out-of-bounds!"
                } else {
                    "Quality out of bounds!"
                };
                check(BAD, message, l, b);
                if matches!(self, Rate) {
                    b.push(float(-1.));
                } else {
                    set(c, 14, W::LocalGet(1), b);
                }
            }
            Descriptions | Values => {
                is_jpeg(c, b);
                is_png(c, b);
                b.push(W::I32Or);
                b.push(W::If(BlockType::Result(PAYLOAD)));
                if matches!(self, Values) {
                    b.extend([
                        float(0.),
                        float(0.3),
                        float(0.75),
                        float(1.),
                        W::ArrayNewFixed {
                            array_type_index: l.classes.load("[F")?,
                            array_size: 4,
                        },
                    ]);
                } else {
                    is_png(c, b);
                    b.push(W::If(BlockType::Result(PAYLOAD)));
                    strings(
                        &["High compression", "Medium compression", "Low compression"],
                        l,
                        b,
                    )?;
                    b.push(W::Else);
                    strings(
                        &["Low quality", "Medium quality", "Visually lossless"],
                        l,
                        b,
                    )?;
                    b.push(W::End);
                }
                b.extend([W::Else, NULL, W::End]);
            }
            _ => unreachable!(),
        }
        Ok(())
    }
}

fn get(c: u32, n: u32) -> W<'static> {
    W::StructGet {
        struct_type_index: c,
        field_index: n,
    }
}
fn put(c: u32, n: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: c,
        field_index: n,
    }
}
fn set(c: u32, n: u32, v: W<'static>, b: &mut Vec<W<'static>>) {
    b.extend([W::LocalGet(0), cast(c), v, put(c, n)]);
}
fn float(v: f32) -> W<'static> {
    W::F32Const(v.into())
}
fn fail<R: Read + Seek>(kind: Builtin, m: &str, l: &mut Linker<R>, b: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_message(l.exception(kind), literal(m, l), b);
}
fn check<R: Read + Seek>(kind: Builtin, m: &str, l: &mut Linker<R>, b: &mut Vec<W<'static>>) {
    b.push(W::If(BlockType::Empty));
    fail(kind, m, l, b);
    b.push(W::End);
}
fn is_jpeg(c: u32, b: &mut Vec<W<'static>>) {
    field(c, 9, 0, b);
    b.extend([W::I32Const(2), W::I32Eq]);
}
fn is_png(c: u32, b: &mut Vec<W<'static>>) {
    field(c, 9, 0, b);
    b.extend([W::I32Const(4), W::I32Eq]);
}
fn gif_types(release: u16) -> &'static [&'static str] {
    if release == 8 {
        &["LZW", "lzw"]
    } else {
        &["LZW"]
    }
}
fn is_gif(c: u32, b: &mut Vec<W<'static>>) {
    field(c, 9, 0, b);
    b.extend([W::I32Const(GIF_CODEC), W::I32Eq]);
}
fn progressive(c: u32, b: &mut Vec<W<'static>>) {
    is_gif(c, b);
    is_jpeg(c, b);
    b.push(W::I32Or);
    is_png(c, b);
    b.push(W::I32Or);
}
fn can_compress<R: Read + Seek>(c: u32, l: &Linker<R>, b: &mut Vec<W<'static>>) {
    field(c, 9, 0, b);
    b.extend([W::I32Eqz, W::I32Eqz]);
    if l.classes.target_release() == 8 {
        is_png(c, b);
        b.extend([W::I32Eqz, W::I32And]);
    }
}
fn reset<R: Read + Seek>(c: u32, l: &mut Linker<R>, b: &mut Vec<W<'static>>) {
    is_png(c, b);
    b.push(W::If(BlockType::Empty));
    set(c, 13, literal("Deflate", l), b);
    set(c, 14, float(0.5), b);
    b.push(W::Else);
    is_jpeg(c, b);
    b.push(W::If(BlockType::Empty));
    set(c, 14, float(0.75), b);
    b.push(W::Else);
    set(c, 13, NULL, b);
    set(c, 14, float(1.), b);
    b.extend([W::End, W::End]);
}
fn strings<R: Read + Seek>(
    names: &[&str],
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    for n in names {
        b.push(literal(n, l));
    }
    b.push(W::ArrayNewFixed {
        array_type_index: l.classes.load("[Ljava/lang/String;")?,
        array_size: names.len() as u32,
    });
    Ok(())
}
fn validate_mode<R: Read + Seek>(l: &mut Linker<R>, b: &mut Vec<W<'static>>) {
    b.extend([W::LocalGet(1), W::I32Const(3), W::I32GtU]);
    check(BAD, "Illegal value for mode!", l, b);
}
fn copy_array(a: u32, from: u32, tmp: u32, b: &mut Vec<W<'static>>) {
    b.extend([
        W::LocalGet(from),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NULL,
        W::Else,
        W::LocalGet(from),
        cast(a),
        W::ArrayLen,
        W::ArrayNewDefault(a),
        W::LocalTee(tmp),
        cast(a),
        W::I32Const(0),
        W::LocalGet(from),
        cast(a),
        W::I32Const(0),
        W::LocalGet(from),
        cast(a),
        W::ArrayLen,
        W::ArrayCopy {
            array_type_index_dst: a,
            array_type_index_src: a,
        },
        W::LocalGet(tmp),
        W::End,
    ]);
}
fn validate_bands<R: Read + Seek>(a: u32, l: &mut Linker<R>, b: &mut Vec<W<'static>>) {
    const OUTER: u32 = 3;
    const INNER: u32 = 4;
    b.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(OUTER),
        W::LocalGet(1),
        cast(a),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(a),
        W::LocalGet(OUTER),
        W::ArrayGet(a),
        W::I32Const(0),
        W::I32LtS,
    ]);
    check(BAD, "Band value < 0!", l, b);
    b.extend([
        W::I32Const(0),
        W::LocalSet(INNER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INNER),
        W::LocalGet(OUTER),
        W::I32GeU,
        W::BrIf(1),
    ]);
    for n in [OUTER, INNER] {
        b.extend([W::LocalGet(1), cast(a), W::LocalGet(n), W::ArrayGet(a)]);
    }
    b.push(W::I32Eq);
    check(BAD, "Duplicate band value!", l, b);
    for n in [INNER, OUTER] {
        b.extend([
            W::LocalGet(n),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(n),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    b.push(W::End);
}

// TIFF extends ImageWriteParam with tiling mode and the requested dimensions.
// A zero width indicates that setTiling has not yet been called.
fn tiling<R: Read + Seek>(op: usize, c: u32, l: &mut Linker<R>, b: &mut Vec<W<'static>>) {
    if op == 0 {
        b.push(W::I32Const(1));
        return;
    }
    if op == 1 {
        validate_mode(l, b);
        set(c, 16, W::LocalGet(1), b);
        b.extend([
            W::LocalGet(1),
            W::I32Const(2),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    } else {
        field(c, 16, 0, b);
        b.extend([W::I32Const(2), W::I32Ne]);
        check(STATE, "Tiling mode not MODE_EXPLICIT!", l, b);
    }
    match op {
        1 | 3 => {
            for n in [17, 18] {
                set(c, n, W::I32Const(0), b);
            }
        }
        2 => {
            b.extend([W::LocalGet(3), W::LocalGet(4), W::I32Or]);
            check(UNSUPPORTED, "Can't offset tiles!", l, b);
            for n in [1, 2] {
                b.extend([W::LocalGet(n), W::I32Const(0), W::I32LeS]);
                check(BAD, "tile dimensions are non-positive!", l, b);
            }
            set(c, 17, W::LocalGet(1), b);
            set(c, 18, W::LocalGet(2), b);
        }
        _ => {
            field(c, 17, 0, b);
            b.push(W::I32Eqz);
            check(STATE, "Tiling parameters not set!", l, b);
            if op == 6 {
                b.push(W::I32Const(0));
            } else {
                field(c, if op == 4 { 17 } else { 18 }, 0, b);
            }
        }
    }
}
