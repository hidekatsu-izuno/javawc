//! Class file input for runtime definition through a Java class loader.

use std::{
    io::{Cursor, Write},
    sync::OnceLock,
};

use anyhow::{Context, Result, ensure};
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::java::{
    JavaVersion,
    binary_archive::BinaryArchive,
    classfile::{
        AnnotationMetadata, ClassFile, ClassNesting, FINAL, MODULE, PRIVATE, PROTECTED, PUBLIC,
        STATIC,
    },
};

pub type LinkedFinalMethods = std::collections::BTreeMap<i32, FinalMethodClass>;

#[derive(serde::Deserialize, serde::Serialize)]
pub struct FinalMethodClass {
    pub name: String,
    pub methods: Vec<(String, String, bool)>,
}

pub fn required_override_package(access: u16, name: &str) -> Option<bool> {
    (access & FINAL != 0 && can_override(access, name))
        .then_some(access & (PUBLIC | PROTECTED) == 0)
}

fn can_override(access: u16, name: &str) -> bool {
    access & (PRIVATE | STATIC) == 0 && !name.starts_with('<')
}

pub const CLASS_ID_BASE: i32 = 1 << 30;
pub const PUBLIC_DECLARING_CLASS: i32 = 1 << 16;
pub const DECLARING_CLASS_MAJOR_SHIFT: i32 = 17;
pub const PARAMETER_NAME_PRESENT: i32 = 1 << 16;
pub const PRIMITIVE_DESCRIPTORS: &[u8] = b"ZBSCIJFD";
pub const INITIALIZER: &str = "javawc.initialize-defined-class";
pub const THROWABLE_NAME: &str = "javawc.defined-throwable-name";
pub const UNBOX_ARGUMENT: &str = "javawc.unbox-defined-argument";
pub const FORMAT: i32 = 1;
pub const VERSION: i32 = 2;
pub const WRONG_NAME: i32 = 3;
pub const PROHIBITED: i32 = 4;
pub const BAD_ARGUMENT: i32 = 1;
pub const SEALED_CLASS_KIND: i32 = 2;
pub(crate) const MEMBER_CLASS_KIND: i32 = 4;
pub(crate) const LOCAL_CLASS_KIND: i32 = 8;
pub(crate) const ANONYMOUS_CLASS_KIND: i32 = 16;
pub(crate) const HIDDEN_CLASS_KIND: i32 = 32;
pub const UNLINKED: i32 = 2;
pub const BODY_EXCEPTION: i32 = 32;
pub const INITIALIZATION_EXCEPTION: i32 = 64;
pub(crate) const ANNOTATION_DECLARED: i32 = 1;
pub(crate) const ANNOTATION_RUNTIME: i32 = 2;
pub(crate) const ANNOTATION_INHERITED: i32 = 4;
pub(crate) const ANNOTATION_MALFORMED: i32 = -1;
pub const EXCEPTION_CLASSES: &[&str] = &[
    "java.lang.RuntimeException",
    "java.lang.ArithmeticException",
    "java.lang.IllegalArgumentException",
    "java.lang.IllegalStateException",
    "java.lang.NullPointerException",
    "java.lang.AssertionError",
    "java.lang.ExceptionInInitializerError",
    "java.lang.NoClassDefFoundError",
    "java.lang.IndexOutOfBoundsException",
    "java.lang.ArrayIndexOutOfBoundsException",
    "java.lang.UnsupportedOperationException",
    "java.lang.ClassCastException",
    "java.lang.ArrayStoreException",
    "java.lang.NegativeArraySizeException",
    "java.lang.Throwable",
];

pub(crate) fn nesting_flags(file: &ClassFile) -> i32 {
    if file.enclosing_method.is_some() {
        if file.simple_name.is_empty() {
            ANONYMOUS_CLASS_KIND
        } else {
            LOCAL_CLASS_KIND
        }
    } else if matches!(file.nesting, ClassNesting::Member { .. }) {
        MEMBER_CLASS_KIND
    } else {
        0
    }
}

pub fn binding_member(digest: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut member = String::with_capacity(64);
    for &byte in digest {
        member.push(char::from(HEX[usize::from(byte >> 4)]));
        member.push(char::from(HEX[usize::from(byte & 15)]));
    }
    member
}

pub struct Class {
    bytes: Vec<u8>,
    file: ClassFile,
    annotation_metadata: OnceLock<Option<AnnotationMetadata>>,
    target: JavaVersion,
    preview: bool,
    remap: bool,
}

impl Class {
    pub fn read(bytes: Vec<u8>, target: JavaVersion, preview: bool, remap: bool) -> Result<Self> {
        Self::read_with_binding(bytes, target, preview, remap, |_| Ok(None))
    }

    pub fn read_with_binding(
        mut bytes: Vec<u8>,
        target: JavaVersion,
        preview: bool,
        remap: bool,
        bind: impl FnOnce(&[u8; 32]) -> Result<Option<Vec<u8>>>,
    ) -> Result<Self> {
        let mut file = ClassFile::read_with_servlet_namespace(&bytes, target, preview, remap)?;
        if file.runtime_binding {
            let digest = file
                .runtime_binding_digest
                .context("virtual class declaration has no implementation")?;
            let body = bind(&digest)?.context("virtual class declaration has no implementation")?;
            ensure!(
                openssl::sha::sha256(&body) == digest,
                "virtual class implementation digest mismatch"
            );
            let implementation =
                ClassFile::read_with_servlet_namespace(&body, target, preview, remap)?;
            ensure!(
                !implementation.runtime_binding && file.matches_declaration(&implementation),
                "virtual class declaration does not match its implementation"
            );
            file = implementation;
            bytes = body;
        }
        ensure!(
            file.access & MODULE == 0,
            "module descriptor is not a class definition"
        );
        ensure!(file.super_class.is_some(), "missing superclass");
        ensure!(
            file.access & crate::java::classfile::INTERFACE == 0
                || file.super_class.as_deref() == Some("java/lang/Object"),
            "interface must name Object as its superclass"
        );
        let mut interfaces = std::collections::HashSet::new();
        ensure!(
            file.interfaces.iter().all(|name| interfaces.insert(name)),
            "duplicate direct superinterface"
        );
        Ok(Self {
            bytes,
            file,
            annotation_metadata: OnceLock::new(),
            target,
            preview,
            remap,
        })
    }

    pub fn name(&self) -> &str {
        &self.file.name
    }

    pub fn simple_name(&self) -> &str {
        &self.file.simple_name
    }

    pub fn enclosing_class_name(&self) -> Option<&str> {
        self.file.enclosing_class_name()
    }

    pub fn enclosing_executable(&self, constructor: bool) -> Option<(&str, &str)> {
        let (name, descriptor) = self.file.enclosing_method.as_ref()?.method.as_ref()?;
        (name != "<clinit>" && constructor == (name == "<init>"))
            .then_some((name.as_str(), descriptor.as_str()))
    }

    pub fn declares_executable(&self, name: &str, descriptor: &str) -> bool {
        self.file
            .methods
            .iter()
            .any(|method| method.name == name && method.descriptor == descriptor)
    }

    pub fn kind_flags(&self) -> i32 {
        let sealed = i32::from(self.file.permitted_subclasses.is_some()) * SEALED_CLASS_KIND;
        sealed | nesting_flags(&self.file)
    }

    pub fn superclass(&self) -> Option<&str> {
        self.file.super_class.as_deref()
    }

    pub fn interface(&self, index: usize) -> Option<&str> {
        self.file.interfaces.get(index).map(String::as_str)
    }

    pub fn permitted_subclasses(&self) -> Option<&[String]> {
        self.file.permitted_subclasses.as_deref()
    }

    pub fn access(&self) -> u16 {
        self.file.access
    }

    pub fn release(&self) -> u16 {
        self.target.release()
    }

    pub fn override_signatures(&self) -> impl Iterator<Item = (&str, &str)> {
        self.file.methods.iter().filter_map(|method| {
            can_override(method.access, &method.name)
                .then_some((method.name.as_str(), method.descriptor.as_str()))
        })
    }

    pub fn final_method_requires_package(&self, name: &str, descriptor: &str) -> Option<bool> {
        let method = self
            .file
            .methods
            .iter()
            .find(|method| method.name == name && method.descriptor == descriptor)?;
        required_override_package(method.access, name)
    }

    pub fn modifiers(&self) -> u16 {
        self.file.reflected_class_modifiers()
    }

    pub fn is_public(&self) -> bool {
        self.file.access & PUBLIC != 0
    }

    pub fn reflected_method_flags(&self, access: u16) -> i32 {
        i32::from(access)
            | (i32::from(self.is_public()) * PUBLIC_DECLARING_CLASS)
            | (i32::from(self.file.version.major) << DECLARING_CLASS_MAJOR_SHIFT)
    }

    pub fn annotation_bits(&self, queried_name: Option<&str>) -> i32 {
        let Some(metadata) = self.annotation_metadata.get_or_init(|| {
            self.file
                .runtime_annotations(|_| true)
                .ok()
                .map(AnnotationMetadata::read)
        }) else {
            return ANNOTATION_MALFORMED;
        };
        let mut bits = 0;
        if metadata.runtime {
            bits |= ANNOTATION_RUNTIME;
        }
        if metadata.inherited {
            bits |= ANNOTATION_INHERITED;
        }
        if let Some(name) = queried_name
            && metadata.names.iter().any(|annotation| annotation == name)
        {
            bits |= ANNOTATION_DECLARED;
        }
        bits
    }

    pub fn methods(&self) -> impl Iterator<Item = Method<'_>> {
        self.file.methods.iter().filter_map(|method| {
            if method.access & STATIC == 0 || method.name.starts_with('<') {
                return None;
            }
            let (parameters, result) = primitive_signature(&method.descriptor)?;
            Some(Method {
                name: &method.name,
                descriptor: &method.descriptor,
                parameters,
                result,
                access: method.access,
            })
        })
    }

    pub fn method_parameters(
        &self,
        method: &Method<'_>,
    ) -> std::result::Result<Vec<Parameter>, Vec<u16>> {
        let resolved =
            self.file
                .method_parameters(method.name, method.descriptor, method.parameters.len())?;
        let mut entries = resolved.into_iter().flatten();
        Ok((0..method.parameters.len())
            .map(|index| {
                let entry = entries.next();
                let flags = entry.as_ref().map_or(0, |entry| entry.access);
                let name = entry.and_then(|entry| entry.name);
                Parameter {
                    flags: i32::from(flags),
                    name_present: name.is_some(),
                    name: name.unwrap_or_else(|| format!("arg{index}").encode_utf16().collect()),
                }
            })
            .collect())
    }

    /// Compile the callable entry points together so all invocations share the
    /// class initializer and static fields.
    pub fn compile(&self) -> Result<Vec<u8>> {
        let mut jar = ZipWriter::new(Cursor::new(Vec::new()));
        jar.start_file(
            format!("{}.class", self.name()),
            SimpleFileOptions::default(),
        )?;
        jar.write_all(&self.bytes)?;
        let archive = BinaryArchive::open(jar.finish()?, self.target, false)?;
        super::bytecode::link::compile_defined_class(
            archive,
            self.target,
            self.preview,
            self.remap,
            self.name(),
            self.methods()
                .map(|method| (method.name, method.descriptor)),
        )
    }
}

pub struct Method<'a> {
    pub name: &'a str,
    pub descriptor: &'a str,
    pub parameters: &'a [u8],
    pub result: u8,
    pub access: u16,
}

impl Method<'_> {
    pub fn is_public(&self) -> bool {
        self.access & PUBLIC != 0
    }
}

pub struct Parameter {
    pub flags: i32,
    pub name_present: bool,
    pub name: Vec<u16>,
}

fn primitive_signature(descriptor: &str) -> Option<(&[u8], u8)> {
    let (parameters, result) = descriptor.strip_prefix('(')?.split_once(')')?;
    let &[result] = result.as_bytes() else {
        return None;
    };
    (parameters
        .bytes()
        .all(|value| PRIMITIVE_DESCRIPTORS.contains(&value))
        && (result == b'V' || PRIMITIVE_DESCRIPTORS.contains(&result)))
    .then_some((parameters.as_bytes(), result))
}
