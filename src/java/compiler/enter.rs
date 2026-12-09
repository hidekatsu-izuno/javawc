//! Source declarations and their names in a compilation task.

use std::collections::{HashMap, HashSet, hash_map::Entry};
use std::ops::Range;

use super::{
    JavaVersion, Keyword, Span,
    syntax::{
        CompilationUnit, Modifier, Name, Package, TypeDeclaration, TypeDeclarationKind,
        TypeParameter, UnitDeclaration,
        members::{Member, MemberKind},
    },
};
use crate::java::source_version::NameQuery;

/// A parsed source with a simple file name such as `Example.java`. A module
/// hint identifies a source on a module source path or in a patch module.
pub struct Source<'a> {
    pub file_name: &'a str,
    pub module: Option<&'a str>,
    pub tree: &'a CompilationUnit,
}

/// Identifies a type in the declarations of one compilation task.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TypeId(usize);

#[derive(Clone, Copy, Debug)]
pub enum TypeOrigin<'a> {
    Explicit(&'a TypeDeclaration),
    Implicit {
        name: &'a str,
        members: &'a [Member],
    },
}

#[derive(Debug)]
pub struct DeclaredType<'a> {
    pub source: usize,
    pub enclosing_type: Option<TypeId>,
    pub origin: TypeOrigin<'a>,
    pub span: Span,
    pub simple_name: String,
    /// The JVM binary name, with dots between package components.
    pub binary_name: String,
    pub canonical_name: String,
    pub(super) local: Option<LocalType<'a>>,
    nameable: bool,
}

impl DeclaredType<'_> {
    pub(super) fn is_anonymous(&self) -> bool {
        self.simple_name.is_empty()
    }

    pub(super) fn is_enum_constant_class(&self) -> bool {
        self.local.as_ref().is_some_and(|local| local.enum_constant)
    }

    pub(super) fn enum_has_constant_classes(&self) -> bool {
        matches!(self.origin, TypeOrigin::Explicit(tree) if tree.body.members.as_ref()
            .is_some_and(|body| body.constants.iter().any(|constant| constant.body.is_some())))
    }
}

#[derive(Debug)]
pub(super) struct LocalType<'a> {
    pub scope: Range<usize>,
    pub enclosing_member: Option<&'a Member>,
    pub static_context: bool,
    enum_constant: bool,
}

impl<'a> LocalType<'a> {
    pub fn type_parameters(&self) -> &'a [TypeParameter] {
        match self.enclosing_member.map(|member| &member.kind) {
            Some(MemberKind::Method(method)) => &method.type_parameters,
            Some(MemberKind::Constructor(constructor)) => &constructor.type_parameters,
            _ => &[],
        }
    }
}

#[derive(Debug, Default)]
pub struct EnteredSource {
    pub module: Option<String>,
    pub package: Option<String>,
    pub top_level_types: Vec<TypeId>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct Diagnostic {
    pub source: usize,
    pub span: Span,
    pub kind: DiagnosticKind,
}

#[derive(Debug, Eq, PartialEq)]
pub enum DiagnosticKind {
    PublicTypeFileName { expected: String },
    InvalidImplicitClassName { name: String },
    DuplicateType { previous: TypeId },
    EnclosingTypeName { enclosing: TypeId },
    DuplicateTypeParameter { previous: Span },
    InvalidLocalTypeModifier,
    PackageAnnotationsOutsidePackageInfo,
    DuplicatePackageInfo { previous: usize },
    PackageClashesWithType { ty: TypeId },
    TypeClashesWithPackage { package: String },
    ModuleDeclarationFileName,
    DuplicateModule { previous: usize },
    ModuleNameMismatch { declared: String, expected: String },
    MultipleModules,
    ModuleNotAssigned,
    UnnamedPackageInNamedModule,
}

impl DiagnosticKind {
    pub fn is_error(&self) -> bool {
        !matches!(self, Self::DuplicatePackageInfo { .. })
    }
}

#[derive(Debug, Default)]
struct Namespace {
    packages: HashSet<String>,
    package_info: HashMap<String, usize>,
    binary_types: HashMap<String, TypeId>,
    canonical_types: HashMap<String, TypeId>,
}

#[derive(Debug, Default)]
pub struct Declarations<'a> {
    release: JavaVersion,
    sources: Vec<EnteredSource>,
    types: Vec<DeclaredType<'a>>,
    local_types: HashMap<TypeId, Vec<TypeId>>,
    diagnostics: Vec<Diagnostic>,
    namespaces: HashMap<String, Namespace>,
    module_info: HashMap<String, usize>,
}

impl<'a> Declarations<'a> {
    pub(super) fn release(&self) -> JavaVersion {
        self.release
    }

    pub fn sources(&self) -> &[EnteredSource] {
        &self.sources
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    pub fn types(&self) -> &[DeclaredType<'a>] {
        &self.types
    }

    pub(super) fn type_ids(&self) -> impl Iterator<Item = TypeId> + use<> {
        (0..self.types.len()).map(TypeId)
    }

    pub(super) fn nest_order(&self) -> impl Iterator<Item = TypeId> + use<> {
        let mut groups = vec![Vec::new(); self.types.len()];
        let mut roots = Vec::with_capacity(self.types.len());
        for id in self.type_ids() {
            let root = self
                .ty(id)
                .enclosing_type
                .map_or(id.0, |owner| roots[owner.0]);
            roots.push(root);
            groups[root].push(id);
        }
        groups.into_iter().flatten()
    }

    pub(super) fn local_types(&self, owner: TypeId) -> &[TypeId] {
        self.local_types.get(&owner).map_or(&[], Vec::as_slice)
    }

    pub(super) fn local_type_at(
        &self,
        owner: TypeId,
        name: &str,
        position: usize,
    ) -> Option<TypeId> {
        self.local_types(owner).iter().rev().copied().find(|&id| {
            let ty = self.ty(id);
            ty.simple_name == name
                && ty
                    .local
                    .as_ref()
                    .is_some_and(|local| local.scope.contains(&position))
        })
    }

    pub fn ty(&self, id: TypeId) -> &DeclaredType<'a> {
        &self.types[id.0]
    }

    pub fn binary_type(&self, module: Option<&str>, name: &str) -> Option<TypeId> {
        self.namespace(module)?.binary_types.get(name).copied()
    }

    /// Lookup for source-level resolution. An implicitly declared class is
    /// available by binary name, but is hidden from this lookup.
    pub fn canonical_type(&self, module: Option<&str>, name: &str) -> Option<TypeId> {
        self.namespace(module)?.canonical_types.get(name).copied()
    }

    pub fn member_type(&self, owner: TypeId, name: &str) -> Option<TypeId> {
        let owner_type = self.ty(owner);
        let module = self.sources[owner_type.source].module.as_deref();
        let member = self.binary_type(module, &format!("{}${name}", owner_type.binary_name))?;
        (self.ty(member).enclosing_type == Some(owner)).then_some(member)
    }

    pub fn has_package(&self, module: Option<&str>, name: &str) -> bool {
        self.namespace(module)
            .is_some_and(|namespace| namespace.packages.contains(name))
    }

    pub fn package_info(&self, module: Option<&str>, name: &str) -> Option<usize> {
        self.namespace(module)?.package_info.get(name).copied()
    }

    pub fn module_info(&self, module: &str) -> Option<usize> {
        self.module_info.get(module).copied()
    }

    fn namespace(&self, module: Option<&str>) -> Option<&Namespace> {
        self.namespaces.get(module.unwrap_or_default())
    }

    fn report(&mut self, source: usize, span: Span, kind: DiagnosticKind) {
        self.diagnostics.push(Diagnostic { source, span, kind });
    }
}

/// Enter fully parsed sources before resolving imports, supertypes and members.
pub fn enter<'a>(sources: &[Source<'a>], release: JavaVersion) -> Declarations<'a> {
    let mut declarations = Declarations {
        release,
        sources: sources.iter().map(|_| EnteredSource::default()).collect(),
        ..Declarations::default()
    };
    let multi_module = sources.iter().any(|source| source.module.is_some());
    for (index, source) in sources.iter().enumerate() {
        let UnitDeclaration::Modular(module) = &source.tree.declaration else {
            continue;
        };
        let name = qualified_name(&module.name);
        declarations.sources[index].module = Some(name.clone());
        if source.file_name != "module-info.java" {
            declarations.report(
                index,
                module.span,
                DiagnosticKind::ModuleDeclarationFileName,
            );
            continue;
        }
        if let Some(expected) = source.module.filter(|&expected| expected != name) {
            declarations.report(
                index,
                name_span(&module.name),
                DiagnosticKind::ModuleNameMismatch {
                    declared: name.clone(),
                    expected: expected.into(),
                },
            );
        }
        let another_module = !declarations.module_info.is_empty();
        match declarations.module_info.entry(name) {
            Entry::Occupied(entry) => {
                let previous = *entry.get();
                declarations.report(
                    index,
                    module.span,
                    DiagnosticKind::DuplicateModule { previous },
                );
            }
            Entry::Vacant(entry) => {
                entry.insert(index);
                if another_module && !multi_module {
                    declarations.report(index, module.span, DiagnosticKind::MultipleModules);
                }
            }
        }
    }
    let inferred_module = declarations
        .module_info
        .keys()
        .next()
        .cloned()
        .filter(|_| declarations.module_info.len() == 1);
    for (index, source) in sources.iter().enumerate() {
        if matches!(source.tree.declaration, UnitDeclaration::Modular(_)) {
            continue;
        }
        let module = source.module.or(inferred_module.as_deref());
        if module.is_none() && multi_module {
            declarations.report(index, source.tree.span, DiagnosticKind::ModuleNotAssigned);
            continue;
        }
        declarations.sources[index].module = module.map(str::to_owned);
        declarations.enter_source(index, source, module.unwrap_or_default(), release);
    }
    declarations.enter_local_types();
    declarations.check_package_clashes(sources);
    declarations
        .diagnostics
        .sort_by_key(|d| (d.source, d.span.start));
    declarations
}

impl<'a> Declarations<'a> {
    fn enter_source(
        &mut self,
        index: usize,
        source: &Source<'a>,
        module: &str,
        release: JavaVersion,
    ) {
        match &source.tree.declaration {
            UnitDeclaration::Ordinary { package, types } => {
                self.enter_package(index, source, package.as_ref(), module);
                for ty in types {
                    if ty
                        .modifiers
                        .iter()
                        .any(|modifier| matches!(modifier, Modifier::Keyword(Keyword::Public, _)))
                    {
                        let expected = format!("{}.java", ty.name.text);
                        if source.file_name != expected {
                            self.report(
                                index,
                                ty.keyword_span,
                                DiagnosticKind::PublicTypeFileName { expected },
                            );
                        }
                    }
                    self.enter_type(index, module, None, TypeOrigin::Explicit(ty), None);
                }
            }
            UnitDeclaration::Compact { members } => {
                self.enter_package(index, source, None, module);
                let name = source
                    .file_name
                    .strip_suffix(".java")
                    .unwrap_or(source.file_name);
                let units: Vec<_> = name.encode_utf16().collect();
                let release = i32::from(release.release());
                if NameQuery::Identifier.check(&units, release, release) != Some(true)
                    || NameQuery::Keyword.check(&units, release, release) == Some(true)
                {
                    self.report(
                        index,
                        implicit_class_span(members),
                        DiagnosticKind::InvalidImplicitClassName { name: name.into() },
                    );
                    return;
                }
                self.enter_type(
                    index,
                    module,
                    None,
                    TypeOrigin::Implicit { name, members },
                    None,
                );
            }
            UnitDeclaration::Modular(_) => unreachable!("module declarations were entered first"),
        }
    }

    fn enter_package(
        &mut self,
        index: usize,
        source: &Source<'a>,
        package: Option<&Package>,
        module: &str,
    ) {
        let is_package_info = source.file_name == "package-info.java";
        let name = if let Some(package) = package {
            if let Some(annotation) = package.annotations.first().filter(|_| !is_package_info) {
                self.report(
                    index,
                    annotation.span,
                    DiagnosticKind::PackageAnnotationsOutsidePackageInfo,
                );
            }
            let name = qualified_name(&package.name);
            self.sources[index].package = Some(name.clone());
            name
        } else {
            if !module.is_empty() {
                self.report(
                    index,
                    source.tree.span,
                    DiagnosticKind::UnnamedPackageInNamedModule,
                );
            }
            String::new()
        };

        let namespace = self.namespaces.entry(module.into()).or_default();
        for prefix in package_prefixes(&name) {
            namespace.packages.insert(prefix.into());
        }
        if is_package_info
            && let Some(previous) = namespace.package_info.insert(name.clone(), index)
        {
            let span = package.map_or(source.tree.span, |package| name_span(&package.name));
            self.report(
                index,
                span,
                DiagnosticKind::DuplicatePackageInfo { previous },
            );
        }
    }

    fn enter_type(
        &mut self,
        source: usize,
        module: &str,
        enclosing_type: Option<TypeId>,
        origin: TypeOrigin<'a>,
        local: Option<(LocalType<'a>, usize)>,
    ) {
        let (name, span, members) = match origin {
            TypeOrigin::Explicit(ty) => (
                ty.name.text.as_str(),
                ty.keyword_span,
                ty.body
                    .members
                    .as_ref()
                    .map_or(&[][..], |members| members.declarations.as_slice()),
            ),
            TypeOrigin::Implicit { name, members } => (name, implicit_class_span(members), members),
        };
        let (binary_name, canonical_name, nameable) = if let Some(owner) = enclosing_type {
            let owner = self.ty(owner);
            if let Some((_, ordinal)) = &local {
                let binary = format!("{}${ordinal}{name}", owner.binary_name);
                (binary.clone(), binary, false)
            } else {
                (
                    format!("{}${name}", owner.binary_name),
                    format!("{}.{name}", owner.canonical_name),
                    owner.nameable,
                )
            }
        } else {
            let qualified = match &self.sources[source].package {
                Some(package) => format!("{package}.{name}"),
                None => name.to_owned(),
            };
            (
                qualified.clone(),
                qualified,
                matches!(origin, TypeOrigin::Explicit(_)),
            )
        };

        if let Some(previous) = self.binary_type(Some(module), &binary_name) {
            self.report(source, span, DiagnosticKind::DuplicateType { previous });
            return;
        }
        let mut ancestor = enclosing_type;
        while let Some(id) = ancestor.filter(|_| !name.is_empty()) {
            let enclosing = self.ty(id);
            if enclosing.simple_name == name && matches!(enclosing.origin, TypeOrigin::Explicit(_))
            {
                self.report(
                    source,
                    span,
                    DiagnosticKind::EnclosingTypeName { enclosing: id },
                );
                break;
            }
            ancestor = enclosing.enclosing_type;
        }

        let id = TypeId(self.types.len());
        let namespace = self
            .namespaces
            .get_mut(module)
            .expect("source package registered");
        namespace.binary_types.insert(binary_name.clone(), id);
        if nameable {
            namespace
                .canonical_types
                .entry(canonical_name.clone())
                .or_insert(id);
        }
        if local.is_some() {
            self.local_types
                .entry(enclosing_type.expect("local type in a class"))
                .or_default()
                .push(id);
        }
        self.types.push(DeclaredType {
            source,
            enclosing_type,
            origin,
            span,
            simple_name: name.into(),
            binary_name,
            canonical_name,
            local: local.map(|(local, _)| local),
            nameable,
        });
        if enclosing_type.is_none() {
            self.sources[source].top_level_types.push(id);
        }

        if let TypeOrigin::Explicit(ty) = origin {
            let mut parameters = HashMap::<&str, Span>::new();
            for parameter in &ty.parameters {
                match parameters.entry(&parameter.name.text) {
                    Entry::Occupied(entry) => self.report(
                        source,
                        parameter.name.span,
                        DiagnosticKind::DuplicateTypeParameter {
                            previous: *entry.get(),
                        },
                    ),
                    Entry::Vacant(entry) => {
                        entry.insert(parameter.name.span);
                    }
                }
            }
        }
        for member in members {
            if let MemberKind::NestedType(ty) = &member.kind {
                self.enter_type(source, module, Some(id), TypeOrigin::Explicit(ty), None);
            }
        }
    }

    fn enter_local_types(&mut self) {
        let mut index = 0;
        while index < self.types.len() {
            let owner = TypeId(index);
            index += 1;
            let declaration = self.ty(owner);
            let (members, interface) = match declaration.origin {
                TypeOrigin::Explicit(ty) => (
                    ty.body
                        .members
                        .as_ref()
                        .map_or(&[][..], |body| body.declarations.as_slice()),
                    matches!(
                        ty.kind,
                        TypeDeclarationKind::Interface { .. }
                            | TypeDeclarationKind::AnnotationInterface
                    ),
                ),
                TypeOrigin::Implicit { members, .. } => (members, false),
            };
            let mut ordinal = HashMap::<&str, usize>::new();
            if let TypeOrigin::Explicit(tree) = declaration.origin
                && let Some(body) = &tree.body.members
            {
                for constant in &body.constants {
                    let arguments = constant
                        .arguments
                        .iter()
                        .flatten()
                        .flat_map(|argument| argument.local_types())
                        .map(|(ty, end)| (ty, end, false));
                    for (ty, end, enum_constant) in
                        arguments.chain(constant.body.as_deref().map(|ty| (ty, ty.span.end, true)))
                    {
                        self.enter_body_type(
                            owner,
                            ty,
                            LocalType {
                                scope: ty.span.start..end,
                                enclosing_member: None,
                                static_context: true,
                                enum_constant,
                            },
                            &mut ordinal,
                        );
                    }
                }
            }
            for member in members {
                let is_static = member
                    .modifiers
                    .iter()
                    .any(|modifier| matches!(modifier, Modifier::Keyword(Keyword::Static, _)));
                let (types, enclosing_member, static_context) = match &member.kind {
                    MemberKind::Method(method) => (
                        method
                            .body
                            .as_ref()
                            .map_or_else(Vec::new, |body| body.local_types()),
                        Some(member),
                        is_static,
                    ),
                    MemberKind::Constructor(constructor) => {
                        (constructor.body.local_types(), Some(member), false)
                    }
                    MemberKind::Initializer { is_static, body } => {
                        (body.local_types(), None, *is_static)
                    }
                    MemberKind::Field(field) => (
                        field
                            .declarators
                            .iter()
                            .filter_map(|field| field.initializer.as_ref())
                            .flat_map(|initializer| initializer.local_types())
                            .collect(),
                        None,
                        is_static || interface,
                    ),
                    _ => continue,
                };
                for (ty, end) in types {
                    self.enter_body_type(
                        owner,
                        ty,
                        LocalType {
                            scope: ty.span.start..end,
                            enclosing_member,
                            static_context,
                            enum_constant: false,
                        },
                        &mut ordinal,
                    );
                }
            }
        }
    }

    fn enter_body_type(
        &mut self,
        owner: TypeId,
        ty: &'a TypeDeclaration,
        local: LocalType<'a>,
        ordinal: &mut HashMap<&'a str, usize>,
    ) {
        let declaration = self.ty(owner);
        let source = declaration.source;
        let module = self.sources[source].module.clone().unwrap_or_default();
        let binary = declaration.binary_name.clone();
        if !ty.name.text.is_empty()
            && let Some(previous) = self.local_type_at(owner, &ty.name.text, ty.span.start)
        {
            self.report(
                source,
                ty.name.span,
                DiagnosticKind::DuplicateType { previous },
            );
            return;
        }
        if ty.modifiers.iter().any(|modifier| {
            matches!(
                modifier,
                Modifier::Keyword(
                    Keyword::Public | Keyword::Protected | Keyword::Private | Keyword::Static,
                    _
                ) | Modifier::Sealed(_)
                    | Modifier::NonSealed(_)
            )
        }) {
            self.report(
                source,
                ty.keyword_span,
                DiagnosticKind::InvalidLocalTypeModifier,
            );
        }
        let count = ordinal.entry(&ty.name.text).or_default();
        loop {
            *count += 1;
            let name = format!("{binary}${count}{}", ty.name.text);
            if self.binary_type(Some(&module), &name).is_none() {
                break;
            }
        }
        self.enter_type(
            source,
            &module,
            Some(owner),
            TypeOrigin::Explicit(ty),
            Some((local, *count)),
        );
    }

    fn check_package_clashes(&mut self, sources: &[Source<'a>]) {
        for (index, source) in sources.iter().enumerate() {
            let UnitDeclaration::Ordinary {
                package: Some(package),
                ..
            } = &source.tree.declaration
            else {
                continue;
            };
            let entered = &self.sources[index];
            let module = entered.module.as_deref();
            let Some(package_name) = &entered.package else {
                continue;
            };
            let mut diagnostics = Vec::new();
            for prefix in package_prefixes(package_name).filter(|prefix| prefix.contains('.')) {
                if let Some(ty) = self
                    .canonical_type(module, prefix)
                    .filter(|&ty| self.ty(ty).enclosing_type.is_none())
                {
                    diagnostics.push(Diagnostic {
                        source: index,
                        span: package.span,
                        kind: DiagnosticKind::PackageClashesWithType { ty },
                    });
                }
            }
            for &ty in &entered.top_level_types {
                let ty = self.ty(ty);
                if self.has_package(module, &ty.binary_name) {
                    diagnostics.push(Diagnostic {
                        source: index,
                        span: ty.span,
                        kind: DiagnosticKind::TypeClashesWithPackage {
                            package: ty.binary_name.clone(),
                        },
                    });
                }
            }
            self.diagnostics.extend(diagnostics);
        }
    }
}

pub(super) fn qualified_name(name: &[Name]) -> String {
    name.iter()
        .map(|part| part.text.as_str())
        .collect::<Vec<_>>()
        .join(".")
}

fn name_span(name: &[Name]) -> Span {
    Span {
        start: name.first().unwrap().span.start,
        end: name.last().unwrap().span.end,
    }
}

pub(super) fn package_prefixes(name: &str) -> impl Iterator<Item = &str> {
    name.match_indices('.')
        .map(|(index, _)| &name[..index])
        .chain(std::iter::once(name))
}

fn implicit_class_span(members: &[Member]) -> Span {
    members
        .iter()
        .find(|member| !matches!(member.kind, MemberKind::Empty))
        .expect("compact source member")
        .span
}

#[cfg(test)]
mod tests;
