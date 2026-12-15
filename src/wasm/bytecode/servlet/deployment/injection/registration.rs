//! CDI build-compatible extension registration runs without creating instances.
use super::*;
use std::collections::HashSet;

pub(in crate::wasm::bytecode) struct RegistrationBean {
    pub declaring: String,
    pub access: u16,
    pub producer: Option<(String, String, u16)>,
    pub scope: String,
    pub normal: bool,
    pub name: Option<String>,
    pub alternative: bool,
    pub priority: Option<i32>,
}

pub(in crate::wasm::bytecode) fn registration_beans<R: Read + Seek>(
    linker: &mut Linker<R>,
    types: &[String],
) -> Result<Vec<RegistrationBean>> {
    let mut requested = HashSet::new();
    let mut seen = HashSet::new();
    let mut beans = Vec::new();
    for ty in types {
        let ty = linker.classes.load(ty)?;
        if !requested.insert(ty) {
            continue;
        }
        let request = Request {
            archive: -1,
            ty,
            qualifiers: Qualifiers::any(),
            arguments: Vec::new(),
        };
        for (rank, class, target) in selection::eligible(&request, linker)? {
            if !seen.insert((class, target.clone())) {
                continue;
            }
            beans.push(bean(linker, class, rank, target.as_ref())?);
        }
    }
    Ok(beans)
}

pub(super) fn bean<R: Read + Seek>(
    linker: &mut Linker<R>,
    class: u32,
    rank: selection::Rank,
    target: Option<&MethodRef>,
) -> Result<RegistrationBean> {
    let (owner, producer, scope) = if let Some(member) = target {
        let owner = linker.classes.load(&member.class)?;
        let (access, _) = producer::metadata(owner, member, linker)?;
        let info = (member.name.clone(), member.descriptor.clone(), access);
        (owner, Some(info), producer::scope(member, linker)?)
    } else {
        (class, None, bean_scope(class, linker)?)
    };
    let file = linker.classes.file(owner).context("missing bean class")?;
    let annotations = match target {
        Some(member) => linker.bean_discovery.member_annotations(
            owner,
            &file,
            &member.name,
            &member.descriptor,
        )?,
        None => linker.bean_discovery.annotations(owner, &file, |_| true)?,
    };
    let meta = selection::stereotypes(&annotations, linker)?;
    let name = metadata::name(linker.classes.name(class), target, &annotations, &meta)
        .map(|name| String::from_utf16(&name))
        .transpose()?;
    let priority = match rank {
        selection::Rank::Alternative(priority) => Some(priority),
        selection::Rank::Xml => None,
        selection::Rank::Ordinary => match selection::priority(&annotations)? {
            Some(value) => Some(value),
            None => selection::priority(&meta)?,
        },
    };
    Ok(RegistrationBean {
        declaring: linker.classes.name(owner).replace('/', "."),
        access: linker.classes.access(owner),
        producer,
        scope: scope.name().replace('/', "."),
        normal: !matches!(scope, BeanScope::Dependent | BeanScope::Singleton),
        name,
        alternative: rank != selection::Rank::Ordinary,
        priority,
    })
}
