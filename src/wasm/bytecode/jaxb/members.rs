//! Pair JavaBeans accessors by JVM descriptor before deciding which XML
//! annotations apply. Preserve virtual dispatch for inherited properties.
use super::*;
use crate::java::classfile::{ClassFile, Method, RuntimeAnnotation, TRANSIENT};
use std::collections::BTreeMap;

pub(super) enum Access {
    Field(u32),
    Methods {
        owner: u32,
        get: MethodRef,
        set: Option<MethodRef>,
    },
}

impl Access {
    pub(super) fn get<R: Read + Seek>(
        &self,
        id: u32,
        local: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        match self {
            Self::Field(index) => field(id, *index, local, c),
            Self::Methods { owner, get, .. } => c.extend([
                W::LocalGet(local),
                W::Call(l.virtual_call(*owner, get, false)?.0),
            ]),
        }
        Ok(())
    }
    pub(super) fn put<R: Read + Seek>(
        &self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        match self {
            Self::Field(index) => c.push(set(id, *index)),
            Self::Methods {
                owner,
                set: Some(method),
                ..
            } => c.push(W::Call(l.virtual_call(*owner, method, false)?.0)),
            Self::Methods { set: None, .. } => {
                let reader = l.classes.load_builtin(J(ReaderImpl));
                binding::fail(reader, UnmarshalException, "Read-only JAXB property", l, c)?;
            }
        }
        Ok(())
    }
}

pub(super) struct Member {
    pub access: Access,
    pub name: String,
    pub descriptor: String,
    pub signature: Option<String>,
    pub annotations: Vec<RuntimeAnnotation>,
    pub implicit: bool,
}

fn reference(file: &ClassFile, m: &Method) -> MethodRef {
    MethodRef {
        class: file.name.clone(),
        name: m.name.clone(),
        descriptor: m.descriptor.clone(),
    }
}

pub(super) fn collect<R: Read + Seek>(
    file: &ClassFile,
    owner: u32,
    mode: &str,
    l: &mut Linker<R>,
) -> Result<Vec<Member>> {
    let mut result = vec![];
    for (pos, f) in file
        .fields
        .iter()
        .filter(|f| f.access & STATIC == 0)
        .enumerate()
    {
        if f.access & (SYNTHETIC | TRANSIENT) != 0 {
            continue;
        }
        result.push(Member {
            name: f.name.clone(),
            descriptor: f.descriptor.clone(),
            signature: f.signature.clone(),
            implicit: mode == "FIELD" || mode == "PUBLIC_MEMBER" && f.access & PUBLIC != 0,
            annotations: file.runtime_member_annotations(&f.name, &f.descriptor, true)?,
            access: Access::Field(l.classes.field_index(owner, pos)),
        });
    }
    let mut getters = BTreeMap::new();
    let mut setters = BTreeMap::new();
    for m in file
        .methods
        .iter()
        .filter(|m| m.access & (STATIC | SYNTHETIC | BRIDGE) == 0)
    {
        if let Some(result) = m.descriptor.strip_prefix("()").filter(|r| *r != "V") {
            let boolean = result == "Z" && m.name.starts_with("is");
            let Some(suffix) = m
                .name
                .strip_prefix(if boolean { "is" } else { "get" })
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            if boolean || !getters.contains_key(suffix) {
                getters.insert(suffix, (m, result));
            }
        } else if let Some(suffix) = m.name.strip_prefix("set") {
            setters.insert((suffix, m.descriptor.as_str()), m);
        }
    }
    for (suffix, (getter, descriptor)) in getters {
        let setter_desc = format!("({descriptor})V");
        let setter = setters.get(&(suffix, setter_desc.as_str())).copied();
        let mut annotations =
            file.runtime_member_annotations(&getter.name, &getter.descriptor, false)?;
        if let Some(method) = setter {
            annotations.extend(file.runtime_member_annotations(
                &method.name,
                &method.descriptor,
                false,
            )?);
        }
        let signature = getter
            .signature
            .as_deref()
            .and_then(|s| s.strip_prefix("()"));
        let live_list = super::binding::item_type(signature).is_some();
        let implicit = (setter.is_some() || live_list)
            && (mode == "PROPERTY"
                || mode == "PUBLIC_MEMBER"
                    && getter.access & PUBLIC != 0
                    && setter.is_none_or(|s| s.access & PUBLIC != 0));
        if !implicit && annotations.is_empty() {
            continue;
        }
        result.push(Member {
            access: Access::Methods {
                owner,
                get: reference(file, getter),
                set: setter.map(|s| reference(file, s)),
            },
            name: super::binding::root_name(suffix),
            descriptor: descriptor.to_owned(),
            signature: signature.map(str::to_owned),
            annotations,
            implicit,
        });
    }
    Ok(result)
}
