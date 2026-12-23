//! Versioned source maps. Blocks end on frame boundaries so registration
//! only requires one block of scratch space, including when splitting a JAR.
use super::{Frame, Frames, InitializationFrames, PlatformFrames, TraceMap};
use anyhow::{Result, ensure};
use lz4_flex::block;
use wasm_encoder::Encode;
use wasmparser::BinaryReader;

pub(super) const MAGIC: &[u8] = b"\0JST\x01";
const TARGET: usize = 256 * 1024;
const MAX_SCRATCH: usize = 4 * 1024 * 1024;

// Stored length, decompressed length (zero for raw), payload. Unusually
// large individual records stay raw and can be read directly from the image.
fn write_block(bytes: &[u8], out: &mut Vec<u8>) -> Result<()> {
    if (128..=MAX_SCRATCH).contains(&bytes.len()) {
        let compressed = block::compress(bytes);
        if compressed.len() < bytes.len() {
            (compressed.len() as u32).encode(out);
            (bytes.len() as u32).encode(out);
            out.extend_from_slice(&compressed);
            return Ok(());
        }
    }
    u32::try_from(bytes.len())?.encode(out);
    out.push(0);
    out.extend_from_slice(bytes);
    Ok(())
}

fn read_block<'a, 'input: 'a>(
    input: &mut BinaryReader<'input>,
    scratch: &'a mut Vec<u8>,
) -> Result<&'a [u8]> {
    let stored = input.read_var_u32()? as usize;
    let size = input.read_var_u32()? as usize;
    let bytes = input.read_bytes(stored)?;
    ensure!(stored != 0, "empty Java trace block");
    if size == 0 {
        return Ok(bytes);
    }
    ensure!(
        stored < size && size <= MAX_SCRATCH,
        "invalid Java trace block size"
    );
    scratch.resize(size, 0);
    let count = block::decompress_into(bytes, scratch)?;
    ensure!(count == size, "truncated Java trace block");
    Ok(scratch)
}

pub(crate) fn encode(
    frames: &Frames,
    loader: Option<&str>,
    platform: &PlatformFrames,
    initialization: &InitializationFrames,
) -> Result<Vec<u8>> {
    let mut out = MAGIC.to_vec();
    u32::try_from(frames.len())?.encode(&mut out);
    // Keep the extensible serde schema for the less frequent platform frames.
    let mut buf = serde_json::to_vec(&(loader, platform, initialization))?;
    write_block(&buf, &mut out)?;
    buf.clear();
    let mut previous = 0;
    for (&index, frame) in frames {
        (index - previous).encode(&mut buf);
        previous = index;
        buf.push(
            u8::from(frame.hidden_at_capture)
                | (u8::from(frame.file.is_some()) << 1)
                | (u8::from(frame.app_loader) << 2)
                | (u8::from(frame.definition.is_some()) << 3),
        );
        if let Some(id) = frame.definition {
            id.encode(&mut buf);
        }
        frame.class.as_str().encode(&mut buf);
        frame.method.as_str().encode(&mut buf);
        frame.descriptor.as_str().encode(&mut buf);
        if let Some(file) = &frame.file {
            file.as_str().encode(&mut buf);
        }
        (frame.entry as u64).encode(&mut buf);
        u32::try_from(frame.lines.len())?.encode(&mut buf);
        let (mut start, mut marker) = (0u64, 0i32);
        for &(offset, line) in &frame.lines {
            // A rewrite can move a location backwards. Preserve the original
            // order, including multiple locations at an identical offset.
            (offset as u64).wrapping_sub(start).encode(&mut buf);
            line.wrapping_sub(marker).encode(&mut buf);
            (start, marker) = (offset as u64, line);
        }
        u32::try_from(frame.sites.len())?.encode(&mut buf);
        let (mut source, mut bci) = (0i32, 0i32);
        for &(line, position) in &frame.sites {
            line.wrapping_sub(source).encode(&mut buf);
            position.wrapping_sub(bci).encode(&mut buf);
            (source, bci) = (line, position);
        }
        if buf.len() >= TARGET {
            write_block(&buf, &mut out)?;
            buf.clear();
        }
    }
    if !buf.is_empty() {
        write_block(&buf, &mut out)?;
    }
    Ok(out)
}

fn text(input: &mut BinaryReader<'_>) -> Result<String> {
    let len = input.read_var_u32()? as usize;
    Ok(std::str::from_utf8(input.read_bytes(len)?)?.to_owned())
}

fn pairs(input: &mut BinaryReader<'_>) -> Result<usize> {
    let count = input.read_var_u32()? as usize;
    ensure!(
        count <= input.bytes_remaining() / 2,
        "invalid Java location count"
    );
    Ok(count)
}

fn read_frame(input: &mut BinaryReader<'_>) -> Result<Frame> {
    let flags = input.read_u8()?;
    ensure!(flags < 16, "invalid Java frame flags");
    let definition = (flags & 8 != 0).then(|| input.read_var_i32()).transpose()?;
    let class = text(input)?;
    let method = text(input)?;
    let descriptor = text(input)?;
    let file = (flags & 2 != 0).then(|| text(input)).transpose()?;
    let entry = usize::try_from(input.read_var_u64()?)?;
    let count = pairs(input)?;
    let mut lines = Vec::with_capacity(count);
    let (mut offset, mut marker) = (0u64, 0i32);
    for _ in 0..count {
        offset = offset.wrapping_add(input.read_var_u64()?);
        marker = marker.wrapping_add(input.read_var_i32()?);
        lines.push((usize::try_from(offset)?, marker));
    }
    let count = pairs(input)?;
    let mut sites = Vec::with_capacity(count);
    let (mut line, mut bci) = (0i32, 0i32);
    for _ in 0..count {
        line = line.wrapping_add(input.read_var_i32()?);
        bci = bci.wrapping_add(input.read_var_i32()?);
        sites.push((line, bci));
    }
    Ok(Frame {
        class,
        method,
        descriptor,
        file,
        hidden_at_capture: flags & 1 != 0,
        app_loader: flags & 4 != 0,
        definition,
        entry,
        lines,
        sites,
    })
}

pub(super) fn decode(bytes: &[u8]) -> Result<TraceMap> {
    let mut input = BinaryReader::new(bytes, 0);
    let count = input.read_var_u32()? as usize;
    let mut scratch = Vec::new();
    let (loader, platform, initialization) =
        serde_json::from_slice(read_block(&mut input, &mut scratch)?)?;
    let mut frames = Frames::new();
    let mut index = 0u32;
    while !input.eof() {
        let mut chunk = BinaryReader::new(read_block(&mut input, &mut scratch)?, 0);
        while !chunk.eof() {
            ensure!(frames.len() < count, "too many Java frames");
            let delta = chunk.read_var_u32()?;
            ensure!(delta != 0 || frames.is_empty(), "duplicate Java frame");
            index = index
                .checked_add(delta)
                .ok_or_else(|| anyhow::anyhow!("invalid Java frame index"))?;
            frames.insert(index, read_frame(&mut chunk)?);
        }
    }
    ensure!(frames.len() == count, "missing Java frames");
    Ok(TraceMap {
        loader,
        platform,
        initialization,
        frames,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_preserve_locations_and_frame_identity() -> Result<()> {
        let mut frames = Frames::new();
        for index in [0, 17, u32::MAX] {
            frames.insert(
                index,
                Frame {
                    class: "p.例".into(),
                    method: "処理".into(),
                    descriptor: "(J)V".into(),
                    file: (index != 0).then(|| "例.java".into()),
                    hidden_at_capture: index == 0,
                    app_loader: index == 17,
                    definition: (index == u32::MAX).then_some(123456),
                    entry: 81,
                    lines: vec![(1, -3), (11, -4), (11, -1), (2, -2)],
                    sites: vec![(25, 17), (4, 3)],
                },
            );
        }
        frames
            .get_mut(&17)
            .unwrap()
            .sites
            .resize(TARGET / 2, (4, 3));
        let mut init = InitializationFrames::default();
        init.remote_calls.insert(17);
        let data = encode(&frames, Some("app"), &PlatformFrames::new(), &init)?;
        assert!(data.len() < TARGET / 4);
        let map = super::super::decode(&data)?;
        assert_eq!(map.loader.as_deref(), Some("app"));
        assert_eq!(map.initialization.remote_calls, init.remote_calls);
        for (id, frame) in frames {
            let actual = &map.frames[&id];
            assert_eq!(actual.class, frame.class);
            assert_eq!(actual.method, frame.method);
            assert_eq!(actual.descriptor, frame.descriptor);
            assert_eq!(actual.file, frame.file);
            assert_eq!(actual.hidden_at_capture, frame.hidden_at_capture);
            assert_eq!(actual.app_loader, frame.app_loader);
            assert_eq!(actual.definition, frame.definition);
            assert_eq!(actual.entry, frame.entry);
            assert_eq!(actual.lines, frame.lines);
            assert_eq!(actual.sites, frame.sites);
        }
        let mut input = BinaryReader::new(&data[MAGIC.len()..], 0);
        input.read_var_u32()?;
        let mut scratch = Vec::new();
        read_block(&mut input, &mut scratch)?;
        read_block(&mut input, &mut scratch)?;
        assert!(!input.eof());
        assert!(super::super::decode(&data[..data.len() - input.bytes_remaining()]).is_err());
        assert!(super::super::decode(&data[..data.len() - 1]).is_err());
        Ok(())
    }

    #[test]
    fn old_maps_without_descriptors_remain_readable() -> Result<()> {
        let map = super::super::decode(br#"[null,{"12":["C","m",null,false,0,[[3,6]]]}]"#)?;
        let frame = &map.frames[&12];
        assert_eq!(frame.lines, [(3, 6)]);
        assert!(frame.descriptor.is_empty() && frame.sites.is_empty());
        Ok(())
    }
}
