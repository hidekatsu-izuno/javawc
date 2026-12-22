//! Clipped rectangular painting into a headless image surface.

use super::super::graphics::clip::{COMPLEX, HANDLE};
use super::*;
use crate::wasm::archive_runtime::Import;

pub(super) const DRAW: &str = "paintRectangle";
pub(super) const ARGS: &str = "(Ljava/awt/image/BufferedImage;IIIIIILjava/awt/Rectangle;)V";

const X: u32 = 1;
const Y: u32 = 2;
const WIDE: u32 = 3;
const TALL: u32 = 4;
const COLOR: u32 = 5;
// 0 paints a shape, 1 clears the target, 2 transfers image pixels.
const MODE: u32 = 6;
pub(super) const BLIT: i32 = 2;
const CLIP: u32 = 7;
const KIND_LOCAL: u32 = 8;
const LEFT: u32 = 9;
const TOP: u32 = 10;
const RIGHT: u32 = 11;
const BOTTOM: u32 = 12;
const COLUMN: u32 = 13;
const ROW: u32 = 14;
const SOURCE: u32 = 15;
const ADDRESS: u32 = 16;
const DESTINATION: u32 = 17;
const ALPHA: u32 = 18;
const TEMPORARY: u32 = 19;
const SOURCE_ALPHA: u32 = 20;
const PER_PIXEL: u32 = 21;
const FIRST: u32 = 22;
const LAST: u32 = 23;
const MULTIPLE: u32 = 24;
const CURSOR: u32 = 25;
const REGION: u32 = 26;
const ATTACHED: u32 = 27;
const RULE: u32 = 28;
const EXTRA: u32 = 29;
const COVERAGE: u32 = 30;
const DST_ALPHA: u32 = 31;
const SRC_WEIGHT: u32 = 32;
const DST_WEIGHT: u32 = 33;
const OPAQUE: i32 = 0xff00_0000u32 as i32;

pub(super) fn emit<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let image = linker.classes.load_builtin(Builtin::Desktop(BufferedImage));
    let pixels = linker.classes.load("[I")?;
    let encode = conversions(caller, true, linker)?;
    let decode = conversions(caller, false, linker)?;
    let blend = static_call(
        caller,
        GRAPHICS_OPERATIONS,
        composition::METHOD,
        composition::DESCRIPTOR,
        linker,
    )?;
    let index_color = static_call(
        caller,
        GRAPHICS_OPERATIONS,
        surface_index::METHOD,
        INDEX_SURFACE,
        linker,
    )?;
    read(image, KIND, code);
    code.push(W::LocalSet(KIND_LOCAL));
    for (origin, size, dimension, low, high) in [
        (X, WIDE, WIDTH, LEFT, RIGHT),
        (Y, TALL, HEIGHT, TOP, BOTTOM),
    ] {
        clip(image, origin, size, dimension, low, high, code);
    }
    code.extend([
        W::LocalGet(CLIP),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let rect = linker.classes.load_builtin(rectangle::OWNER);
    intersect_clip(rect, rectangle::X, rectangle::WIDTH, LEFT, RIGHT, code);
    intersect_clip(rect, rectangle::Y, rectangle::HEIGHT, TOP, BOTTOM, code);
    let region = linker.classes.load_builtin(Builtin::Desktop(DeviceClip));
    code.extend([
        W::LocalGet(CLIP),
        W::RefTestNonNull(HeapType::Concrete(region)),
        W::If(BlockType::Empty),
    ]);
    rectangle::get(region, CLIP, COMPLEX, code);
    code.extend([W::LocalTee(MULTIPLE), W::If(BlockType::Empty)]);
    rectangle::get(region, CLIP, HANDLE, code);
    code.extend([
        W::LocalSet(REGION),
        W::End,
        W::End,
        W::End,
        W::LocalGet(LEFT),
        W::LocalTee(FIRST),
        W::LocalSet(CURSOR),
        W::LocalGet(RIGHT),
        W::LocalSet(LAST),
    ]);
    channel(COLOR, 24, code);
    code.extend([
        W::LocalSet(SOURCE_ALPHA),
        W::LocalGet(MODE),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(MODE),
        W::LocalSet(RULE),
        W::I32Const(1),
        W::LocalSet(PER_PIXEL),
        W::Else,
        W::LocalGet(MODE),
        W::I32Const(16),
        W::I32ShrU,
        W::I32Const(255),
        W::I32And,
        W::LocalTee(RULE),
        W::If(BlockType::Empty),
        W::LocalGet(RULE),
        W::I32Const(9),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(MODE),
        W::I32Const(255),
        W::I32And,
        W::LocalSet(COVERAGE),
        W::LocalGet(SOURCE_ALPHA),
        W::LocalGet(MODE),
        W::I32Const(8),
        W::I32ShrU,
        W::I32Const(255),
        W::I32And,
        W::LocalTee(EXTRA),
    ]);
    alpha::mul255(code);
    code.extend([
        W::LocalSet(SOURCE_ALPHA),
        W::I32Const(1),
        W::LocalSet(PER_PIXEL),
        W::Else,
        W::LocalGet(SOURCE_ALPHA),
        W::I32Eqz,
        W::LocalGet(MODE),
        W::I32Const(1),
        W::I32Eq,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(SOURCE_ALPHA),
        W::I32Const(255),
        W::I32LtU,
        W::LocalGet(MODE),
        W::I32Const(1),
        W::I32Eq,
        W::I32Eqz,
        W::I32And,
    ]);
    // Even opaque blits into the default indexed cube use ordered dithering.
    // Solid shape fills still resolve a single palette entry for the whole span.
    indexed_surface(code);
    code.extend([
        W::LocalGet(MODE),
        W::I32Const(BLIT),
        W::I32Eq,
        W::I32And,
        W::I32Or,
        W::LocalSet(PER_PIXEL),
    ]);
    // Attached rasters may store each channel separately. Their sample
    // layout cannot be inferred from the BufferedImage format alone.
    read(image, attached::ORIGINAL, code);
    code.extend([W::LocalTee(ATTACHED), W::I32Eqz, W::If(BlockType::Empty)]);
    solid(image, encode, code);
    code.extend([
        W::LocalSet(SOURCE),
        W::End,
        W::End,
        W::End,
        W::LocalGet(TOP),
        W::LocalSet(ROW),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ROW),
        W::LocalGet(BOTTOM),
        W::I32GeS,
        W::BrIf(1),
        W::LocalGet(REGION),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(REGION),
        W::RefAsNonNull,
        W::LocalGet(ROW),
        W::LocalGet(CURSOR),
        W::LocalGet(LAST),
        W::Call(linker.import(Import::GraphicsClipSpan)),
        W::LocalSet(RIGHT),
        W::LocalSet(LEFT),
        W::End,
        W::LocalGet(PER_PIXEL),
        W::LocalGet(ATTACHED),
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    read(image, PIXELS, code);
    code.push(W::RefCastNonNull(HeapType::Concrete(pixels)));
    storage_offset(image, LEFT, ROW, code);
    code.extend([
        W::LocalGet(SOURCE),
        W::LocalGet(RIGHT),
        W::LocalGet(LEFT),
        W::I32Sub,
        W::ArrayFill(pixels),
    ]);
    advance_row(code);
    code.extend([
        W::Br(1),
        W::End,
        W::LocalGet(LEFT),
        W::LocalSet(COLUMN),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(COLUMN),
        W::LocalGet(RIGHT),
        W::I32GeS,
        W::BrIf(1),
    ]);
    // Read and write through the image color model for non-default rules.
    let surface = Builtin::Desktop(BufferedImage);
    code.extend([
        W::LocalGet(RULE),
        W::If(BlockType::Empty),
        // Src with a solid paint retains the unassociated color even when
        // multiplying by extra alpha makes the pixel fully transparent.
        W::LocalGet(MODE),
        W::I32Const(SOLID_FLAG),
        W::I32And,
        W::I32Eqz,
        W::I32Eqz,
        W::LocalGet(RULE),
        W::I32Const(2),
        W::I32Eq,
        W::I32And,
        W::LocalGet(COVERAGE),
        W::I32Const(255),
        W::I32Eq,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(COLOR),
        W::I32Const(0xffffff),
        W::I32And,
        W::LocalGet(SOURCE_ALPHA),
        W::I32Const(24),
        W::I32Shl,
        W::I32Or,
        W::LocalSet(TEMPORARY),
        W::Else,
        W::LocalGet(0),
        W::LocalGet(COLUMN),
        W::LocalGet(ROW),
        W::Call(virtual_call(surface, "getRGB", "(II)I", linker)?),
        W::LocalTee(DESTINATION),
        W::I32Const(24),
        W::I32ShrU,
        W::LocalSet(DST_ALPHA),
    ]);
    alpha::blend(
        [
            COLOR,
            DESTINATION,
            SOURCE_ALPHA,
            DST_ALPHA,
            RULE,
            EXTRA,
            SRC_WEIGHT,
            DST_WEIGHT,
            ALPHA,
            TEMPORARY,
        ],
        Some(COVERAGE),
        code,
    );
    code.push(W::End);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(COLUMN),
        W::LocalGet(ROW),
        W::LocalGet(TEMPORARY),
        W::Call(virtual_call(surface, "setRGB", "(III)V", linker)?),
        W::Else,
    ]);
    code.extend([
        W::LocalGet(ATTACHED),
        W::If(BlockType::Empty),
        W::LocalGet(COLOR),
        W::LocalSet(TEMPORARY),
        W::LocalGet(PER_PIXEL),
        W::If(BlockType::Empty),
        W::LocalGet(COLOR),
    ]);
    attached::transfer(image, COLUMN, ROW, None, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::Call(blend),
        W::LocalSet(TEMPORARY),
        W::End,
    ]);
    attached::transfer(image, COLUMN, ROW, Some(TEMPORARY), linker, code)?;
    code.push(W::Else);
    storage_offset(image, COLUMN, ROW, code);
    code.push(W::LocalSet(ADDRESS));
    access_pixel(image, pixels, code);
    access_pixel(image, pixels, code);
    code.extend([W::ArrayGet(pixels), W::LocalSet(DESTINATION)]);
    blended(image, blend, encode, decode, index_color, code);
    code.extend([
        W::ArraySet(pixels),
        W::End,
        W::End,
        W::LocalGet(COLUMN),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(COLUMN),
        W::Br(0),
        W::End,
        W::End,
    ]);
    advance_row(code);
    code.extend([W::Br(0), W::End, W::End]);
    let mut locals = vec![ValType::I32; (REGION - KIND_LOCAL) as usize];
    locals.push(ValType::Ref(wasm_encoder::RefType::EXTERNREF));
    locals.extend([ValType::I32; (DST_WEIGHT - ATTACHED + 1) as usize]);
    Ok(locals)
}

fn advance_row(code: &mut Vec<W<'static>>) {
    // Non-convex paths can cover more than one interval in a scanline.
    code.extend([
        W::LocalGet(MULTIPLE),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(RIGHT),
        W::LocalGet(LEFT),
        W::I32GtS,
        W::LocalGet(RIGHT),
        W::LocalGet(LAST),
        W::I32LtS,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(RIGHT),
        W::LocalSet(CURSOR),
        W::Else,
        W::LocalGet(FIRST),
        W::LocalSet(CURSOR),
        W::LocalGet(ROW),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(ROW),
        W::End,
        W::Else,
    ]);
    code.extend([
        W::LocalGet(ROW),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(ROW),
        W::End,
    ]);
}

fn clip(
    image: u32,
    origin: u32,
    size: u32,
    dimension: u32,
    low: u32,
    high: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(size),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(origin),
        W::I32Const(0),
        W::LocalGet(origin),
        W::I32Const(0),
        W::I32GeS,
        W::Select,
        W::LocalSet(low),
        W::LocalGet(origin),
        W::I64ExtendI32S,
        W::LocalGet(size),
        W::I64ExtendI32S,
        W::I64Add,
    ]);
    read(image, dimension, code);
    code.extend([W::LocalSet(high)]);
    // The signed sum fits i64. Compare before narrowing so large widths cannot wrap.
    code.extend([
        W::LocalGet(high),
        W::I64ExtendI32S,
        W::I64GtS,
        W::If(BlockType::Empty),
        W::Else,
    ]);
    code.extend([
        W::LocalGet(origin),
        W::LocalGet(size),
        W::I32Add,
        W::LocalSet(high),
        W::End,
        W::LocalGet(low),
        W::LocalGet(high),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
}

fn access_pixel(image: u32, pixels: u32, code: &mut Vec<W<'static>>) {
    read(image, PIXELS, code);
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(pixels)),
        W::LocalGet(ADDRESS),
    ]);
}

fn is_gray(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(KIND_LOCAL),
        W::I32Const(gray::BYTE_GRAY),
        W::I32GeU,
        W::LocalGet(KIND_LOCAL),
        W::I32Const(gray::SHORT_GRAY),
        W::I32LeU,
        W::I32And,
    ]);
}

fn grayscale(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(PER_PIXEL),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    short_gray(code);
    code.push(W::If(BlockType::Result(ValType::I32)));
    luminance([19_672, 38_621, 7_500], 0, code);
    code.extend([W::I32Const(8), W::I32ShrU, W::Else]);
    luminance([77, 150, 29], 128, code);
    code.extend([W::I32Const(8), W::I32ShrU, W::End, W::Else]);
    luminance([299, 587, 114], 0, code);
    code.extend([W::I32Const(257), W::I32Const(1)]);
    short_gray(code);
    code.extend([
        W::Select,
        W::I32Mul,
        W::I32Const(500),
        W::I32Add,
        W::I32Const(1000),
        W::I32DivU,
        W::End,
    ]);
}

fn short_gray(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(KIND_LOCAL),
        W::I32Const(gray::SHORT_GRAY),
        W::I32Eq,
    ]);
}

fn luminance(weights: [i32; 3], bias: i32, code: &mut Vec<W<'static>>) {
    code.push(W::I32Const(bias));
    for (shift, weight) in [16, 8, 0].into_iter().zip(weights) {
        channel(COLOR, shift, code);
        code.extend([W::I32Const(weight), W::I32Mul, W::I32Add]);
    }
}

fn packed_surface(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(KIND_LOCAL),
        W::I32Const(SHORT_RGB_565),
        W::I32GeU,
        W::LocalGet(KIND_LOCAL),
        W::I32Const(gray::BYTE_GRAY),
        W::I32LtU,
        W::I32And,
    ]);
}

fn pack_surface(format: FormatField, color: u32, code: &mut Vec<W<'static>>) {
    code.push(W::I32Const(0));
    for shift in [16, 8, 0] {
        channel(color, shift, code);
        code.push(W::I32Const(3));
        if shift == 8 {
            format.read(code);
            code.extend([W::I32Const(SHORT_RGB_565), W::I32Eq, W::I32Sub]);
        }
        code.push(W::I32ShrU);
        packed_shift(format, shift, code);
        code.extend([W::I32Shl, W::I32Or]);
    }
}

fn solid(image: u32, encode: Conversions, code: &mut Vec<W<'static>>) {
    let format = FormatField::image(image);
    is_gray(code);
    code.push(W::If(BlockType::Result(ValType::I32)));
    grayscale(code);
    code.push(W::Else);
    packed_surface(code);
    code.push(W::If(BlockType::Result(ValType::I32)));
    pack_surface(format, COLOR, code);
    code.push(W::Else);
    premultiplied(format, code);
    code.extend([
        W::LocalGet(MODE),
        W::I32Const(1),
        W::I32Eq,
        W::I32And,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    code.extend([W::LocalGet(SOURCE_ALPHA), W::I32Const(24), W::I32Shl]);
    for shift in [16, 8, 0] {
        channel(COLOR, shift, code);
        code.extend([
            W::LocalGet(SOURCE_ALPHA),
            W::LocalGet(SOURCE_ALPHA),
            W::I32Const(7),
            W::I32ShrU,
            W::I32Add,
            W::I32Mul,
            W::I32Const(8),
            W::I32ShrU,
            W::I32Const(shift),
            W::I32Shl,
            W::I32Or,
        ]);
    }
    code.push(W::Else);
    components(format, COLOR, ALPHA, true, encode, code);
    code.extend([W::End, W::End, W::End]);
}

fn indexed_surface(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(KIND_LOCAL),
        W::I32Const(palette::INDEXED),
        W::I32Eq,
    ]);
}

fn blended(
    image: u32,
    blend: u32,
    encode: Conversions,
    decode: Conversions,
    index_color: u32,
    code: &mut Vec<W<'static>>,
) {
    is_gray(code);
    code.push(W::If(BlockType::Result(ValType::I32)));
    for (color, destination) in [(SOURCE, false), (DESTINATION, true)] {
        code.push(W::LocalGet(color));
        if destination {
            code.push(W::I32Const(255));
        }
        code.push(W::LocalGet(SOURCE_ALPHA));
        if destination {
            code.push(W::I32Sub);
        }
        code.extend([W::I32Mul, W::LocalSet(TEMPORARY)]);
        short_gray(code);
        code.extend([
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(TEMPORARY),
            W::Else,
            W::LocalGet(TEMPORARY),
            W::I32Const(127),
            W::I32Add,
            W::I32Const(255),
            W::I32DivU,
            W::End,
        ]);
    }
    code.extend([W::I32Add, W::LocalSet(TEMPORARY)]);
    short_gray(code);
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(TEMPORARY),
        W::I32Const(255),
        W::I32DivU,
        W::Else,
        W::LocalGet(TEMPORARY),
        W::End,
        W::Else,
    ]);
    code.extend([
        W::LocalGet(KIND_LOCAL),
        W::I32Const(BYTE_ABGR_PRE),
        W::I32LeU,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    direct(image, blend, code);
    code.push(W::Else);
    let format = FormatField::image(image);
    code.push(W::LocalGet(COLOR));
    components(format, DESTINATION, ALPHA, false, decode, code);
    code.extend([W::I32Const(0), W::Call(blend), W::LocalSet(TEMPORARY)]);
    indexed_surface(code);
    // The dither lookup is for the default indexed cube only.
    code.push(W::If(BlockType::Result(ValType::I32)));
    read(image, color_model::MODEL, code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
    ]);
    read(image, color_model::MODEL, code);
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(encode.indexed)),
        W::StructGet {
            struct_type_index: encode.indexed,
            field_index: color_model::indexed::TABLE,
        },
        W::RefIsNull,
        W::End,
        W::Else,
        W::I32Const(0),
        W::End,
    ]);
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(TEMPORARY),
        W::LocalGet(COLUMN),
        W::LocalGet(ROW),
        W::Call(index_color),
        W::Else,
    ]);
    packed_surface(code);
    code.push(W::If(BlockType::Result(ValType::I32)));
    pack_surface(format, TEMPORARY, code);
    code.push(W::Else);
    components(format, TEMPORARY, ALPHA, true, encode, code);
    code.extend([W::End, W::End, W::End, W::End]);
}

fn direct(image: u32, blend: u32, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(COLOR));
    code.extend([
        W::LocalGet(KIND_LOCAL),
        W::I32Const(PACKED_BGR),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    swap_red_blue(DESTINATION, code);
    code.extend([W::Else, W::LocalGet(DESTINATION), W::End]);
    opaque_surface(code);
    code.extend([W::I32Const(OPAQUE), W::I32Mul, W::I32Or]);
    premultiplied(FormatField::image(image), code);
    code.extend([W::Call(blend), W::LocalSet(TEMPORARY)]);
    code.extend([
        W::LocalGet(KIND_LOCAL),
        W::I32Const(PACKED_BGR),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    swap_red_blue(TEMPORARY, code);
    code.extend([W::Else, W::LocalGet(TEMPORARY), W::End]);
    code.extend([W::I32Const(0x00ff_ffff), W::I32Const(-1)]);
    opaque_surface(code);
    code.extend([W::Select, W::I32And]);
}

fn opaque_surface(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(KIND_LOCAL),
        W::I32Const(PACKED_RGB),
        W::I32Eq,
        W::LocalGet(KIND_LOCAL),
        W::I32Const(PACKED_BGR),
        W::I32Eq,
        W::I32Or,
        W::LocalGet(KIND_LOCAL),
        W::I32Const(BYTE_BGR),
        W::I32Eq,
        W::I32Or,
    ]);
}

fn intersect_clip(
    rect: u32,
    axis: u32,
    extent: u32,
    low: u32,
    high: u32,
    code: &mut Vec<W<'static>>,
) {
    rectangle::get(rect, CLIP, extent, code);
    code.extend([
        W::LocalTee(TEMPORARY),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    rectangle::get(rect, CLIP, axis, code);
    code.extend([
        W::LocalTee(DESTINATION),
        W::LocalGet(low),
        W::LocalGet(DESTINATION),
        W::LocalGet(low),
        W::I32GeS,
        W::Select,
        W::LocalSet(low),
        W::LocalGet(DESTINATION),
        W::I64ExtendI32S,
        W::LocalGet(TEMPORARY),
        W::I64ExtendI32S,
        W::I64Add,
        W::LocalGet(high),
        W::I64ExtendI32S,
        W::I64LtS,
        W::If(BlockType::Empty),
        W::LocalGet(DESTINATION),
        W::LocalGet(TEMPORARY),
        W::I32Add,
        W::LocalSet(high),
        W::End,
        W::LocalGet(low),
        W::LocalGet(high),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
}
