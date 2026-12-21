//! Symbolic descriptors are independent of the availability of named classes.
pub const CLASS: i32 = 0;
pub const METHOD: i32 = 1;
pub const BINARY: i32 = 2;
pub const INTERNAL: i32 = 3;
pub const ARRAY: i32 = 4;
pub const COMPONENT: i32 = 5;
pub const PRIMITIVE: i32 = 6;
pub const IS_ARRAY: i32 = 7;
pub const REFERENCE: i32 = 8;
pub const PACKAGE: i32 = 9;
pub const DISPLAY: i32 = 10;
pub const COUNT: i32 = 11;
pub const PARAMETER: i32 = 12;
pub const RETURN: i32 = 13;
pub const METHOD_DISPLAY: i32 = 14;
pub const CLASS_STRING: i32 = 15;
pub const METHOD_STRING: i32 = 16;
pub const INVALID: i32 = -1;
pub const BOUNDS: i32 = -2;
pub const ONE_DIMENSION: i32 = 17;
pub const ENTRY: i32 = 18;

// Composition operations receive symbolic names and descriptors, never live classes.
pub const QUALIFIED: i32 = 19;
pub const NESTED: i32 = 20;
pub const NESTED_PATH: i32 = 21;
pub const FACTORY: i32 = 22;
pub const FACTORY_EMPTY: i32 = 23;
pub const FACTORY_LIST: i32 = 24;
pub const CHANGE_RETURN: i32 = 25;
pub const CHANGE_PARAMETER: i32 = 26;
pub const INSERT: i32 = 27;
pub const DROP: i32 = 28;
pub const BAD_RANGE: i32 = -3;
pub const BAD_OWNER: i32 = -4;
pub const REBUILD: i32 = 29;

/// Groups contain formal declarations, result/superclass, argument/interface
/// types and declared exceptions. A formal uses name, class bound and interfaces.
pub struct SignatureParts([Vec<String>; 4]);
impl SignatureParts {
    pub fn parse(kind: i32, text: &str) -> Option<Self> {
        crate::java::classfile::signatures::declaration_parts(kind, text).map(Self)
    }
    pub fn group(&self, index: i32) -> Option<&[String]> {
        self.0.get(index as usize).map(Vec::as_slice)
    }
}
