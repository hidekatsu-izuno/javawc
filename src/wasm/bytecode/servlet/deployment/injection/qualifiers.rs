//! Use annotation type and member values for dependency selection. Expand
//! defaults before comparing so explicit and implicit values bind identically.
use super::*;
use std::collections::BTreeMap;

const DEFAULT: &str = "Ljakarta/enterprise/inject/Default;";
const ANY: &str = "Ljakarta/enterprise/inject/Any;";
const VETOED: &str = "Ljakarta/enterprise/inject/Vetoed;";
const NONBINDING: &str = "Ljakarta/enterprise/util/Nonbinding;";
const NAMED: &str = "Ljakarta/inject/Named;";
const QUALIFIER: &str = "Ljakarta/inject/Qualifier;";

#[derive(Eq, PartialEq, Hash)]
pub(in crate::wasm::bytecode) struct Qualifiers(BTreeMap<String, Members>);
type Members = BTreeMap<String, Member>;

#[derive(Eq, PartialEq, Hash)]
enum Member {
    Integer(i32),
    Narrow(u8, i32),
    Long(i64),
    Float(u32),
    Double(u64),
    Boolean(bool),
    Text(Vec<u16>),
    Enum(String, String),
    Class(String),
    Array(Vec<Member>),
    Annotation(String, Members),
}

fn member<R: Read + Seek>(
    value: &AnnotationValue,
    linker: &mut Linker<R>,
    depth: usize,
) -> Result<Member> {
    use AnnotationValue as A;
    Ok(match value {
        A::Integer(n) => Member::Integer(*n),
        A::Narrow(tag, n) => Member::Narrow(*tag, *n),
        A::Long(n) => Member::Long(*n),
        A::Float(bits) => Member::Float(if f32::from_bits(*bits).is_nan() {
            f32::NAN.to_bits()
        } else {
            *bits
        }),
        A::Double(bits) => Member::Double(if f64::from_bits(*bits).is_nan() {
            f64::NAN.to_bits()
        } else {
            *bits
        }),
        A::Boolean(b) => Member::Boolean(*b),
        A::String(s) => Member::Text(s.clone()),
        A::Enum { descriptor, name } => Member::Enum(descriptor.clone(), name.clone()),
        A::Class(s) => Member::Class(s.clone()),
        A::Array(items) => Member::Array(
            items
                .iter()
                .map(|v| member(v, linker, depth))
                .collect::<Result<_>>()?,
        ),
        A::Annotation(a) => {
            Member::Annotation(a.descriptor.clone(), members(a, linker, depth + 1)?)
        }
    })
}

fn annotation_name(a: &RuntimeAnnotation) -> Result<&str> {
    a.descriptor
        .strip_prefix('L')
        .and_then(|s| s.strip_suffix(';'))
        .context("invalid injection annotation")
}

fn members<R: Read + Seek>(
    a: &RuntimeAnnotation,
    linker: &mut Linker<R>,
    depth: usize,
) -> Result<Members> {
    ensure!(depth < 64, "excessive qualifier annotation nesting");
    let mut values = Members::new();
    let mut ignored = Vec::new();
    if a.descriptor == NAMED {
        values.insert("value".into(), Member::Text(vec![]));
    } else {
        let class = linker.classes.load(annotation_name(a)?)?;
        if let Some(file) = linker.classes.file(class) {
            for method in &file.methods {
                if depth == 0
                    && file
                        .runtime_member_annotations(&method.name, &method.descriptor, false)?
                        .iter()
                        .any(|meta| meta.descriptor == NONBINDING)
                {
                    ignored.push(method.name.clone());
                    continue;
                }
                if !a.elements.contains_key(&method.name)
                    && let Some(default) = file.annotation_default(method)?
                {
                    values.insert(method.name.clone(), member(&default, linker, depth)?);
                }
            }
        }
    }
    for (name, value) in &a.elements {
        if !ignored.contains(name) {
            values.insert(name.clone(), member(value, linker, depth)?);
        }
    }
    Ok(values)
}

impl Qualifiers {
    pub(super) fn read<R: Read + Seek>(
        annotations: &[RuntimeAnnotation],
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let mut required = BTreeMap::new();
        for a in annotations {
            if a.descriptor == "Ljakarta/inject/Inject;" {
                continue;
            }
            if matches!(a.descriptor.as_str(), ANY | DEFAULT) {
                required.insert(a.descriptor.clone(), Members::new());
                continue;
            }
            if a.descriptor != NAMED {
                let name = annotation_name(a)?;
                if !linker
                    .classes
                    .classpath_annotations(name)?
                    .iter()
                    .any(|meta| meta.descriptor == QUALIFIER)
                {
                    continue;
                }
            }
            required.insert(a.descriptor.clone(), members(a, linker, 0)?);
        }
        Ok(Self(required))
    }

    // Unqualified observers accept every event, including qualified events.
    // @Default is implicit only for an unqualified injection point.
    pub(super) fn event_matches<'a>(
        &'a self,
        supplied: &'a Self,
    ) -> impl Iterator<Item = bool> + 'a {
        self.0
            .iter()
            .filter(|(key, _)| key.as_str() != ANY)
            .map(|(key, value)| {
                (key == DEFAULT && supplied.0.is_empty()) || supplied.0.get(key) == Some(value)
            })
    }

    pub(super) fn event_types(&self) -> impl Iterator<Item = &str> {
        self.0
            .iter()
            .filter(|(key, _)| key.as_str() != ANY)
            .map(|(key, _)| &key[1..key.len() - 1])
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn matches<R: Read + Seek>(
        &self,
        class: u32,
        linker: &mut Linker<R>,
    ) -> Result<bool> {
        let Some(file) = linker.classes.file(class) else {
            return Ok(false);
        };
        let annotations = file.runtime_annotations(|_| true)?;
        if !Self::included(class, &annotations, linker)? {
            return Ok(false);
        }
        self.accepts(&annotations, class, None, linker)
    }

    pub(super) fn included<R: Read + Seek>(
        class: u32,
        annotations: &[RuntimeAnnotation],
        linker: &mut Linker<R>,
    ) -> Result<bool> {
        if annotations.iter().any(|a| a.descriptor == VETOED) {
            return Ok(false);
        }
        let package_info = linker.classes.name(class).rsplit_once('/').map_or_else(
            || "package-info".to_owned(),
            |(package, _)| format!("{package}/package-info"),
        );
        if linker
            .classes
            .classpath_annotations(&package_info)?
            .iter()
            .any(|a| a.descriptor == VETOED)
        {
            return Ok(false);
        }

        Ok(true)
    }

    pub(super) fn accepts<R: Read + Seek>(
        &self,
        annotations: &[RuntimeAnnotation],
        class: u32,
        producer: Option<&MethodRef>,
        linker: &mut Linker<R>,
    ) -> Result<bool> {
        // Every bean has @Any. A bean with no other qualifiers besides
        // @Named and @Any also has @Default, unless already explicit.
        let mut provided = Self::read(annotations, linker)?;
        if let Some(named) = provided.0.get_mut(NAMED)
            && let Some(Member::Text(value)) = named.get_mut("value")
            && value.is_empty()
        {
            *value = metadata::default_name(linker.classes.name(class), producer)
                .encode_utf16()
                .collect();
        }
        let has_default = provided.0.contains_key(DEFAULT)
            || provided.0.keys().all(|d| matches!(d.as_str(), NAMED | ANY));
        if self.is_empty() {
            return Ok(has_default);
        }
        Ok(self
            .0
            .iter()
            .all(|(descriptor, expected)| match descriptor.as_str() {
                ANY => true,
                DEFAULT => has_default,
                _ => provided.0.get(descriptor) == Some(expected),
            }))
    }
}

pub(super) fn binding_members<R: Read + Seek>(
    a: &RuntimeAnnotation,
    l: &mut Linker<R>,
) -> Result<Vec<String>> {
    Ok(members(a, l, 0)?.into_keys().collect())
}

// Match runtime select() arguments against the producer or managed bean
// declaration, with the same binding rules used for event selection.
pub(super) fn predicate<R: Read + Seek>(
    class: u32,
    producer: Option<&MethodRef>,
    array: u32,
    attributes: &mut Vec<W<'static>>,
    l: &mut Linker<R>,
) -> Result<u32> {
    use crate::wasm::bytecode::{exceptions::PAYLOAD, lambda};
    let annotations = if let Some(member) = producer {
        let owner = l.classes.load(&member.class)?;
        l.classes
            .file(owner)
            .context("missing producer")?
            .runtime_member_annotations(
                &member.name,
                &member.descriptor,
                !member.descriptor.starts_with('('),
            )?
    } else {
        l.classes
            .file(class)
            .context("missing bean")?
            .runtime_annotations(|_| true)?
    };
    let supplied = Qualifiers::read(&annotations, l)?;
    let (name, stereotypes) =
        metadata::attributes(class, producer, &annotations, array, l, attributes)?;
    let mut qualifiers = annotations
        .iter()
        .filter(|a| supplied.0.contains_key(&a.descriptor))
        .cloned()
        .collect::<Vec<_>>();
    for descriptor in [ANY, DEFAULT] {
        if !supplied.0.contains_key(descriptor)
            && (descriptor == ANY || supplied.0.keys().all(|s| matches!(s.as_str(), NAMED | ANY)))
        {
            qualifiers.push(RuntimeAnnotation {
                descriptor: descriptor.into(),
                elements: Default::default(),
            });
        }
    }
    for qualifier in &mut qualifiers {
        if qualifier.descriptor == NAMED
            && let Some(value) = &name
        {
            qualifier
                .elements
                .insert("value".into(), AnnotationValue::String(value.clone()));
        }
        let ty = l.classes.load(annotation_name(qualifier)?)?;
        let mut instances = std::mem::take(&mut l.annotation_instances);
        let emitted = instances.emit_instance(ty, qualifier, l, attributes);
        l.annotation_instances = instances;
        emitted?;
    }
    attributes.push(W::ArrayNewFixed {
        array_type_index: array,
        array_size: qualifiers.len() as u32,
    });
    metadata::mirrors(stereotypes, array, l, attributes)?;
    let mut c = vec![W::LocalGet(0)];
    let any = l.classes.load("jakarta/enterprise/inject/Any")?;
    l.type_test(any, &mut c);
    if supplied.0.contains_key(DEFAULT)
        || supplied.0.keys().all(|s| matches!(s.as_str(), NAMED | ANY))
    {
        let default = l.classes.load("jakarta/enterprise/inject/Default")?;
        c.push(W::LocalGet(0));
        l.type_test(default, &mut c);
        c.push(W::I32Or);
    }
    for a in qualifiers {
        if matches!(a.descriptor.as_str(), ANY | DEFAULT) {
            continue;
        }
        let ty = l.classes.load(annotation_name(&a)?)?;
        event::binding_match(ty, &a, 0, 1, l, &mut c)?;
        c.push(W::I32Or);
    }
    c.push(W::End);
    lambda::qualifier_predicate(class, Body::new([PAYLOAD], c), l)
}

// Injection points have an implicit @Default only in the absence of qualifiers.
// In particular they do not inherit a bean's implicit @Any.
pub(super) fn point<R: Read + Seek>(
    annotations: &[RuntimeAnnotation],
    array: u32,
    l: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let supplied = Qualifiers::read(annotations, l)?;
    let default = RuntimeAnnotation {
        descriptor: DEFAULT.into(),
        elements: Default::default(),
    };
    let mut count = 0;
    for annotation in annotations
        .iter()
        .filter(|a| supplied.0.contains_key(&a.descriptor))
        .chain(supplied.is_empty().then_some(&default))
    {
        let ty = l.classes.load(annotation_name(annotation)?)?;
        let mut instances = std::mem::take(&mut l.annotation_instances);
        let emitted = instances.emit_instance(ty, annotation, l, code);
        l.annotation_instances = instances;
        emitted?;
        count += 1;
    }
    code.push(W::ArrayNewFixed {
        array_type_index: array,
        array_size: count,
    });
    Ok(())
}
