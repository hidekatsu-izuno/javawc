//! JVMS access flags and their locations in different classfile formats.

const CLASS: u16 = 1 << 0;
const FIELD: u16 = 1 << 1;
const METHOD: u16 = 1 << 2;
const INNER_CLASS: u16 = 1 << 3;
const PARAMETER: u16 = 1 << 4;
const MODULE: u16 = 1 << 5;
const REQUIRES: u16 = 1 << 6;
const EXPORTS: u16 = 1 << 7;
const OPENS: u16 = 1 << 8;

struct Flag {
    name: &'static str,
    mask: u16,
    source: bool,
    history: &'static [(u16, u16)],
}

const fn flag(name: &'static str, mask: u16, source: bool, history: &'static [(u16, u16)]) -> Flag {
    Flag {
        name,
        mask,
        source,
        history,
    }
}

const FLAGS: &[Flag] = &[
    flag(
        "PUBLIC",
        0x0001,
        true,
        &[
            (0, CLASS | FIELD | METHOD),
            (1, CLASS | FIELD | METHOD | INNER_CLASS),
        ],
    ),
    flag(
        "PRIVATE",
        0x0002,
        true,
        &[(0, FIELD | METHOD), (1, FIELD | METHOD | INNER_CLASS)],
    ),
    flag(
        "PROTECTED",
        0x0004,
        true,
        &[(0, FIELD | METHOD), (1, FIELD | METHOD | INNER_CLASS)],
    ),
    flag(
        "STATIC",
        0x0008,
        true,
        &[(0, FIELD | METHOD), (1, FIELD | METHOD | INNER_CLASS)],
    ),
    flag(
        "FINAL",
        0x0010,
        true,
        &[
            (0, CLASS | FIELD | METHOD),
            (1, CLASS | FIELD | METHOD | INNER_CLASS),
            (8, CLASS | FIELD | METHOD | INNER_CLASS | PARAMETER),
        ],
    ),
    flag("SUPER", 0x0020, false, &[(0, CLASS)]),
    flag("OPEN", 0x0020, false, &[(9, MODULE)]),
    flag("TRANSITIVE", 0x0020, false, &[(9, REQUIRES)]),
    flag("SYNCHRONIZED", 0x0020, true, &[(0, METHOD)]),
    flag("STATIC_PHASE", 0x0040, false, &[(9, REQUIRES)]),
    flag("VOLATILE", 0x0040, true, &[(0, FIELD)]),
    flag("BRIDGE", 0x0040, false, &[(5, METHOD)]),
    flag("TRANSIENT", 0x0080, true, &[(0, FIELD)]),
    flag("VARARGS", 0x0080, false, &[(5, METHOD)]),
    flag("NATIVE", 0x0100, true, &[(0, METHOD)]),
    flag(
        "INTERFACE",
        0x0200,
        false,
        &[(0, CLASS), (1, CLASS | INNER_CLASS)],
    ),
    flag(
        "ABSTRACT",
        0x0400,
        true,
        &[(0, CLASS | METHOD), (1, CLASS | METHOD | INNER_CLASS)],
    ),
    flag("STRICT", 0x0800, true, &[(2, METHOD), (17, 0)]),
    flag(
        "SYNTHETIC",
        0x1000,
        false,
        &[
            (5, CLASS | FIELD | METHOD | INNER_CLASS),
            (8, CLASS | FIELD | METHOD | INNER_CLASS | PARAMETER),
            (9, 0x01ff),
        ],
    ),
    flag("ANNOTATION", 0x2000, false, &[(5, CLASS | INNER_CLASS)]),
    flag("ENUM", 0x4000, false, &[(5, CLASS | FIELD | INNER_CLASS)]),
    flag(
        "MANDATED",
        0x8000,
        false,
        &[
            (8, PARAMETER),
            (9, PARAMETER | MODULE | REQUIRES | EXPORTS | OPENS),
        ],
    ),
    flag("MODULE", 0x8000, false, &[(9, CLASS)]),
];

pub const FLAG_NAMES: &[&str] = &{
    let mut names = [""; FLAGS.len()];
    let mut index = 0;
    while index < FLAGS.len() {
        names[index] = FLAGS[index].name;
        index += 1;
    }
    names
};

pub const LOCATIONS: &[&str] = &[
    "CLASS",
    "FIELD",
    "METHOD",
    "INNER_CLASS",
    "METHOD_PARAMETER",
    "MODULE",
    "MODULE_REQUIRES",
    "MODULE_EXPORTS",
    "MODULE_OPENS",
];
pub const METHOD_PARAMETER_LOCATION: i32 = 4;
pub const MODULE_LOCATION: i32 = 5;
pub const REQUIRES_LOCATION: i32 = 6;
pub const EXPORTS_LOCATION: i32 = 7;
pub const OPENS_LOCATION: i32 = 8;

pub const FORMATS: &[&str] = &[
    "RELEASE_0",
    "RELEASE_1",
    "RELEASE_2",
    "RELEASE_3",
    "RELEASE_4",
    "RELEASE_5",
    "RELEASE_6",
    "RELEASE_7",
    "RELEASE_8",
    "RELEASE_9",
    "RELEASE_10",
    "RELEASE_11",
    "RELEASE_12",
    "RELEASE_13",
    "RELEASE_14",
    "RELEASE_15",
    "RELEASE_16",
    "RELEASE_17",
    "RELEASE_18",
    "RELEASE_19",
    "RELEASE_20",
    "RELEASE_21",
    "RELEASE_22",
    "RELEASE_23",
    "RELEASE_24",
    "RELEASE_25",
];

const SYNTHETIC_ORDINAL: usize = 18;

fn locations_for(index: usize, platform: i32, format: i32) -> u16 {
    // JDK 21 started the historical SYNTHETIC flag at release 7. JDK 25
    // records its introduction in release 5.
    if platform < 25 && index == SYNTHETIC_ORDINAL && format < 7 {
        return 0;
    }
    FLAGS[index]
        .history
        .iter()
        .rev()
        .find(|(since, _)| i32::from(*since) <= format)
        .map_or(0, |(_, locations)| *locations)
}

#[derive(Clone, Copy)]
#[repr(i32)]
pub enum Query {
    Mask,
    SourceModifier,
    Locations,
    LocationMask,
    Flags,
    Unmatched,
}

impl Query {
    pub fn run(operation: i32, platform: i32, ordinal: i32, format: i32, filter: i32) -> i32 {
        let index = ordinal as usize;
        let flag_query = [
            Self::Mask as i32,
            Self::SourceModifier as i32,
            Self::Locations as i32,
        ]
        .contains(&operation);
        if index
            >= if flag_query {
                FLAGS.len()
            } else {
                LOCATIONS.len()
            }
        {
            return 0;
        }
        match operation {
            x if x == Self::Mask as i32 => i32::from(FLAGS[index].mask),
            x if x == Self::SourceModifier as i32 => i32::from(FLAGS[index].source),
            x if x == Self::Locations as i32 => i32::from(locations_for(index, platform, format)),
            _ => {
                let mut available = 0;
                let mut selected = 0;
                let location = 1 << index;
                // The legacy unversioned method mask accepts STRICT on older
                // class files even though its current locations are empty.
                let legacy_method_mask = platform < 25
                    && location == METHOD
                    && (operation == Self::Flags as i32 || operation == Self::Unmatched as i32);
                for (flag, entry) in FLAGS.iter().enumerate() {
                    let mask = i32::from(entry.mask);
                    if locations_for(flag, platform, format) & location != 0
                        || legacy_method_mask && entry.name == "STRICT"
                    {
                        available |= mask;
                        if filter & mask != 0 {
                            selected |= 1 << flag;
                        }
                    }
                }
                if operation == Self::LocationMask as i32 {
                    available
                } else if operation == Self::Unmatched as i32 {
                    filter & !available
                } else {
                    selected
                }
            }
        }
    }
}
