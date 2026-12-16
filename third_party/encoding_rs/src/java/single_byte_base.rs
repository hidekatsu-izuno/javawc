// The build script and the decoder read the same baseline, without
// recursively looking up a Java charset during its initialization.
pub fn baseline(name: &str) -> Option<[u16; 256]> {
    let t = &crate::data::SINGLE_BYTE_DATA;
    let high = match name {
        "IBM866" => &t.ibm866,
        "ISO-8859-2" => &t.iso_8859_2,
        "ISO-8859-3" => &t.iso_8859_3,
        "ISO-8859-4" => &t.iso_8859_4,
        "ISO-8859-5" => &t.iso_8859_5,
        "ISO-8859-6" => &t.iso_8859_6,
        "ISO-8859-7" => &t.iso_8859_7,
        "ISO-8859-8" => &t.iso_8859_8,
        "ISO-8859-13" => &t.iso_8859_13,
        "ISO-8859-15" => &t.iso_8859_15,
        "ISO-8859-16" => &t.iso_8859_16,
        "KOI8-R" => &t.koi8_r,
        "KOI8-U" => &t.koi8_u,
        "windows-1250" => &t.windows_1250,
        "windows-1251" => &t.windows_1251,
        "windows-1252" => &t.windows_1252,
        "windows-1253" => &t.windows_1253,
        "windows-1254" => &t.windows_1254,
        "windows-1255" => &t.windows_1255,
        "windows-1256" => &t.windows_1256,
        "windows-1257" => &t.windows_1257,
        "windows-1258" => &t.windows_1258,
        "ISO-8859-9" => &t.windows_1254,
        "x-MacRoman" => &t.macintosh,
        "x-MacCyrillic" | "x-MacUkraine" => &t.x_mac_cyrillic,
        "TIS-620" | "x-windows-874" | "x-iso-8859-11" => &t.windows_874,
        _ => return None,
    };
    Some(std::array::from_fn(|i| {
        if i < 128 {
            i as u16
        } else {
            match high[i - 128] {
                0 | 0xfffd => 0xffff,
                v => v,
            }
        }
    }))
}
