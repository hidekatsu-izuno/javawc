//! Structural data for java.lang.classfile read models.

use crate::java::classfile::{ClassFile, ModelAttributes};

pub const LATEST_MAJOR: i32 = 69;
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
// A class-file attribute table has at most 65535 entries. Reserve one
// property per entry so the index argument can still identify the member.
// The first encoding knew tags through Unknown (26). Preserve the tag
// ordering and map newer attributes to Unknown for those Wasm readers.
const ORIGINAL_ATTRIBUTE_BASE: i32 = 0x10000;
pub const ATTRIBUTE_BASE: i32 = 0x20000;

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

mod annotations;
use crate::wasm::bytecode::decoded;
pub use annotations::{
    CHILD, DEFAULT_VALUE, HIGH, INVISIBLE, INVISIBLE_PARAMETERS, LOW, NODE, TAG, VALUE, VISIBLE,
    VISIBLE_PARAMETERS,
};
use std::sync::OnceLock;
pub struct ReadModel(
    ClassFile,
    ModelAttributes,
    annotations::Table,
    Vec<OnceLock<Option<decoded::Table>>>,
    Vec<OnceLock<Option<decoded::Table>>>,
);

impl ReadModel {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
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
        ClassFile::read_model(bytes)
            .map(|(class, mut attributes)| {
                let table = annotations::Table::new(&mut attributes);
                let code = class.methods.iter().map(|_| OnceLock::new()).collect();
                let constants = class.fields.iter().map(|_| OnceLock::new()).collect();
                Self(class, attributes, table, code, constants)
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

    fn attributes(&self, category: i32, index: usize) -> Option<&[String]> {
        Some(match category {
            CLASS => &self.1.class,
            FIELD => self.1.fields.get(index)?,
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

    fn instructions(&self, category: i32) -> Option<&decoded::Table> {
        let method = usize::try_from(category - decoded::BASE).ok()?;
        self.3
            .get(method)?
            .get_or_init(|| decoded::Table::read(&self.0, method, self.1.code.get(method)?).ok())
            .as_ref()
    }

    pub fn number(&self, category: i32, property: i32, index: i32) -> Option<i32> {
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
                VISIBLE | INVISIBLE | VISIBLE_PARAMETERS | INVISIBLE_PARAMETERS | DEFAULT_VALUE,
            ) => return self.2.root(category, index, property),
            (_, ATTRIBUTE_COUNT) => self.attributes(category, index)?.len() as i32,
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
            (INNER_CLASS, FLAGS) => i32::from(self.1.inner_classes.get(index)?.access),
            (CLASS, FLAGS) => i32::from(class.access),
            (CLASS, MAJOR) => i32::from(class.version.major),
            (CLASS, MINOR) => i32::from(class.version.minor),
            (FIELD, FLAGS) => i32::from(class.fields.get(index)?.access),
            (METHOD, FLAGS) => i32::from(class.methods.get(index)?.access),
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
            .map(String::as_str)
    }

    /// Encoded JVM constants may contain unpaired surrogate code units.
    pub fn code_text(&self, category: i32, property: i32, index: i32) -> Option<&[u16]> {
        if category == FIELD_CONSTANT {
            return self.field_constant(usize::try_from(index).ok()?)?.text(property, 0);
        }
        if category < decoded::BASE {
            return None;
        }
        self.instructions(category)?
            .text(property, usize::try_from(index).ok()?)
    }

    pub fn annotation_text(&self, index: i32, property: i32) -> Option<&[u16]> {
        self.2.text(usize::try_from(index).ok()?, property)
    }

    pub fn text(&self, category: i32, property: i32, index: i32) -> Option<&str> {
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
            (FIELD, SIGNATURE) => class.fields.get(index)?.signature.as_deref()?,
            (METHOD, SIGNATURE) => class.methods.get(index)?.signature.as_deref()?,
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
