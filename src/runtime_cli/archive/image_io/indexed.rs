//! A palette is an optional, independently owned guest array. New decoders
//! transfer it once. Older guests continue to get an expanded color image.
use super::*;
use javawc::wasm::archive_runtime::image_storage::{
    PALETTE_GRAY, PALETTE_START, PALETTE_TRANSPARENCY, PALETTE_TRANSPARENT,
};

#[derive(Default)]
pub(super) struct Output {
    legacy: bool,
    pub layouts: bool,
    pub table: Option<GuestArray>,
}

impl Output {
    pub fn legacy() -> Self {
        Self {
            legacy: true,
            layouts: false,
            table: None,
        }
    }

    pub fn enabled(&self) -> bool {
        !self.legacy
    }

    pub fn set<T>(
        &mut self,
        c: &mut Caller<'_, T>,
        template: GuestArray,
        colors: &[i32],
    ) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        let len = colors.len() + PALETTE_START as usize;
        let ty = template.ty(&*c)?;
        let pre = ArrayRefPre::new(&mut *c, ty);
        let table = ArrayRef::new(&mut *c, &pre, &Val::I32(0), len as u32)?;
        let mut header = [0; PALETTE_START as usize];
        let mut transparency = 1;
        let mut transparent = -1;
        for (i, &argb) in colors.iter().enumerate() {
            match (argb as u32) >> 24 {
                255 => {}
                0 => {
                    transparency = transparency.max(2);
                    if transparent < 0 {
                        transparent = i as i32;
                    }
                }
                _ => transparency = 3,
            }
        }
        header[PALETTE_TRANSPARENCY as usize] = transparency;
        header[PALETTE_TRANSPARENT as usize] = transparent;
        header[PALETTE_GRAY as usize] = i32::from(
            transparency == 1
                && colors.iter().all(|rgb| {
                    let [_, r, g, b] = rgb.to_be_bytes();
                    r == g && g == b
                }),
        );
        table.copy_i32_range_from_slice(&mut *c, 0, &header)?;
        table.copy_i32_range_from_slice(&mut *c, PALETTE_START as u32, colors)?;
        self.table = Some(table);
        Ok(())
    }
}

pub(super) fn colors<T>(c: &mut Caller<'_, T>, table: Option<GuestArray>) -> Result<Vec<i32>> {
    let Some(table) = table else {
        return Ok(Vec::new());
    };
    let n = table.len(&*c)? as i32 - PALETTE_START;
    if !(1..=256).contains(&n) {
        return Ok(Vec::new());
    }
    let mut colors = vec![0; n as usize];
    table.copy_i32_range_to_slice(&mut *c, PALETTE_START as u32, &mut colors)?;
    Ok(colors)
}
