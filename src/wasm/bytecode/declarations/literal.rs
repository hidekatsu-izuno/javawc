use std::{collections::HashMap, sync::OnceLock};

use crate::{
    java::classfile::{FINAL, Literal, Number, PUBLIC, STATIC},
    wasm::archive_runtime::filesystem::{PATH_SEPARATOR, SEPARATOR},
};

use crate::wasm::bytecode::exceptions::Builtin;

pub(in crate::wasm::bytecode) struct Field {
    pub name: &'static str,
    pub descriptor: &'static str,
    pub access: u16,
    pub value: Literal,
}

type Table = HashMap<&'static str, Vec<Field>>;

pub(super) fn compile_time(class: &str, release: u16) -> &'static [Field] {
    static TABLES: [OnceLock<Table>; 5] = [const { OnceLock::new() }; 5];
    let Some(index) = crate::java::JavaVersion::release_index(release) else {
        return &[];
    };
    TABLES[index]
        .get_or_init(|| read(release))
        .get(class)
        .map_or(&[], Vec::as_slice)
}

pub(super) fn runtime(builtin: Builtin) -> &'static [Field] {
    use super::super::documents::{
        Class, GENERATOR_PRETTY_PRINTING, JSON_KEY_STRATEGY, JSON_PROVIDER_PROPERTY,
    };

    if builtin.name() == "jakarta/nosql/DiscriminatorColumn" {
        static DISCRIMINATOR: OnceLock<[Field; 1]> = OnceLock::new();
        return DISCRIMINATOR.get_or_init(|| [Field {
            name: "DEFAULT_DISCRIMINATOR_COLUMN",
            descriptor: "Ljava/lang/String;",
            access: PUBLIC | STATIC | FINAL,
            value: Literal::String("dtype".encode_utf16().collect()),
        }]);
    }
    if builtin.name() == "jakarta/websocket/HandshakeResponse" {
        static ACCEPT: OnceLock<[Field; 1]> = OnceLock::new();
        return ACCEPT.get_or_init(|| [Field {
            name: "SEC_WEBSOCKET_ACCEPT",
            descriptor: "Ljava/lang/String;",
            access: PUBLIC | STATIC | FINAL,
            value: Literal::String("Sec-WebSocket-Accept".encode_utf16().collect()),
        }]);
    }
    if builtin.name() == "jakarta/websocket/server/HandshakeRequest" {
        static HEADERS: OnceLock<[Field; 4]> = OnceLock::new();
        return HEADERS.get_or_init(|| {
            [
                ("SEC_WEBSOCKET_KEY", "Sec-WebSocket-Key"),
                ("SEC_WEBSOCKET_PROTOCOL", "Sec-WebSocket-Protocol"),
                ("SEC_WEBSOCKET_VERSION", "Sec-WebSocket-Version"),
                ("SEC_WEBSOCKET_EXTENSIONS", "Sec-WebSocket-Extensions"),
            ]
            .map(|(name, text)| Field {
                name,
                descriptor: "Ljava/lang/String;",
                access: PUBLIC | STATIC | FINAL,
                value: Literal::String(text.encode_utf16().collect()),
            })
        });
    }
    static GENERATOR: OnceLock<[Field; 1]> = OnceLock::new();
    static JSON_CONFIG: OnceLock<[Field; 1]> = OnceLock::new();
    static JSON_PROVIDER: OnceLock<[Field; 1]> = OnceLock::new();
    let document_constant = match builtin {
        Builtin::Document(Class::Generator) => {
            Some((&GENERATOR, "PRETTY_PRINTING", GENERATOR_PRETTY_PRINTING))
        }
        Builtin::Document(Class::JsonConfig) => {
            Some((&JSON_CONFIG, "KEY_STRATEGY", JSON_KEY_STRATEGY))
        }
        Builtin::Document(Class::JsonProvider) => Some((
            &JSON_PROVIDER,
            "JSONP_PROVIDER_FACTORY",
            JSON_PROVIDER_PROPERTY,
        )),
        _ => None,
    };
    if let Some((field, name, value)) = document_constant {
        return field.get_or_init(|| {
            [Field {
                name,
                descriptor: "Ljava/lang/String;",
                access: PUBLIC | STATIC | FINAL,
                value: Literal::String(value.encode_utf16().collect()),
            }]
        });
    }
    if builtin == Builtin::Unsupported(super::super::unsupported::Class::Unsafe) {
        // Guest offsets follow the reference 64-bit VM with compressed oops.
        // They are never host pointers or offsets into a Wasmtime object.
        static LAYOUT: OnceLock<[Field; 20]> = OnceLock::new();
        return LAYOUT.get_or_init(|| {
            [
                ("INVALID_FIELD_OFFSET", -1),
                ("ARRAY_BOOLEAN_BASE_OFFSET", 16),
                ("ARRAY_BYTE_BASE_OFFSET", 16),
                ("ARRAY_SHORT_BASE_OFFSET", 16),
                ("ARRAY_CHAR_BASE_OFFSET", 16),
                ("ARRAY_INT_BASE_OFFSET", 16),
                ("ARRAY_LONG_BASE_OFFSET", 16),
                ("ARRAY_FLOAT_BASE_OFFSET", 16),
                ("ARRAY_DOUBLE_BASE_OFFSET", 16),
                ("ARRAY_OBJECT_BASE_OFFSET", 16),
                ("ARRAY_BOOLEAN_INDEX_SCALE", 1),
                ("ARRAY_BYTE_INDEX_SCALE", 1),
                ("ARRAY_SHORT_INDEX_SCALE", 2),
                ("ARRAY_CHAR_INDEX_SCALE", 2),
                ("ARRAY_INT_INDEX_SCALE", 4),
                ("ARRAY_LONG_INDEX_SCALE", 8),
                ("ARRAY_FLOAT_INDEX_SCALE", 4),
                ("ARRAY_DOUBLE_INDEX_SCALE", 8),
                ("ARRAY_OBJECT_INDEX_SCALE", 4),
                ("ADDRESS_SIZE", 8),
            ]
            .map(|(name, value)| Field {
                name,
                descriptor: "I",
                access: PUBLIC | STATIC | FINAL,
                value: Literal::Number(Number::Int(value)),
            })
        });
    }
    if builtin != Builtin::File {
        return &[];
    }
    // File reads these values from the filesystem implementation at runtime.
    static SEPARATORS: OnceLock<[Field; 4]> = OnceLock::new();
    SEPARATORS.get_or_init(|| {
        let access = PUBLIC | STATIC | FINAL;
        [
            Field {
                name: "separator",
                descriptor: "Ljava/lang/String;",
                access,
                value: Literal::String(vec![SEPARATOR]),
            },
            Field {
                name: "separatorChar",
                descriptor: "C",
                access,
                value: Literal::Number(Number::Int(i32::from(SEPARATOR))),
            },
            Field {
                name: "pathSeparator",
                descriptor: "Ljava/lang/String;",
                access,
                value: Literal::String(vec![PATH_SEPARATOR]),
            },
            Field {
                name: "pathSeparatorChar",
                descriptor: "C",
                access,
                value: Literal::Number(Number::Int(i32::from(PATH_SEPARATOR))),
            },
        ]
    })
}

fn read(release: u16) -> Table {
    let mut table = Table::new();
    for line in include_str!("../../../runtime_data/platform-constants.tsv")
        .lines()
        .chain(include_str!("../../../runtime_data/rest-constants.tsv").lines())
    {
        if line.starts_with('#') {
            continue;
        }
        let [class, name, descriptor, flags, bits, releases] =
            line.split('\t').collect::<Vec<_>>()[..]
        else {
            panic!("invalid platform constant specification");
        };
        if !releases
            .split(',')
            .any(|value| value.parse() == Ok(release))
        {
            continue;
        }
        let access = u16::from_str_radix(flags, 16).expect("platform constant access flags");
        let value = match descriptor {
            "Ljava/lang/String;" => Literal::String(
                (0..bits.len())
                    .step_by(4)
                    .map(|offset| {
                        u16::from_str_radix(&bits[offset..offset + 4], 16)
                            .expect("platform constant UTF-16 unit")
                    })
                    .collect(),
            ),
            "J" => Literal::Number(Number::Long(
                u64::from_str_radix(bits, 16).expect("long platform constant") as i64,
            )),
            "F" => Literal::Number(Number::Float(
                u32::from_str_radix(bits, 16).expect("float platform constant"),
            )),
            "D" => Literal::Number(Number::Double(
                u64::from_str_radix(bits, 16).expect("double platform constant"),
            )),
            "Z" | "B" | "C" | "S" | "I" => Literal::Number(Number::Int(
                u32::from_str_radix(bits, 16).expect("integer platform constant") as i32,
            )),
            _ => panic!("invalid platform constant descriptor {descriptor}"),
        };
        table.entry(class).or_default().push(Field {
            name,
            descriptor,
            access,
            value,
        });
    }
    table
}
