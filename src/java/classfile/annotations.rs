use anyhow::{Context, Result, bail, ensure};
use indexmap::IndexMap;

use super::{Constant, Number, Pool, Reader, attributes};

#[derive(Clone, Eq, PartialEq)]
pub(crate) struct RuntimeAnnotation {
    pub descriptor: String,
    pub elements: IndexMap<String, AnnotationValue>,
}

#[derive(Clone, Eq, PartialEq)]
pub(crate) enum AnnotationValue {
    Integer(i32),
    Narrow(u8, i32),
    Long(i64),
    Float(u32),
    Double(u64),
    Boolean(bool),
    String(Vec<u16>),
    Enum { descriptor: String, name: String },
    Annotation(RuntimeAnnotation),
    Array(Vec<Self>),
    Class(String),
}

pub(crate) struct ClassDeclarations {
    pub access: u16,
    pub name: String,
    pub parents: Vec<String>,
    pub annotations: Vec<RuntimeAnnotation>,
    pub member_annotations: Vec<RuntimeAnnotation>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TypeAnnotationTarget {
    ClassTypeParameter(u8),
    MethodTypeParameter(u8),
    Supertype(u16),
    ClassBound(u8, u8),
    MethodBound(u8, u8),
    Field,
    Return,
    Receiver,
    Parameter(u8),
    Throws(u16),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TypePathStep {
    Array,
    Inner,
    Wildcard,
    Argument(u8),
}

pub(crate) struct TypeAnnotation {
    pub target: TypeAnnotationTarget,
    pub path: Vec<TypePathStep>,
    pub annotation: RuntimeAnnotation,
}

pub(super) fn read_type_attribute(pool: &Pool, bytes: &[u8]) -> Result<Vec<TypeAnnotation>> {
    use TypeAnnotationTarget as Target;

    let mut input = Reader::new(bytes);
    let count = usize::from(input.u16()?);
    let mut annotations = Vec::new();
    for _ in 0..count {
        let target = match input.u8()? {
            0x00 => Target::ClassTypeParameter(input.u8()?),
            0x01 => Target::MethodTypeParameter(input.u8()?),
            0x10 => Target::Supertype(input.u16()?),
            0x11 => Target::ClassBound(input.u8()?, input.u8()?),
            0x12 => Target::MethodBound(input.u8()?, input.u8()?),
            0x13 => Target::Field,
            0x14 => Target::Return,
            0x15 => Target::Receiver,
            0x16 => Target::Parameter(input.u8()?),
            0x17 => Target::Throws(input.u16()?),
            tag => bail!("invalid declaration type annotation target {tag:#04x}"),
        };
        let path = (0..input.u8()?)
            .map(|_| match (input.u8()?, input.u8()?) {
                (0, 0) => Ok(TypePathStep::Array),
                (1, 0) => Ok(TypePathStep::Inner),
                (2, 0) => Ok(TypePathStep::Wildcard),
                (3, index) => Ok(TypePathStep::Argument(index)),
                _ => bail!("invalid type annotation path"),
            })
            .collect::<Result<_>>()?;
        annotations.push(TypeAnnotation {
            target,
            path,
            annotation: RuntimeAnnotation::read(pool, &mut input, 0)?,
        });
    }
    input.finish()?;
    Ok(annotations)
}

pub(crate) const RETENTION: &str = "Ljava/lang/annotation/Retention;";
pub(crate) const INHERITED: &str = "Ljava/lang/annotation/Inherited;";

pub(crate) struct AnnotationMetadata {
    pub names: Vec<String>,
    pub runtime: bool,
    pub inherited: bool,
}

impl AnnotationMetadata {
    pub(crate) fn read(annotations: Vec<RuntimeAnnotation>) -> Self {
        let mut runtime = false;
        let mut inherited = false;
        let mut names = Vec::with_capacity(annotations.len());
        for annotation in annotations {
            match annotation.descriptor.as_str() {
                RETENTION => {
                    runtime = matches!(
                        annotation.elements.get("value"),
                        Some(AnnotationValue::Enum { descriptor, name })
                            if descriptor == "Ljava/lang/annotation/RetentionPolicy;" && name == "RUNTIME"
                    );
                }
                INHERITED => inherited = true,
                _ => {}
            }
            if let Some(name) = annotation
                .descriptor
                .strip_prefix('L')
                .and_then(|desc| desc.strip_suffix(';'))
            {
                names.push(name.to_owned());
            }
        }
        Self {
            names,
            runtime,
            inherited,
        }
    }
}

/// Reads declaration annotations without decoding method bodies.
pub(crate) fn runtime_annotations(
    bytes: &[u8],
    namespace: super::JakartaNamespace<'_>,
    include: impl Fn(&str) -> bool,
) -> Result<Vec<RuntimeAnnotation>> {
    let mut input = Reader::new(bytes);
    ensure!(input.u32()? == 0xcafebabe, "invalid classfile magic");
    input.bytes(4)?; // Version
    let mut pool = Pool::read(&mut input)?;
    pool.remap_servlet = namespace.enabled;
    pool.aliases = namespace.aliases.cloned();
    input.bytes(6)?; // Access flags, this class, and superclass
    let interfaces = usize::from(input.u16()?);
    input.bytes(interfaces * 2)?;
    for _ in 0..2 {
        for _ in 0..input.u16()? {
            input.bytes(6)?; // Access flags, name, and descriptor
            attributes(&pool, &mut input, |_, _| Ok(()))?;
        }
    }
    let mut annotations = None;
    attributes(&pool, &mut input, |name, bytes| {
        if name != "RuntimeVisibleAnnotations" {
            return Ok(());
        }
        ensure!(
            annotations.is_none(),
            "duplicate RuntimeVisibleAnnotations attribute"
        );
        annotations = Some(read_attribute(&pool, bytes, &include)?);
        Ok(())
    })?;
    input.finish()?;
    Ok(annotations.unwrap_or_default())
}

/// Reads hierarchy and matching declaration annotations without decoding method bodies.
pub(crate) fn class_declarations(
    bytes: &[u8],
    namespace: super::JakartaNamespace<'_>,
    include: impl Fn(&str) -> bool,
) -> Result<ClassDeclarations> {
    let mut input = Reader::new(bytes);
    ensure!(input.u32()? == 0xcafebabe, "invalid classfile magic");
    input.bytes(4)?; // Version
    let mut pool = Pool::read(&mut input)?;
    pool.remap_servlet = namespace.enabled;
    pool.aliases = namespace.aliases.cloned();
    let access = input.u16()?;
    let name = pool.class(input.u16()?)?;
    let mut parents = Vec::new();
    let parent = input.u16()?;
    if parent != 0 {
        parents.push(pool.class(parent)?);
    }
    for _ in 0..input.u16()? {
        parents.push(pool.class(input.u16()?)?);
    }
    let mut member_annotations = Vec::new();
    for _ in 0..2 {
        for _ in 0..input.u16()? {
            input.bytes(6)?; // Access flags, name, and descriptor
            attributes(&pool, &mut input, |attribute, bytes| {
                if attribute == "RuntimeVisibleAnnotations" {
                    member_annotations.extend(read_attribute(&pool, bytes, &include)?);
                }
                Ok(())
            })?;
        }
    }
    let mut annotations = None;
    attributes(&pool, &mut input, |attribute, bytes| {
        if attribute == "RuntimeVisibleAnnotations" {
            ensure!(
                annotations.is_none(),
                "duplicate RuntimeVisibleAnnotations attribute"
            );
            annotations = Some(read_attribute(&pool, bytes, &include)?);
        }
        Ok(())
    })?;
    input.finish()?;
    Ok(ClassDeclarations {
        access,
        name,
        parents,
        annotations: annotations.unwrap_or_default(),
        member_annotations,
    })
}

pub(super) fn read_attribute(
    pool: &Pool,
    bytes: &[u8],
    include: impl Fn(&str) -> bool,
) -> Result<Vec<RuntimeAnnotation>> {
    let mut input = Reader::new(bytes);
    let mut selected = Vec::new();
    for _ in 0..input.u16()? {
        let annotation = RuntimeAnnotation::read(pool, &mut input, 0)?;
        if include(&annotation.descriptor) {
            selected.push(annotation);
        }
    }
    input.finish()?;
    Ok(selected)
}

pub(super) fn read_parameters(pool: &Pool, bytes: &[u8]) -> Result<Vec<Vec<RuntimeAnnotation>>> {
    let mut input = Reader::new(bytes);
    let rows = (0..input.u8()?)
        .map(|_| {
            (0..input.u16()?)
                .map(|_| RuntimeAnnotation::read(pool, &mut input, 0))
                .collect()
        })
        .collect::<Result<_>>()?;
    input.finish()?;
    Ok(rows)
}

pub(super) fn read_default(pool: &Pool, bytes: &[u8]) -> Result<AnnotationValue> {
    let mut input = Reader::new(bytes);
    let value = AnnotationValue::read(pool, &mut input, 0)?;
    input.finish()?;
    Ok(value)
}

impl RuntimeAnnotation {
    fn read(pool: &Pool, input: &mut Reader<'_>, depth: usize) -> Result<Self> {
        let descriptor = pool.descriptor(input.u16()?)?;
        let mut elements = IndexMap::new();
        for _ in 0..input.u16()? {
            let name = pool.text(input.u16()?)?;
            let value = AnnotationValue::read(pool, input, depth)?;
            ensure!(
                elements.insert(name.clone(), value).is_none(),
                "duplicate annotation element {name}"
            );
        }
        Ok(Self {
            descriptor,
            elements,
        })
    }
}

impl AnnotationValue {
    fn read(pool: &Pool, input: &mut Reader<'_>, depth: usize) -> Result<Self> {
        ensure!(
            depth < 128,
            "classfile annotation nesting exceeds the supported depth"
        );
        Ok(match input.u8()? {
            kind @ (b'B' | b'C' | b'I' | b'S' | b'Z') => {
                let Constant::Number(Number::Int(value)) = *pool.entry(input.u16()?)? else {
                    bail!("expected an integer constant in annotation");
                };
                match kind {
                    b'I' => Self::Integer(value),
                    b'Z' => Self::Boolean(value != 0),
                    _ => Self::Narrow(kind, value),
                }
            }
            b'J' => {
                let Constant::Number(Number::Long(value)) = *pool.entry(input.u16()?)? else {
                    bail!("expected a long constant in annotation");
                };
                Self::Long(value)
            }
            kind @ (b'D' | b'F') => match (kind, pool.entry(input.u16()?)?) {
                (b'D', Constant::Number(Number::Double(bits))) => Self::Double(*bits),
                (b'F', Constant::Number(Number::Float(bits))) => Self::Float(*bits),
                _ => bail!("wrong numeric constant in annotation"),
            },
            b's' => {
                let units = pool
                    .entry(input.u16()?)?
                    .text_units()
                    .context("expected a Utf8 constant in annotation")?;
                Self::String(units)
            }
            b'e' => Self::Enum {
                descriptor: pool.descriptor(input.u16()?)?,
                name: pool.text(input.u16()?)?,
            },
            b'c' => Self::Class(pool.descriptor(input.u16()?)?),
            b'@' => Self::Annotation(RuntimeAnnotation::read(pool, input, depth + 1)?),
            b'[' => Self::Array(
                (0..input.u16()?)
                    .map(|_| Self::read(pool, input, depth + 1))
                    .collect::<Result<_>>()?,
            ),
            tag => bail!("invalid annotation element tag {tag:#x}"),
        })
    }
}
