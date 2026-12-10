//! Structural data for java.lang.classfile read models.

use crate::java::classfile::ClassFile;

pub const LATEST_MAJOR: i32 = 69;
pub const CLASS: i32 = 0;
pub const FIELD: i32 = 1;
pub const METHOD: i32 = 2;
pub const INTERFACE: i32 = 3;

pub const FLAGS: i32 = 0;
pub const MAJOR: i32 = 1;
pub const MINOR: i32 = 2;
pub const COUNT: i32 = 3;

pub const NAME: i32 = 0;
pub const DESCRIPTOR: i32 = 1;
pub const SUPER: i32 = 2;

pub struct ReadModel(ClassFile);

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
        ClassFile::read_model(bytes).map(Self).map_err(|error| {
            let reason = error.root_cause().to_string();
            if reason.starts_with("truncated classfile data") {
                "Reading beyond classfile bounds".into()
            } else {
                reason
            }
        })
    }

    pub fn number(&self, category: i32, property: i32, index: i32) -> Option<i32> {
        let class = &self.0;
        let index = usize::try_from(index).ok()?;
        Some(match (category, property) {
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

    pub fn text(&self, category: i32, property: i32, index: i32) -> Option<&str> {
        let class = &self.0;
        let index = usize::try_from(index).ok()?;
        Some(match (category, property) {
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
