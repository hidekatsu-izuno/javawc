//! Structural data for java.lang.classfile read models.

use crate::java::classfile::{ClassFile, ModelAttribute, ModelAttributes};

pub const LATEST_MAJOR: i32 = 69;
pub const DROP_DEBUG: i32 = 1;
pub const DROP_LINE_NUMBERS: i32 = 2;
pub const CLASS: i32 = 0;
pub const FIELD: i32 = 1;
pub const METHOD: i32 = 2;
pub const INTERFACE: i32 = 3;
pub const INNER_CLASS: i32 = 4;
pub const CODE: i32 = 6;
pub const FIELD_CONSTANT: i32 = 7;
pub const NEST_HOST: i32 = 8;
pub const MODULE_MAIN: i32 = 9;
pub const NEST_MEMBERS: i32 = 10;
pub const PERMITTED: i32 = 11;
pub const THROWS: i32 = 12;
pub const COMPONENT: i32 = 13;
pub const MODULE_INFO: i32 = 54;
pub const REQUIRES: i32 = 55;
pub const EXPORTS: i32 = 56;
pub const OPENS: i32 = 57;
pub const USES: i32 = 58;
pub const PROVIDES: i32 = 59;
pub const PACKAGES: i32 = 60;
pub const MODULE_HASHES: i32 = 61;
pub const MODULE_RESOLUTION: i32 = 62;
pub const POOL_RECORD: i32 = 73;
pub const VERIFICATION: i32 = 79;
pub const DEBUG_STRING: i32 = 80;
pub const BUILDER_KEY: i32 = 78;
pub const BOOTSTRAP_RECORD: i32 = 74;
pub const CLASS_LIST_ENTRY: i32 = 75;
pub const ATTRIBUTE_BYTES: i32 = 72;
pub const HASH_BYTES: i32 = 63;
pub const POOL_INDEX: i32 = 1;
pub const TARGET_COUNT: i32 = 2;
pub const TARGET_INDEX: i32 = 4;
pub const TARGET_NAME: i32 = 2;
pub const MODULE_VERSION: i32 = 1;
pub const VERSION_INDEX: i32 = 5;

// Debug rows use the method index as property and two unsigned u2 indices
// (Code attribute number, row) as index, preserving repeated attributes.
pub const DEBUG_COUNT: i32 = 40;
pub const DEBUG_START: i32 = 41;
pub const DEBUG_LENGTH: i32 = 42;
pub const DEBUG_SLOT: i32 = 43;
pub const DEBUG_NAME: i32 = 44;
pub const DEBUG_DESCRIPTOR: i32 = 45;
pub const RANGE_START: i32 = 49;
pub const RANGE_END: i32 = 50;
pub const RANGE_SOURCE_START: i32 = 51;
pub const RANGE_SOURCE_END: i32 = 52;
pub const RANGE_FLAGS: i32 = 53;

// Parameter rows use the method index as property and the parameter ordinal as index.
pub const PARAMETER_COUNT: i32 = 46;
pub const PARAMETER_FLAGS: i32 = 47;
pub const ENCLOSING: i32 = 71;
pub const PARAMETER_NAME: i32 = 48;

pub const FLAGS: i32 = 0;
pub const MAJOR: i32 = 1;
pub const MINOR: i32 = 2;
pub const COUNT: i32 = 3;

pub const NAME: i32 = 0;
pub const DESCRIPTOR: i32 = 1;
pub const SUPER: i32 = 2;

pub const ATTRIBUTE_COUNT: i32 = 4;
pub const MAX_STACK: i32 = 5;
pub const MAX_LOCALS: i32 = 6;
pub const CODE_LENGTH: i32 = 7;
pub const SOURCE_FILE: i32 = 8;
pub const SIGNATURE: i32 = 9;
pub const SOURCE_ID: i32 = 10;
pub const COMPILATION_ID: i32 = 11;
pub const MODULE_TARGET: i32 = 12;
pub const HASH_ALGORITHM: i32 = 13;
pub const NAME_INDEX: i32 = 21;
pub const DESCRIPTOR_INDEX: i32 = 22;
pub const SUPER_INDEX: i32 = 23;
// A class-file attribute table has at most 65535 entries. Reserve one
// property per entry so the index argument can still identify the member.
// The first encoding knew tags through Unknown (26). Preserve the tag
// ordering and map newer attributes to Unknown for those Wasm readers.
const ORIGINAL_ATTRIBUTE_BASE: i32 = 0x10000;
pub const ATTRIBUTE_BASE: i32 = 0x20000;
pub const ATTRIBUTE_NAME_BASE: i32 = 0x30000;
pub const ATTRIBUTE_VALUE_BASE: i32 = 0x40000;
pub const ATTRIBUTE_OFFSET_BASE: i32 = 0x50000;

macro_rules! attributes {
    ($($name:ident),+) => {
        #[derive(Clone,Copy,Eq,PartialEq)]
        #[repr(i32)]
        pub enum AttributeKind { $($name),+ }
        impl AttributeKind {
            pub const ALL:&[Self]=&[$(Self::$name),+];
            fn from_name(name:&str)->Self {
                match name { $(stringify!($name)=>Self::$name,)+ _=>Self::Unknown }
            }
            pub fn name(self)->&'static str {
                match self { $(Self::$name=>stringify!($name),)+ }
            }
            pub fn interface(self)->&'static str {
                match self { $(Self::$name=>concat!("java/lang/classfile/attribute/",stringify!($name),"Attribute"),)+ }
            }
            pub fn implementation(self)->&'static str {
                if self==Self::Code {return "jdk/internal/classfile/impl/CodeImpl";}
                match self { $(Self::$name=>concat!("jdk/internal/classfile/impl/BoundAttribute$Bound",stringify!($name),"Attribute"),)+ }
            }
        }
    }
}
attributes!(
    ConstantValue,
    Code,
    Exceptions,
    InnerClasses,
    EnclosingMethod,
    Synthetic,
    Signature,
    SourceFile,
    SourceDebugExtension,
    Deprecated,
    RuntimeVisibleAnnotations,
    RuntimeInvisibleAnnotations,
    RuntimeVisibleParameterAnnotations,
    RuntimeInvisibleParameterAnnotations,
    RuntimeVisibleTypeAnnotations,
    RuntimeInvisibleTypeAnnotations,
    AnnotationDefault,
    BootstrapMethods,
    MethodParameters,
    Module,
    ModulePackages,
    ModuleMainClass,
    NestHost,
    NestMembers,
    Record,
    PermittedSubclasses,
    Unknown,
    CharacterRangeTable,
    CompilationID,
    LineNumberTable,
    LocalVariableTable,
    LocalVariableTypeTable,
    ModuleHashes,
    ModuleResolution,
    ModuleTarget,
    SourceID,
    StackMapTable
);

const _: () = assert!(AttributeKind::Unknown as i32 == 26);
const _: () = assert!(AttributeKind::ALL.len() <= u64::BITS as usize);

impl AttributeKind {
    pub(crate) fn allow_multiple(self) -> bool {
        matches!(self, Self::Unknown | Self::Synthetic | Self::Deprecated
            | Self::CharacterRangeTable | Self::LineNumberTable
            | Self::LocalVariableTable | Self::LocalVariableTypeTable)
    }

    fn singleton_mask(name: &str) -> u64 {
        let kind = Self::from_name(name);
        if kind.allow_multiple() { 0 } else { 1u64 << kind as u32 }
    }
}

mod annotations;
use crate::wasm::bytecode::decoded::{self, frames};
pub use annotations::{
    ELEMENT_NAME_INDEX, TYPE_INDEX, CONSTANT_INDEX,
    VISIBLE_TYPES, INVISIBLE_TYPES, TARGET_KIND, TARGET_FIRST, TARGET_SECOND, PATH_LEN, RANGE_LEN, PATH_BASE, RANGE_BASE,
    CHILD, DEFAULT_VALUE, HIGH, INVISIBLE, INVISIBLE_PARAMETERS, LOW, NODE, TAG, VALUE, VISIBLE,
    VISIBLE_PARAMETERS,
};
use std::{collections::HashMap, sync::OnceLock};

type BuilderIndex = OnceLock<HashMap<Box<[u16]>, i32>>;

#[derive(Default)]
struct BuilderIndexes {
    constants: BuilderIndex,
    bootstraps: BuilderIndex,
}

pub struct ReadModel(
    ClassFile,
    ModelAttributes,
    annotations::Table,
    Vec<OnceLock<Option<decoded::Table>>>,
    Vec<OnceLock<Option<decoded::Table>>>,
    Vec<OnceLock<Option<frames::Table>>>,
    BuilderIndexes,
    OnceLock<Vec<String>>,
);

impl ReadModel {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        Self::parse_with_options(bytes, 0)
    }

    pub fn parse_with_options(bytes: &[u8], options: i32) -> Result<Self, String> {
        if !bytes.starts_with(&[0xca, 0xfe, 0xba, 0xbe]) {
            return Err("Bad magic number".into());
        }
        if bytes.len() < 8 {
            return Err("Reading beyond classfile bounds".into());
        }
        let version = i32::from(u16::from_be_bytes([bytes[6], bytes[7]]));
        if version > LATEST_MAJOR {
            return Err(format!("Unsupported class file version: {version}"));
        }
        ClassFile::read_api_model(bytes, AttributeKind::singleton_mask, |name| {
            matches!(AttributeKind::from_name(name), AttributeKind::Unknown | AttributeKind::SourceDebugExtension)
        })
            .map(|(mut class, mut attributes)| {
                // Keep the raw Code attribute list intact. Only the pseudo-
                // instructions and labels contributed by these tables change.
                if options & DROP_DEBUG != 0 {
                    for code in &mut attributes.code {
                        code.drop_debug = true;
                    }
                }
                if options & DROP_LINE_NUMBERS != 0 {
                    for method in &mut class.methods {
                        if let Some(code) = &mut method.code {
                            code.lines.clear();
                        }
                    }
                }
                let table = annotations::Table::new(&mut attributes);
                let code = class.methods.iter().map(|_| OnceLock::new()).collect();
                let constants = class.fields.iter().map(|_| OnceLock::new()).collect();
                let frames = class.methods.iter().map(|_| OnceLock::new()).collect();
                Self(class, attributes, table, code, constants, frames, BuilderIndexes::default(), OnceLock::new())
            })
            .map_err(|error| {
                let reason = error.root_cause().to_string();
                if reason.starts_with("truncated classfile data") {
                    "Reading beyond classfile bounds".into()
                } else {
                    reason
                }
            })
    }

    fn attributes(&self, category: i32, index: usize) -> Option<&[ModelAttribute]> {
        Some(match category {
            CLASS => &self.1.class,
            FIELD => self.1.fields.get(index)?,
            COMPONENT => self.1.components.get(index)?,
            METHOD => self.1.methods.get(index)?,
            CODE => &self.1.code.get(index)?.attributes,
            _ => return None,
        })
    }

    fn field_constant(&self, field: usize) -> Option<&decoded::Table> {
        self.4.get(field)?
            .get_or_init(|| decoded::Table::field_constant(&self.0, field))
            .as_ref()
    }

    fn frames(&self, method: usize) -> Option<&frames::Table> {
        self.5.get(method)?.get_or_init(|| frames::Table::read(&self.0, self.1.this_index, method).ok()).as_ref()
    }

    fn instructions(&self, category: i32) -> Option<&decoded::Table> {
        let method = usize::try_from(category - decoded::BASE).ok()?;
        self.3
            .get(method)?
            .get_or_init(|| decoded::Table::read(&self.0, method, self.1.code.get(method)?, self.frames(method)?).ok())
            .as_ref()
    }

    fn debug_row(&self, method: i32, index: i32) -> Option<(&crate::java::classfile::ModelCode, usize, usize)> {
        let code = self.1.code.get(usize::try_from(method).ok()?)?;
        let table = (index as u32 >> 16) as usize;
        let row = (index & 0xffff) as usize;
        Some((code, table, row))
    }

    fn verification_errors(&self) -> &[String] {
        self.7.get_or_init(|| {
            let mut errors = self.0.model_errors(&self.1);
            errors.extend(crate::wasm::bytecode::verification_errors(&self.0));
            errors
        })
    }

    pub fn number(&self, category: i32, property: i32, index: i32) -> Option<i32> {
        if category == VERIFICATION && property == COUNT {
            return self.verification_errors().len().try_into().ok();
        }
        if category == CLASS_LIST_ENTRY {
            let member = (index as u32 >> 16) as usize;
            let pos = (index & 0xffff) as usize;
            let entries = match property {
                NEST_MEMBERS => &self.1.nest_indices,
                PERMITTED => &self.1.permitted_indices,
                THROWS => &self.0.methods.get(member)?.exception_indices,
                _ => return None,
            };
            return entries.get(pos).copied().map(i32::from);
        }
        if category == POOL_RECORD {
            if property == COUNT { return Some(self.0.pool_size() as i32); }
            return self.0.pool_record(index.try_into().ok()?)?.get(property as usize).copied();
        }
        if category == BOOTSTRAP_RECORD {
            if property == COUNT { return Some(self.0.bootstrap_count() as i32); }
            let (handle, args) = self.0.bootstrap_record(index.try_into().ok()?)?;
            return Some(match property {
                0 => i32::from(handle),
                1 => args.len() as i32,
                p if p >= 4 => i32::from(*args.get((p - 4) as usize)?),
                _ => return None,
            });
        }
        if matches!(category, frames::COUNT..=frames::STACK_TYPE | frames::LOCAL_INDEX | frames::STACK_INDEX) {
            let table = self.frames(property.try_into().ok()?);
            if category == frames::COUNT && table.is_none() { return Some(-1); }
            return table?.number(category, index);
        }
        if category == MODULE_RESOLUTION {
            return self.1.module_data.resolution.map(i32::from);
        }
        if category == MODULE_HASHES {
            let rows = &self.1.module_data.hashes;
            return match property {
                COUNT => Some(rows.len() as i32),
                POOL_INDEX => Some(i32::from(rows.get(usize::try_from(index).ok()?)?.index)),
                _ => None,
            };
        }
        if (MODULE_INFO..=PACKAGES).contains(&category) {
            let data = &self.1.module_data;
            let module = self.0.module.as_ref()?;
            let i = index as u32 as usize;
            return Some(match (category, property) {
                (MODULE_INFO, FLAGS) => data.flags.into(),
                (MODULE_INFO, VERSION_INDEX) => data.version_index.into(),
                (REQUIRES, VERSION_INDEX) => data.requires.get(i)?.2.into(),
                (MODULE_INFO, POOL_INDEX) => data.index.into(),
                (REQUIRES, COUNT) => data.requires.len() as i32,
                (REQUIRES, POOL_INDEX) => data.requires.get(i)?.0.into(),
                (REQUIRES, FLAGS) => data.requires.get(i)?.1.into(),
                (EXPORTS | OPENS, _) => {
                    let rows = if category == EXPORTS { &data.exports } else { &data.opens };
                    match property {
                        COUNT => rows.len() as i32,
                        FLAGS => rows.get(i)?.flags.into(),
                        POOL_INDEX => rows.get(i)?.index.into(),
                        TARGET_COUNT => rows.get(i)?.targets.len() as i32,
                        TARGET_INDEX => i32::from(*rows.get(i >> 16)?.targets.get(i & 0xffff)?),
                        _ => return None,
                    }
                }
                (USES, COUNT) => module.uses.len() as i32,
                (USES, POOL_INDEX) => i32::from(*data.uses.get(i)?),
                (PROVIDES, POOL_INDEX) => data.provides.get(i)?.0.into(),
                (PROVIDES, TARGET_INDEX) => i32::from(*data.provides.get(i >> 16)?.1.get(i & 0xffff)?),
                (PROVIDES, COUNT) => module.provides.len() as i32,
                (PROVIDES, TARGET_COUNT) => module.provides.get(i)?.1.len() as i32,
                (PACKAGES, COUNT) => data.packages.len() as i32,
                (PACKAGES, POOL_INDEX) => data.packages.get(i)?.0.into(),
                _ => return None,
            });
        }
        if matches!(category, PARAMETER_COUNT | PARAMETER_FLAGS | PARAMETER_NAME) {
            let rows = self.0.methods.get(usize::try_from(property).ok()?)?
                .parameters.as_deref().unwrap_or_default();
            return Some(if category == PARAMETER_COUNT {
                rows.len() as i32
            } else {
                let &(name, flags) = rows.get(usize::try_from(index).ok()?)?;
                i32::from(if category == PARAMETER_NAME { name } else { flags })
            });
        }
        if matches!(category, DEBUG_COUNT..=DEBUG_DESCRIPTOR | RANGE_START..=RANGE_FLAGS) {
            let (code, table, row) = self.debug_row(property, index)?;
            let range = code.debug_ranges.get(table)?;
            if category == DEBUG_COUNT {
                return Some(range.len() as i32);
            }
            let at = range.clone().nth(row)?;
            if code.attributes.get(table)?.name == "CharacterRangeTable" {
                let entry = code.character_ranges.get(at)?;
                return Some(match category {
                    RANGE_START => i32::from(entry.start),
                    RANGE_END => i32::from(entry.end),
                    RANGE_SOURCE_START => entry.source_start,
                    RANGE_SOURCE_END => entry.source_end,
                    RANGE_FLAGS => i32::from(entry.flags),
                    _ => return None,
                });
            }
            if code.attributes.get(table)?.name == "LineNumberTable" {
                let (start, line) = *code.raw_lines.get(at)?;
                return Some(i32::from(if category == DEBUG_START { start } else { line }));
            }
            let var = code.variables.get(at)?;
            return Some(match category {
                DEBUG_START => var.start as i32,
                DEBUG_LENGTH => (var.end - var.start) as i32,
                DEBUG_NAME => i32::from(var.name_index),
                DEBUG_DESCRIPTOR => i32::from(var.descriptor_index),
                _ => i32::from(var.slot),
            });
        }
        let class = &self.0;
        let index = usize::try_from(index).ok()?;
        Some(match (category, property) {
            (c, _) if c >= decoded::BASE => {
                if property == decoded::BYTE {
                    return self
                        .0
                        .methods
                        .get((c - decoded::BASE) as usize)?
                        .code
                        .as_ref()?
                        .bytes
                        .get(index)
                        .copied()
                        .map(i32::from);
                }
                if property == decoded::COUNT && self.instructions(c).is_none() {
                    return Some(-1);
                }
                return self.instructions(c)?.number(property, index);
            }
            (NEST_MEMBERS, COUNT) => class.nest_members.len() as i32,
            (PERMITTED, COUNT) => class.permitted_subclasses.as_ref()?.len() as i32,
            (THROWS, COUNT) => class.methods.get(index)?.exceptions.len() as i32,
            (FIELD_CONSTANT, _) => return self.field_constant(index)?.number(property, 0),
            (NODE, _) => return self.2.number(index, property),
            (
                _,
                VISIBLE | INVISIBLE | VISIBLE_PARAMETERS | INVISIBLE_PARAMETERS | DEFAULT_VALUE | VISIBLE_TYPES | INVISIBLE_TYPES,
            ) => return self.2.root(category, index, property),
            (_, ATTRIBUTE_COUNT) => self.attributes(category, index)?.len() as i32,
            (_, p) if p >= ATTRIBUTE_OFFSET_BASE => {
                let row = self.attributes(category, index)?.get((p - ATTRIBUTE_OFFSET_BASE) as usize)?;
                i32::try_from(row.payload_offset()).ok()?
            }
            (_, p) if p >= ATTRIBUTE_VALUE_BASE => {
                i32::from(self.attributes(category, index)?.get((p - ATTRIBUTE_VALUE_BASE) as usize)?.first?)
            }
            (_, p) if p >= ATTRIBUTE_NAME_BASE => {
                i32::from(self.attributes(category, index)?.get((p - ATTRIBUTE_NAME_BASE) as usize)?.name_index)
            }
            (_, p) if p >= ORIGINAL_ATTRIBUTE_BASE => {
                let kind =
                    AttributeKind::from_name(self.attribute_name(category, index, p)?) as i32;
                if p < ATTRIBUTE_BASE {
                    kind.min(AttributeKind::Unknown as i32)
                } else {
                    kind
                }
            }
            (METHOD, MAX_STACK) => i32::from(class.methods.get(index)?.code.as_ref()?.max_stack),
            (METHOD, MAX_LOCALS) => i32::from(class.methods.get(index)?.code.as_ref()?.max_locals),
            (METHOD, CODE_LENGTH) => class.methods.get(index)?.code.as_ref()?.bytes.len() as i32,
            (INNER_CLASS, COUNT) => self.1.inner_classes.len() as i32,
            (INNER_CLASS, NAME_INDEX) => i32::from(self.1.inner_classes.get(index)?.inner_index),
            (INNER_CLASS, SUPER_INDEX) => i32::from(self.1.inner_classes.get(index)?.outer_index),
            (INNER_CLASS, DESCRIPTOR_INDEX) => i32::from(self.1.inner_classes.get(index)?.simple_index),
            (INNER_CLASS, FLAGS) => i32::from(self.1.inner_classes.get(index)?.access),
            (ENCLOSING, POOL_INDEX) => i32::from(self.1.enclosing_method_index),
            (CLASS, NAME_INDEX) => i32::from(self.1.this_index),
            (CLASS, SUPER_INDEX) => i32::from(self.1.super_index),
            (INTERFACE, NAME_INDEX) => i32::from(*self.1.interface_indices.get(index)?),
            (FIELD | METHOD | COMPONENT, NAME_INDEX | DESCRIPTOR_INDEX) => {
                let indices = match category {
                    FIELD => &self.1.field_indices,
                    METHOD => &self.1.method_indices,
                    _ => &self.1.component_indices,
                };
                i32::from(indices.get(index)?[usize::from(property == DESCRIPTOR_INDEX)])
            }
            (CLASS, FLAGS) => i32::from(class.access),
            (CLASS, MAJOR) => i32::from(class.version.major),
            (CLASS, MINOR) => i32::from(class.version.minor),
            (FIELD, FLAGS) => i32::from(class.fields.get(index)?.access),
            (METHOD, FLAGS) => i32::from(class.methods.get(index)?.access),
            (COMPONENT, COUNT) => class.record.as_ref()?.len() as i32,
            (FIELD, COUNT) => class.fields.len() as i32,
            (METHOD, COUNT) => class.methods.len() as i32,
            (INTERFACE, COUNT) => class.interfaces.len() as i32,
            _ => return None,
        })
    }

    fn attribute_name(&self, category: i32, index: usize, property: i32) -> Option<&str> {
        let base = if property >= ATTRIBUTE_BASE {
            ATTRIBUTE_BASE
        } else {
            ORIGINAL_ATTRIBUTE_BASE
        };
        self.attributes(category, index)?
            .get((property - base) as usize)
            .map(|row| row.name.as_str())
    }

    /// Encoded JVM constants may contain unpaired surrogate code units.
    pub fn debug_string(&self, category: i32, index: i32) -> Option<String> {
        decoded::debug::render(&self.0, &self.1, category, usize::try_from(index).ok()?, |method| self.frames(method))
    }

    pub fn pool_utf8(&self, index: i32) -> Option<Vec<u16>> {
        self.0.pool_utf8(index.try_into().ok()?)
    }

    /// Builders only store their additions. Index the immutable parent once
    /// per table on first lookup, keeping bootstrap index zero distinct from a miss.
    pub fn find_builder_entry(&self, table: i32, key: &[u16]) -> Option<i32> {
        let (index, len) = match table {
            POOL_RECORD => (&self.6.constants, self.0.pool_size()),
            BOOTSTRAP_RECORD => (&self.6.bootstraps, self.0.bootstrap_count()),
            _ => return None,
        };
        let entries = index.get_or_init(|| {
            (0..len as i32)
                .filter_map(|i| Some((self.builder_key(table, i)?.into_boxed_slice(), i)))
                .collect()
        });
        entries.get(key).copied()
    }

    /// Use the same keys as memberentry::pool_builder without recursively
    /// resolving entries. Bootstrap arguments may refer back to their method.
    pub fn builder_key(&self, table: i32, index: i32) -> Option<Vec<u16>> {
        use std::fmt::Write;
        let index = usize::try_from(index).ok()?;
        let key = match table {
            BOOTSTRAP_RECORD => {
                let (handle, args) = self.0.bootstrap_record(index)?;
                let mut key = format!("{handle}:");
                for arg in args {
                    write!(key, "{arg},").ok()?;
                }
                key
            }
            POOL_RECORD => {
                let [tag, a, b] = self.0.pool_record(index)?;
                match tag {
                    1 => {
                        // Strings can contain isolated UTF-16 surrogate units.
                        let mut units = vec![u16::from(b'1'), u16::from(b':')];
                        units.extend(self.0.pool_utf8(index)?);
                        return Some(units);
                    }
                    3 | 4 | 7 | 8 | 16 | 19 | 20 => format!("{tag}:{a}"),
                    5 | 6 => {
                        let bits = (i64::from(b) << 32) | i64::from(a as u32);
                        format!("{tag}:{bits}")
                    }
                    9..=12 | 15 | 17 | 18 => format!("{tag}:{a}:{b}"),
                    _ => return None,
                }
            }
            _ => return None,
        };
        Some(key.encode_utf16().collect())
    }

    pub fn code_text(&self, category: i32, property: i32, index: i32) -> Option<&[u16]> {
        if category == CLASS {
            return match property {
                MODULE_TARGET => self.1.module_data.target.as_deref(),
                HASH_ALGORITHM => self.1.module_data.hash_algorithm.as_deref(),
                SOURCE_ID => self.1.source_id.as_deref(),
                COMPILATION_ID => self.1.compilation_id.as_deref(),
                _ => None,
            };
        }
        if category == FIELD_CONSTANT {
            return self.field_constant(usize::try_from(index).ok()?)?.text(property, 0);
        }
        if category < decoded::BASE {
            return None;
        }
        self.instructions(category)?
            .text(property, usize::try_from(index).ok()?)
    }

    pub fn parameter_name(&self, method: i32, row: i32) -> Option<Vec<u16>> {
        self.0.parameter_name_units(method.try_into().ok()?, row.try_into().ok()?)
    }

    pub fn annotation_text(&self, index: i32, property: i32) -> Option<&[u16]> {
        self.2.text(usize::try_from(index).ok()?, property)
    }

    // Preserve the position as attributes with identical names can repeat.
    pub fn attribute_bytes(&self, category: i32, index: i32) -> Option<&[u8]> {
        use crate::java::classfile::ModelOwner;
        let member = (index as u32 >> 16) as usize;
        let position = (index & 0xffff) as usize;
        let owner = match category {
            CLASS => ModelOwner::Class,
            FIELD => ModelOwner::Field(member),
            METHOD => ModelOwner::Method(member),
            COMPONENT => ModelOwner::Component(member),
            CODE => return self.1.code.get(member)?.raw.get(&position).map(Vec::as_slice),
            _ => return None,
        };
        self.1.raw.get(&(owner, position)).map(Vec::as_slice)
    }

    pub fn module_hash(&self, index: i32) -> Option<&[u8]> {
        Some(&self.1.module_data.hashes.get(usize::try_from(index).ok()?)?.bytes)
    }

    pub fn text(&self, category: i32, property: i32, index: i32) -> Option<&str> {
        if category == VERIFICATION && property == NAME {
            return self.verification_errors().get(usize::try_from(index).ok()?).map(String::as_str);
        }
        if matches!(category, frames::LOCAL_TYPE | frames::STACK_TYPE) {
            return self.frames(property.try_into().ok()?)?.text(category, index);
        }
        if category == MODULE_HASHES {
            return Some(&self.1.module_data.hashes.get(usize::try_from(index).ok()?)?.name);
        }
        if (MODULE_INFO..=PACKAGES).contains(&category) {
            let data = &self.1.module_data;
            let module = self.0.module.as_ref()?;
            // Nested target lists use two unsigned u2 ordinals.
            let i = index as u32 as usize;
            return Some(match (category, property) {
                (MODULE_INFO, NAME) => &module.name,
                (MODULE_INFO, MODULE_VERSION) => module.file.version.as_deref()?,
                (REQUIRES, NAME) => &module.requires.get(i)?.0,
                (REQUIRES, MODULE_VERSION) => module.file.requires.get(&module.requires.get(i)?.0)?.version.as_deref()?,
                (EXPORTS, NAME) => &data.exports.get(i)?.name,
                (OPENS, NAME) => &data.opens.get(i)?.name,
                (PACKAGES, NAME) => &data.packages.get(i)?.1,
                (USES, NAME) => module.uses.get(i)?,
                (PROVIDES, NAME) => &module.provides.get(i)?.0,
                (EXPORTS | OPENS | PROVIDES, TARGET_NAME) => {
                    let rows = match category {
                        EXPORTS => &module.exports,
                        OPENS => &module.opens,
                        _ => &module.provides,
                    };
                    rows.get(i >> 16)?.1.get(i & 0xffff)?
                }
                _ => return None,
            });
        }
        if matches!(category, DEBUG_NAME | DEBUG_DESCRIPTOR) {
            let (code, table, row) = self.debug_row(property, index)?;
            let var = code.variables.get(code.debug_ranges.get(table)?.clone().nth(row)?)?;
            return Some(if category == DEBUG_NAME { &var.name } else { &var.descriptor });
        }
        let class = &self.0;
        let index = usize::try_from(index).ok()?;
        Some(match (category, property) {
            (_, p) if p >= ORIGINAL_ATTRIBUTE_BASE => self.attribute_name(category, index, p)?,
            (NEST_HOST, _) => class.nest_host.as_deref()?,
            (MODULE_MAIN, _) => class.module.as_ref()?.file.main_class.as_deref()?,
            (NEST_MEMBERS, _) => class.nest_members.get(index)?,
            (PERMITTED, _) => class.permitted_subclasses.as_ref()?.get(index)?,
            (THROWS, method) => class.methods.get(usize::try_from(method).ok()?)?.exceptions.get(index)?,
            (CLASS, SOURCE_FILE) => class.source_file.as_deref()?,
            (CLASS, SIGNATURE) => class.signature.as_deref()?,
            (COMPONENT, NAME) => &class.record.as_ref()?.get(index)?.name,
            (COMPONENT, DESCRIPTOR) => &class.record.as_ref()?.get(index)?.descriptor,
            (COMPONENT, SIGNATURE) => class.record.as_ref()?.get(index)?.signature.as_deref()?,
            (FIELD, SIGNATURE) => class.fields.get(index)?.signature.as_deref()?,
            (METHOD, SIGNATURE) => class.methods.get(index)?.signature.as_deref()?,
            (ENCLOSING, SUPER) => &class.enclosing_method.as_ref()?.class,
            (ENCLOSING, NAME) => &class.enclosing_method.as_ref()?.method.as_ref()?.0,
            (ENCLOSING, DESCRIPTOR) => &class.enclosing_method.as_ref()?.method.as_ref()?.1,
            (INNER_CLASS, NAME) => &self.1.inner_classes.get(index)?.inner,
            (INNER_CLASS, SUPER) => self.1.inner_classes.get(index)?.outer.as_deref()?,
            (INNER_CLASS, DESCRIPTOR) => self.1.inner_classes.get(index)?.simple.as_deref()?,
            (CLASS, NAME) => &class.name,
            (CLASS, SUPER) => class.super_class.as_deref()?,
            (FIELD, NAME) => &class.fields.get(index)?.name,
            (FIELD, DESCRIPTOR) => &class.fields.get(index)?.descriptor,
            (METHOD, NAME) => &class.methods.get(index)?.name,
            (METHOD, DESCRIPTOR) => &class.methods.get(index)?.descriptor,
            (INTERFACE, NAME) => class.interfaces.get(index)?,
            _ => return None,
        })
    }
}
