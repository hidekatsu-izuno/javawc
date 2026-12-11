mod annotated;
mod dispatch;
mod metadata;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io::{Read, Seek},
    rc::Rc,
};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W};

use crate::java::classfile::{
    ClassNesting, MANDATED, MethodRef, SYNTHETIC,
    signatures::{self, Argument, MethodSignature, Type, TypeParameter},
};
use crate::wasm::{
    bytecode::{
        Body, Value,
        boxing::Primitive,
        classes::OBJECT,
        concat::word,
        exceptions::{self, Builtin, TAG},
        link::{Linker, NULL_REF},
    },
    dynamic_class::CLASS_ID_BASE,
};

use super::super::{Kind, Layout, Member, Registry, Type as Erased, method_object};
use super::{Annotated, CLASS_ARRAY, Query, TYPE_ARRAY, VARIABLE_ARRAY, types::Class as Generic};
use metadata::Metadata;

type Code = Vec<W<'static>>;
type Linked<T> = std::result::Result<T, Failure>;

// Large, single-function metadata tables make the native compiler run
// liveness analysis and register allocation over all rows at once.
const MAX_PAGE_OPERATORS: usize = 4096;

#[derive(Clone, Debug)]
enum Failure {
    Format,
    Missing(String),
    Malformed,
    Parameters(Vec<u16>),
    Annotation(String),
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Scope {
    class: u32,
    executable: Option<(u32, Kind)>,
}

impl Scope {
    fn class(class: u32) -> Self {
        Self {
            class,
            executable: None,
        }
    }

    fn member(id: u32, member: &Member) -> Self {
        Self {
            class: member.owner,
            executable: (member.kind != Kind::Field).then_some((id, member.kind)),
        }
    }
}

#[derive(Clone, Copy)]
enum TypeScope {
    Lexical(Scope),
    Receiver,
}

impl From<Scope> for TypeScope {
    fn from(scope: Scope) -> Self {
        Self::Lexical(scope)
    }
}

impl TypeScope {
    fn arguments_of(self, class: u32) -> Self {
        match self {
            Self::Receiver => Self::Lexical(Scope::class(class)),
            Self::Lexical(_) => self,
        }
    }
}

struct Node {
    name: String,
    code: Code,
}

struct Variable {
    scope: Scope,
    parameter: TypeParameter,
}

struct Table {
    classes: BTreeSet<u32>,
    scanned: usize,
    rows: BTreeMap<(u32, u32), Code>,
    fallback: Code,
    pages: Vec<(u32, u32)>,
}

impl Table {
    fn row(&mut self, id: u32, index: u32, value: Code) {
        // Linked IDs never take the runtime-defined-class failure in the fallback.
        let fallback = id < CLASS_ID_BASE as u32
            && match (value.as_slice(), self.fallback.last()) {
                ([W::RefNull(value)], Some(W::RefNull(default))) => value == default,
                (
                    [
                        W::ArrayNewFixed {
                            array_type_index: value,
                            array_size: 0,
                        },
                    ],
                    Some(W::ArrayNewFixed {
                        array_type_index: default,
                        array_size: 0,
                    }),
                ) => value == default,
                _ => false,
            };
        if !fallback {
            self.rows.insert((id, index), value);
        }
    }

    fn page_ranges(&self) -> Vec<(u32, u32)> {
        let Some((&(mut first, _), _)) = self.rows.first_key_value() else {
            return Vec::new();
        };
        let mut pages = Vec::new();
        let mut last = first;
        let mut operators = 0;
        for (&(id, _), value) in &self.rows {
            let size = value.len() + 12;
            if id != last && operators + size > MAX_PAGE_OPERATORS {
                pages.push((first, last));
                first = id;
                operators = 0;
            }
            operators += size;
            last = id;
        }
        pages.push((first, last));
        pages
    }

    fn emit_rows<'a>(
        &self,
        query: Query,
        rows: impl Iterator<Item = (&'a (u32, u32), &'a Code)> + Clone,
    ) -> Body {
        if !query.indexed()
            && let Some(mut code) = dispatch::dense(rows.clone())
        {
            code.extend(self.fallback.iter().cloned());
            code.push(W::End);
            return Body::new([], code);
        }
        let mut code = Vec::new();
        for (&(id, index), value) in rows {
            code.extend([W::LocalGet(0), W::I32Const(id as i32), W::I32Eq]);
            if query.indexed() {
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(index as i32),
                    W::I32Eq,
                    W::I32And,
                ]);
            }
            code.push(W::If(BlockType::Empty));
            code.extend(value.iter().cloned());
            code.extend([W::Return, W::End]);
        }
        code.extend(self.fallback.iter().cloned());
        code.push(W::End);
        Body::new([], code)
    }
}

#[derive(Default)]
pub(in crate::wasm::bytecode) struct Plan {
    queries: BTreeMap<Query, Table>,
    variables: Vec<Variable>,
    variable_ids: HashMap<(Scope, String), u32>,
    method_parameters: BTreeMap<u32, Vec<TypeParameter>>,
    lexical_classes: BTreeSet<u32>,
    enclosing_executables: HashMap<MethodRef, Option<(u32, Kind)>>,
    reflect_enclosures: bool,
    metadata: Metadata,
}

impl Plan {
    pub(in crate::wasm::bytecode) fn enable_enclosure(&mut self) {
        self.reflect_enclosures = true;
    }

    pub(in crate::wasm::bytecode) fn enclosing_member(
        &self,
        reference: &MethodRef,
    ) -> Option<(u32, Kind)> {
        self.enclosing_executables.get(reference).copied().flatten()
    }

    pub(in crate::wasm::bytecode) fn prepare_scopes<R: Read + Seek>(
        &mut self,
        registry: &mut Registry,
        linker: &mut Linker<R>,
    ) -> Result<()> {
        if self.queries.is_empty() && !self.reflect_enclosures {
            return Ok(());
        }
        let mut pending: Vec<_> = linker.reflected_classes().into_iter().collect();
        while let Some(class) = pending.pop() {
            if !self.lexical_classes.insert(class) {
                continue;
            }
            let Some(file) = linker.classes.file(class) else {
                continue;
            };
            if let Some(enclosing) = &file.enclosing_method {
                let Ok(owner) = linker.classes.load(&enclosing.class) else {
                    continue;
                };
                if let Some((name, descriptor)) = &enclosing.method
                    && name != "<clinit>"
                {
                    if registry.layout.is_none() {
                        registry.layout = Some(Layout::new(linker)?);
                    }
                    let kind = if name == "<init>" {
                        Kind::Constructor
                    } else {
                        Kind::Method
                    };
                    linker.class_mirror(owner);
                    registry.query(kind, Some(BTreeSet::from([owner])), Some(name.clone()));
                    self.enclosing_executables
                        .entry(MethodRef {
                            class: enclosing.class.clone(),
                            name: name.clone(),
                            descriptor: descriptor.clone(),
                        })
                        .or_default();
                }
                pending.push(owner);
            } else if let ClassNesting::Member { owner, .. } = &file.nesting
                && let Ok(owner) = linker.classes.load(owner)
            {
                pending.push(owner);
            }
        }
        Ok(())
    }

    pub(in crate::wasm::bytecode) fn enable<R: Read + Seek>(
        &mut self,
        query: Query,
        result: Value,
        linker: &mut Linker<R>,
    ) -> Result<()> {
        let erased = if matches!(
            query,
            Query::Interfaces | Query::Formals | Query::Exceptions
        ) {
            Some(linker.classes.load(CLASS_ARRAY)?)
        } else {
            None
        };
        self.queries.entry(query).or_insert_with(|| {
            let mut fallback = Vec::new();
            // Runtime-defined classes currently expose only static methods.
            if !matches!(
                query,
                Query::Bounds
                    | Query::VariableAnnotations
                    | Query::Annotated(Annotated::Bounds | Annotated::Receiver)
            ) {
                fallback.push(W::LocalGet(0));
                if matches!(
                    query,
                    Query::Superclass
                        | Query::Interfaces
                        | Query::RawInterfaces
                        | Query::ClassVariables
                        | Query::Component
                        | Query::Annotated(
                            Annotated::Superclass | Annotated::Interfaces | Annotated::Component
                        )
                ) {
                    fallback.extend([
                        W::I32Const(CLASS_ID_BASE),
                        W::I32GeS,
                        W::LocalGet(0),
                        W::I32Const(i32::MAX),
                        W::I32Ne,
                        W::I32And,
                    ]);
                } else {
                    fallback.extend([W::I32Const(0), W::I32LtS]);
                }
                fallback.push(W::If(BlockType::Empty));
                fallback.extend(exceptions::throw_new(
                    linker.exception(Builtin::UnsupportedOperationException),
                ));
                fallback.push(W::End);
            }
            if matches!(
                query,
                Query::Interfaces
                    | Query::RawInterfaces
                    | Query::ClassVariables
                    | Query::Formals
                    | Query::Exceptions
                    | Query::RawExceptions
                    | Query::MemberVariables
                    | Query::Bounds
                    | Query::VariableAnnotations
            ) || matches!(query, Query::Annotated(query) if query.array())
            {
                let Value::Ref(array) = result else {
                    unreachable!("generic array result")
                };
                fallback.push(W::ArrayNewFixed {
                    array_type_index: erased.unwrap_or(array),
                    array_size: 0,
                });
            } else {
                fallback.push(W::RefNull(NULL_REF));
            }
            Table {
                classes: BTreeSet::new(),
                scanned: 0,
                rows: BTreeMap::new(),
                fallback,
                pages: Vec::new(),
            }
        });
        Ok(())
    }

    pub(in crate::wasm::bytecode) fn scan<R: Read + Seek>(
        &mut self,
        members: &[Member],
        linker: &mut Linker<R>,
    ) -> Result<()> {
        if !self.enclosing_executables.is_empty() {
            for (id, member) in members.iter().enumerate() {
                if member.kind != Kind::Field
                    && let Some(entry) = self.enclosing_executables.get_mut(&member.reference)
                {
                    *entry = Some((id as u32, member.kind));
                }
            }
        }
        if self.queries.is_empty() {
            return Ok(());
        }
        let mut queries = std::mem::take(&mut self.queries);
        for (&query, table) in &mut queries {
            match query {
                Query::Bounds
                | Query::Annotated(Annotated::Bounds)
                | Query::VariableAnnotations => {}
                Query::Annotated(query) => self.scan_annotated(query, table, members, linker),
                Query::Superclass
                | Query::Interfaces
                | Query::RawInterfaces
                | Query::ClassVariables
                | Query::Component => {
                    for owner in linker.reflected_classes() {
                        if !table.classes.insert(owner) {
                            continue;
                        }
                        if query == Query::Component {
                            for (index, component) in
                                self.components(owner, linker).into_iter().enumerate()
                            {
                                table.row(owner, index as u32, finish(component, linker));
                            }
                        } else {
                            let value = self.class_query(query, owner, linker);
                            table.row(owner, 0, finish(value, linker));
                        }
                    }
                }
                _ => {
                    for (id, member) in members.iter().enumerate().skip(table.scanned) {
                        let id = id as u32;
                        if (query == Query::FieldType) != (member.kind == Kind::Field) {
                            continue;
                        }
                        if query == Query::Parameter {
                            for (index, value) in
                                self.parameters(id, member, linker).into_iter().enumerate()
                            {
                                table.row(id, index as u32, finish(value, linker));
                            }
                        } else {
                            let value = self.member_query(query, id, member, linker);
                            table.row(id, 0, finish(value, linker));
                        }
                    }
                    table.scanned = members.len();
                }
            }
        }
        // Reifying a bound can expose another type variable. Settle both views
        // of the bounds before making annotation rows for their declarations.
        loop {
            let variables = self.variables.len();
            if let Some(table) = queries.get_mut(&Query::Bounds) {
                while table.scanned < self.variables.len() {
                    let id = table.scanned;
                    let variable = &self.variables[id];
                    let scope = variable.scope;
                    let bounds = variable.parameter.bounds.clone();
                    let value = self.bounds(&bounds, scope, linker);
                    table.row(id as u32, 0, finish(value, linker));
                    table.scanned += 1;
                }
            }
            if let Some(table) = queries.get_mut(&Query::Annotated(Annotated::Bounds)) {
                self.scan_annotated(Annotated::Bounds, table, members, linker);
            }
            if variables == self.variables.len() {
                break;
            }
        }
        if let Some(table) = queries.get_mut(&Query::VariableAnnotations) {
            self.scan_variable_annotations(table, members, linker);
        }
        self.queries = queries;
        self.metadata = Metadata::default();
        Ok(())
    }

    pub(in crate::wasm::bytecode) fn finalize_pages(
        &mut self,
        mut register: impl FnMut(Query, u32, Body) -> u32,
    ) {
        for (&query, table) in &mut self.queries {
            let ranges = table.page_ranges();
            if ranges.len() <= 1 {
                continue;
            }
            for (first, last) in ranges {
                let body = table.emit_rows(query, table.rows.range((first, 0)..=(last, u32::MAX)));
                table.pages.push((last, register(query, first, body)));
            }
            table.rows.clear();
        }
    }

    pub(in crate::wasm::bytecode) fn emit(&self, query: Query) -> Body {
        let table = &self.queries[&query];
        if table.pages.is_empty() {
            return table.emit_rows(query, table.rows.iter());
        }
        let mut code = Vec::new();
        for &(last, page) in &table.pages {
            code.extend([
                W::LocalGet(0),
                W::I32Const(last as i32),
                W::I32LeU,
                W::If(BlockType::Empty),
                W::LocalGet(0),
            ]);
            if query.indexed() {
                code.push(W::LocalGet(1));
            }
            code.extend([W::Call(page), W::Return, W::End]);
        }
        code.extend(table.fallback.iter().cloned());
        code.push(W::End);
        Body::new([], code)
    }

    fn class_query<R: Read + Seek>(
        &mut self,
        query: Query,
        owner: u32,
        linker: &mut Linker<R>,
    ) -> Linked<Code> {
        if query == Query::Superclass && (owner == OBJECT || linker.classes.is_interface(owner)) {
            return Ok(vec![W::RefNull(NULL_REF)]);
        }
        let signature = if query == Query::RawInterfaces {
            None
        } else {
            self.metadata.class_signature(owner, linker)?
        };
        let scope = Scope::class(owner);
        match query {
            Query::Superclass => {
                if let Some(signature) = signature {
                    return Ok(self.ty(&signature.parents[0], scope, linker)?.code);
                }
                Ok(linker.classes.parent(owner).map_or_else(
                    || vec![W::RefNull(NULL_REF)],
                    |parent| vec![W::Call(linker.class_mirror(parent).1)],
                ))
            }
            Query::Interfaces | Query::RawInterfaces => {
                if let Some(signature) = signature {
                    return self.typed_array(&signature.parents[1..], scope, linker);
                }
                let parents = linker.classes.interfaces(owner).to_vec();
                let entries = parents
                    .iter()
                    .map(|&parent| W::Call(linker.class_mirror(parent).1))
                    .collect();
                type_array(entries, parents.len(), CLASS_ARRAY, linker)
            }
            Query::ClassVariables => {
                let parameters = signature
                    .as_ref()
                    .map_or(&[][..], |signature| signature.parameters.as_slice());
                self.declared_variables(parameters, scope, linker)
            }
            _ => unreachable!("class generic query"),
        }
    }

    fn member_query<R: Read + Seek>(
        &mut self,
        query: Query,
        id: u32,
        member: &Member,
        linker: &mut Linker<R>,
    ) -> Linked<Code> {
        let scope = Scope::member(id, member);
        if query == Query::FieldType {
            let signature = linker.classes.file(member.owner).and_then(|file| {
                file.fields
                    .iter()
                    .find(|field| {
                        field.name == member.reference.name
                            && field.descriptor == member.reference.descriptor
                    })
                    .and_then(|field| field.signature.clone())
            });
            return self.field_type(
                signature.as_deref(),
                &member.reference.descriptor,
                scope,
                linker,
            );
        }
        let signature = if query == Query::RawExceptions {
            None
        } else {
            self.method_signature(id, member, linker)?
        };
        match query {
            Query::Return => match signature {
                Some(signature) => Ok(self.ty(&signature.result, scope, linker)?.code),
                None => Ok(vec![W::Call(member.result.mirror(linker))]),
            },
            Query::Formals => match signature {
                Some(signature) => self.typed_array(&signature.formals, scope, linker),
                None => self.erased_array(&member.params, linker),
            },
            Query::Exceptions | Query::RawExceptions => {
                if let Some(signature) = signature
                    && !signature.throws.is_empty()
                {
                    return self.typed_array(&signature.throws, scope, linker);
                }
                let exceptions = linker
                    .classes
                    .file(member.owner)
                    .and_then(|file| {
                        self.metadata
                            .method(id, &member.reference, &file)
                            .map(|method| method.exceptions.clone())
                    })
                    .or_else(|| {
                        let owner = linker.classes.builtin(member.owner)?.name();
                        let name = &member.reference.name;
                        let descriptor = &member.reference.descriptor;
                        let exceptions = if owner.starts_with("java/util/concurrent/")
                            || matches!(
                                owner,
                                "java/util/OptionalInt"
                                    | "java/io/File"
                                    | "java/io/FileWriter"
                                    | "java/io/Reader"
                                    | "java/io/Reader$1"
                                    | "java/io/Reader$2"
                                    | "java/io/DataInputStream"
                                    | "java/io/DataOutputStream"
                                    | "java/io/FilterOutputStream"
                                    | "java/io/BufferedOutputStream"
                                    | "java/io/ObjectInputStream"
                                    | "java/io/PushbackInputStream"
                                    | "java/io/SequenceInputStream"
                                    | "java/io/InputStream"
                                    | "java/lang/Byte"
                                    | "java/lang/Short"
                                    | "java/lang/Integer"
                                    | "java/lang/Long"
                                    | "java/lang/ClassLoader"
                                    | "java/lang/Process"
                                    | "java/lang/ProcessBuilder"
                                    | "java/lang/invoke/MethodHandles"
                                    | "java/lang/invoke/MethodHandles$Lookup"
                                    | "java/lang/instrument/ClassFileTransformer"
                                    | "java/lang/Runtime"
                                    | "java/security/AccessController"
                                    | "java/security/PrivilegedExceptionAction"
                                    | "java/security/SecureRandom"
                                    | "java/security/KeyStore"
                                    | "java/security/KeyStore$PasswordProtection"
                                    | "javax/security/auth/Destroyable"
                                    | "javax/net/ssl/KeyManagerFactory"
                                    | "javax/net/ssl/TrustManagerFactory"
                                    | "java/security/MessageDigest"
                                    | "java/security/MessageDigestSpi"
                                    | "java/security/Provider$Service"
                                    | "java/security/cert/CertificateFactory"
                                    | "java/security/cert/CertPathValidator"
                                    | "java/security/cert/CertStore"
                                    | "java/security/cert/CertStoreSpi"
                                    | "java/security/cert/PolicyQualifierInfo"
                                    | "sun/security/provider/certpath/CollectionCertStore"
                                    | "java/security/cert/Certificate"
                                    | "java/security/cert/X509Certificate"
                                    | "javawc/internal/OpenSslCertificate"
                                    | "java/security/cert/CertPath"
                                    | "java/security/cert/PKIXParameters"
                                    | "sun/security/provider/certpath/X509CertPath"
                                    | "java/lang/ref/ReferenceQueue"
                                    | "java/net/URI"
                                    | "java/net/NetworkInterface"
                                    | "java/net/URL"
                                    | "java/net/JarURLConnection"
                                    | "java/util/Properties"
                                    | "java/util/logging/Handler"
                                    | "java/util/logging/LogManager"
                                    | "java/text/DateFormat"
                                    | "java/text/Format"
                            ) {
                            Some(
                                super::super::super::declarations::platform_method_exceptions(
                                    owner,
                                    name,
                                    descriptor,
                                    linker.classes.target_release(),
                                ),
                            )
                        } else {
                            super::super::super::documents::object_io_exceptions(
                                owner, name, descriptor,
                            )
                            .or_else(|| {
                                super::super::super::naming::checked_exceptions(
                                    owner, name, descriptor,
                                )
                            })
                            .or_else(|| {
                                super::super::super::zip_reader::checked_exceptions(
                                    owner, name, descriptor,
                                )
                            })
                            .or_else(|| {
                                super::super::super::filesystem::path::checked_exceptions(
                                    owner, name, descriptor,
                                )
                            })
                            .or_else(|| {
                                super::super::super::documents::file_reader::checked_exceptions(
                                    owner, name, descriptor,
                                )
                            })
                            .or_else(|| {
                                super::super::super::beans::checked_exceptions(
                                    owner, name, descriptor,
                                )
                            })
                            .or_else(|| {
                                super::super::super::sql::jdbc::checked_exceptions(
                                    owner, name, descriptor,
                                )
                            })
                        };
                        exceptions.map(|exceptions| {
                            exceptions
                                .iter()
                                .map(|&exception| exception.to_owned())
                                .collect()
                        })
                    })
                    .unwrap_or_default();
                let types = exceptions
                    .iter()
                    .map(|exception| load(exception, linker).map(Erased::Reference))
                    .collect::<Linked<Vec<_>>>()?;
                self.erased_array(&types, linker)
            }
            Query::MemberVariables => {
                let parameters = signature
                    .as_ref()
                    .map_or(&[][..], |signature| signature.parameters.as_slice());
                self.declared_variables(parameters, scope, linker)
            }
            _ => unreachable!("member generic query"),
        }
    }

    fn parameters<R: Read + Seek>(
        &mut self,
        id: u32,
        member: &Member,
        linker: &mut Linker<R>,
    ) -> Vec<Linked<Code>> {
        let arity = member.params.len();
        let scope = Scope::member(id, member);
        let aligned = match self.parameter_types(id, member, linker) {
            Ok(aligned) => aligned,
            Err(error) => return (0..arity).map(|_| Err(error.clone())).collect(),
        };
        aligned
            .iter()
            .zip(&member.params)
            .map(|(ty, erased)| {
                if let Some(ty) = ty {
                    self.ty(ty, scope, linker).map(|node| node.code)
                } else {
                    Ok(vec![W::Call(erased.mirror(linker))])
                }
            })
            .collect()
    }

    fn parameter_types<R: Read + Seek>(
        &mut self,
        id: u32,
        member: &Member,
        linker: &Linker<R>,
    ) -> Linked<Vec<Option<Type>>> {
        let arity = member.params.len();
        let signature = self.method_signature(id, member, linker)?;
        let flags = linker
            .classes
            .file(member.owner)
            .map_or(Ok(None), |file| {
                file.method_parameters(&member.reference.name, &member.reference.descriptor, arity)
            })
            .map_err(Failure::Parameters)?;
        let aligned = if let Some(signature) = signature {
            if let Some(flags) = flags {
                let ordinary = flags
                    .iter()
                    .filter(|param| param.access & (SYNTHETIC | MANDATED) == 0)
                    .count();
                if ordinary != signature.formals.len() {
                    return Err(Failure::Format);
                }
                let mut types = signature.formals.iter().cloned();
                flags
                    .into_iter()
                    .map(|param| {
                        if param.access & (SYNTHETIC | MANDATED) == 0 {
                            types.next()
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>()
            } else if signature.formals.len() == arity {
                signature.formals.iter().cloned().map(Some).collect()
            } else {
                vec![None; arity]
            }
        } else {
            vec![None; arity]
        };
        Ok(aligned)
    }

    fn components<R: Read + Seek>(
        &mut self,
        owner: u32,
        linker: &mut Linker<R>,
    ) -> Vec<Linked<Code>> {
        let components: Vec<_> = linker.classes.file(owner).map_or_else(Vec::new, |file| {
            file.record_components()
                .into_iter()
                .flatten()
                .map(|component| (component.signature.clone(), component.descriptor.clone()))
                .collect()
        });
        components
            .into_iter()
            .map(|(signature, descriptor)| {
                self.field_type(
                    signature.as_deref(),
                    &descriptor,
                    Scope::class(owner),
                    linker,
                )
            })
            .collect()
    }

    fn field_type<R: Read + Seek>(
        &mut self,
        signature: Option<&str>,
        descriptor: &str,
        scope: Scope,
        linker: &mut Linker<R>,
    ) -> Linked<Code> {
        let ty = signatures::field(signature.unwrap_or(descriptor)).ok_or(Failure::Format)?;
        Ok(self.ty(&ty, scope, linker)?.code)
    }

    fn method_signature<R: Read + Seek>(
        &mut self,
        id: u32,
        member: &Member,
        linker: &Linker<R>,
    ) -> Linked<Option<Rc<MethodSignature>>> {
        let signature =
            self.metadata
                .method_signature(id, member.owner, &member.reference, linker)?;
        if let Some(signature) = &signature
            && !self.method_parameters.contains_key(&id)
        {
            self.method_parameters
                .insert(id, signature.parameters.clone());
        }
        Ok(signature)
    }

    fn typed_array<R: Read + Seek>(
        &mut self,
        types: &[Type],
        scope: Scope,
        linker: &mut Linker<R>,
    ) -> Linked<Code> {
        let mut code = Vec::new();
        for ty in types {
            code.extend(self.ty(ty, scope, linker)?.code);
        }
        type_array(code, types.len(), TYPE_ARRAY, linker)
    }

    fn erased_array<R: Read + Seek>(
        &self,
        types: &[Erased],
        linker: &mut Linker<R>,
    ) -> Linked<Code> {
        let entries = types.iter().map(|ty| W::Call(ty.mirror(linker))).collect();
        type_array(entries, types.len(), CLASS_ARRAY, linker)
    }

    fn bounds<R: Read + Seek>(
        &mut self,
        bounds: &[Type],
        scope: Scope,
        linker: &mut Linker<R>,
    ) -> Linked<Code> {
        if bounds.is_empty() {
            self.typed_array(&[raw_type("java/lang/Object".into())], scope, linker)
        } else {
            self.typed_array(bounds, scope, linker)
        }
    }

    fn declared_variables<R: Read + Seek>(
        &mut self,
        parameters: &[TypeParameter],
        scope: Scope,
        linker: &mut Linker<R>,
    ) -> Linked<Code> {
        let mut code = Vec::new();
        for parameter in parameters {
            code.extend(self.variable(scope, parameter.clone(), linker).code);
        }
        type_array(code, parameters.len(), VARIABLE_ARRAY, linker)
    }

    fn resolve_variable<R: Read + Seek>(
        &mut self,
        name: &str,
        scope: Scope,
        linker: &mut Linker<R>,
    ) -> Linked<Node> {
        let method_parameter = scope
            .executable
            .and_then(|(id, _)| self.method_parameters.get(&id))
            .and_then(|parameters| parameters.iter().find(|parameter| parameter.name == name))
            .cloned();
        if let Some(parameter) = method_parameter {
            return Ok(self.variable(scope, parameter, linker));
        }
        let mut candidate = scope.class;
        let mut seen = BTreeSet::new();
        loop {
            if !seen.insert(candidate) {
                return Err(Failure::Format);
            }
            if let Some(signature) = self.metadata.class_signature(candidate, linker)?
                && let Some(parameter) = signature
                    .parameters
                    .iter()
                    .find(|parameter| parameter.name == name)
            {
                return Ok(self.variable(Scope::class(candidate), parameter.clone(), linker));
            }
            if let Some(enclosing) = linker
                .classes
                .file(candidate)
                .and_then(|file| file.enclosing_method.clone())
            {
                let owner = load(&enclosing.class, linker)?;
                if let Some((method, descriptor)) = enclosing.method {
                    let reference = MethodRef {
                        class: enclosing.class,
                        name: method,
                        descriptor,
                    };
                    if let Some((id, kind)) = self.enclosing_member(&reference) {
                        let params = self.enclosing_parameters(id, owner, &reference, linker)?;
                        if let Some(parameter) = params
                            .iter()
                            .find(|parameter| parameter.name == name)
                            .cloned()
                        {
                            let scope = Scope {
                                class: owner,
                                executable: Some((id, kind)),
                            };
                            return Ok(self.variable(scope, parameter, linker));
                        }
                    }
                }
                candidate = owner;
                continue;
            }
            let Some(owner) = declaring_class(candidate, linker)? else {
                break;
            };
            candidate = owner;
        }
        Err(Failure::Format)
    }

    fn enclosing_parameters<R: Read + Seek>(
        &mut self,
        id: u32,
        owner: u32,
        reference: &MethodRef,
        linker: &Linker<R>,
    ) -> Linked<&[TypeParameter]> {
        use std::collections::btree_map::Entry;
        let entry = self.method_parameters.entry(id);
        let parameters = match entry {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let signature = self
                    .metadata
                    .method_signature(id, owner, reference, linker)?;
                entry.insert(
                    signature
                        .map(|signature| signature.parameters.clone())
                        .unwrap_or_default(),
                )
            }
        };
        Ok(parameters)
    }

    fn variable<R: Read + Seek>(
        &mut self,
        scope: Scope,
        parameter: TypeParameter,
        linker: &mut Linker<R>,
    ) -> Node {
        let name = parameter.name.clone();
        let id = *self
            .variable_ids
            .entry((scope, name.clone()))
            .or_insert_with(|| {
                let id = self.variables.len() as u32;
                self.variables.push(Variable { scope, parameter });
                id
            });
        let mut code = vec![W::Call(word(&name, linker))];
        if let Some((member, kind)) = scope.executable {
            let class = linker.builtin_instance(kind.builtin());
            method_object(
                kind,
                class,
                member,
                linker.linked_method_factory(),
                &mut code,
            );
        } else {
            code.push(W::Call(linker.class_mirror(scope.class).1));
        }
        let class = linker.builtin_instance(Builtin::Generic(Generic::VariableImpl));
        code.extend([W::I32Const(id as i32), W::StructNew(class)]);
        Node { name, code }
    }

    fn ty<R: Read + Seek>(
        &mut self,
        ty: &Type,
        scope: impl Into<TypeScope>,
        linker: &mut Linker<R>,
    ) -> Linked<Node> {
        let scope = scope.into();
        match ty {
            Type::Primitive(descriptor) => {
                let primitive = Primitive::of(*descriptor as u8).ok_or(Failure::Format)?;
                Ok(Node {
                    name: primitive.name().into(),
                    code: vec![W::Call(linker.primitive_mirror(primitive).1)],
                })
            }
            Type::Variable(name) => {
                let TypeScope::Lexical(scope) = scope else {
                    return Err(Failure::Format);
                };
                self.resolve_variable(name, scope, linker)
            }
            Type::Array(component) => {
                if let Some(descriptor) = plain_descriptor(ty) {
                    let class = load(&descriptor, linker)?;
                    return Ok(Node {
                        name: plain_name(ty)?,
                        code: vec![W::Call(linker.class_mirror(class).1)],
                    });
                }
                let component = self.ty(component, scope, linker)?;
                let name = format!("{}[]", component.name);
                let class = linker.builtin_instance(Builtin::Generic(Generic::ArrayImpl));
                let mut code = vec![W::Call(word(&name, linker))];
                code.extend(component.code);
                code.push(W::StructNew(class));
                Ok(Node { name, code })
            }
            Type::Class {
                name,
                arguments,
                owner,
            } => {
                let raw = load(name, linker)?;
                if plain_descriptor(ty).is_some() {
                    return Ok(Node {
                        name: name.replace('/', "."),
                        code: vec![W::Call(linker.class_mirror(raw).1)],
                    });
                }
                if linker.classes.file(raw).is_some()
                    && self
                        .metadata
                        .class_signature(raw, linker)?
                        .map_or(0, |sig| sig.parameters.len())
                        != arguments.len()
                {
                    return Err(Failure::Malformed);
                }
                let enclosing = if let Some(owner) = owner {
                    Some(self.ty(owner, scope, linker)?)
                } else {
                    declaring_class(raw, linker)?.map(|owner| Node {
                        name: linker.classes.name(owner).replace('/', "."),
                        code: vec![W::Call(linker.class_mirror(owner).1)],
                    })
                };
                let args: Vec<_> = arguments
                    .iter()
                    .map(|argument| self.argument(argument, scope.arguments_of(raw), linker))
                    .collect::<Linked<_>>()?;
                let mut display = if let Some(enclosing) = &enclosing {
                    let simple = linker.classes.file(raw).map_or_else(
                        || name.rsplit('$').next().unwrap_or(name).to_owned(),
                        |file| file.simple_name.clone(),
                    );
                    format!("{}${simple}", enclosing.name)
                } else {
                    name.replace('/', ".")
                };
                if !args.is_empty() {
                    display.push('<');
                    display.push_str(
                        &args
                            .iter()
                            .map(|arg| arg.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                    );
                    display.push('>');
                }
                let mut code = vec![
                    W::Call(word(&display, linker)),
                    W::Call(linker.class_mirror(raw).1),
                ];
                code.extend(
                    enclosing.map_or_else(|| vec![W::RefNull(NULL_REF)], |owner| owner.code),
                );
                let count = args.len();
                code.extend(type_array(
                    args.into_iter().flat_map(|arg| arg.code).collect(),
                    count,
                    TYPE_ARRAY,
                    linker,
                )?);
                code.push(W::StructNew(
                    linker.builtin_instance(Builtin::Generic(Generic::ParameterizedImpl)),
                ));
                Ok(Node {
                    name: display,
                    code,
                })
            }
        }
    }

    fn argument<R: Read + Seek>(
        &mut self,
        argument: &Argument,
        scope: TypeScope,
        linker: &mut Linker<R>,
    ) -> Linked<Node> {
        let (upper, lower, name) = match argument {
            Argument::Exact(ty) => return self.ty(ty, scope, linker),
            Argument::Extends(upper) => {
                let bound = self.ty(upper, scope, linker)?;
                let name = if bound.name == "java.lang.Object" {
                    "?".into()
                } else {
                    format!("? extends {}", bound.name)
                };
                (bound.code, Vec::new(), name)
            }
            Argument::Super(lower) => {
                let bound = self.ty(lower, scope, linker)?;
                (
                    vec![W::Call(linker.class_mirror(OBJECT).1)],
                    bound.code,
                    format!("? super {}", bound.name),
                )
            }
            Argument::Any => (
                vec![W::Call(linker.class_mirror(OBJECT).1)],
                Vec::new(),
                "?".into(),
            ),
        };
        let lower_count = usize::from(!lower.is_empty());
        let mut code = vec![W::Call(word(&name, linker))];
        code.extend(type_array(upper, 1, TYPE_ARRAY, linker)?);
        code.extend(type_array(lower, lower_count, TYPE_ARRAY, linker)?);
        code.push(W::StructNew(
            linker.builtin_instance(Builtin::Generic(Generic::WildcardImpl)),
        ));
        Ok(Node { name, code })
    }
}

fn declaring_class<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Linked<Option<u32>> {
    let nesting = if let Some(file) = linker.classes.file(class) {
        match &file.nesting {
            ClassNesting::Member { owner, .. } => Some(owner.clone()),
            _ => None,
        }
    } else if linker.classes.builtin(class).is_some() {
        linker
            .classes
            .name(class)
            .rsplit_once('$')
            .map(|(owner, _)| owner.to_owned())
    } else {
        None
    };
    nesting
        .as_deref()
        .map(|name| load(name, linker))
        .transpose()
}

fn raw_type(name: String) -> Type {
    Type::Class {
        name,
        arguments: Vec::new(),
        owner: None,
    }
}

fn load<R: Read + Seek>(name: &str, linker: &mut Linker<R>) -> Linked<u32> {
    linker
        .classes
        .load(name)
        .map_err(|_| Failure::Missing(name.replace('/', ".")))
}

fn plain_descriptor(ty: &Type) -> Option<String> {
    match ty {
        Type::Primitive(code) => Some(code.to_string()),
        Type::Array(component) => Some(format!("[{}", plain_descriptor(component)?)),
        Type::Class {
            name,
            arguments,
            owner,
        } if arguments.is_empty()
            && owner
                .as_deref()
                .is_none_or(|owner| plain_descriptor(owner).is_some()) =>
        {
            Some(format!("L{name};"))
        }
        _ => None,
    }
}

fn plain_name(ty: &Type) -> Linked<String> {
    match ty {
        Type::Primitive(code) => Primitive::of(*code as u8)
            .map(|kind| kind.name().into())
            .ok_or(Failure::Format),
        Type::Array(component) => Ok(format!("{}[]", plain_name(component)?)),
        Type::Class { name, .. } => Ok(name.replace('/', ".")),
        Type::Variable(_) => Err(Failure::Format),
    }
}

fn type_array<R: Read + Seek>(
    mut code: Code,
    count: usize,
    name: &str,
    linker: &mut Linker<R>,
) -> Linked<Code> {
    let array = load(name, linker)?;
    code.push(W::ArrayNewFixed {
        array_type_index: array,
        array_size: count as u32,
    });
    Ok(code)
}

fn finish<R: Read + Seek>(result: Linked<Code>, linker: &mut Linker<R>) -> Code {
    let mut code = Vec::new();
    match result {
        Ok(value) => return value,
        Err(Failure::Format) => code.extend(exceptions::throw_new(
            linker.exception(Builtin::Generic(Generic::FormatError)),
        )),
        Err(Failure::Malformed) => code.extend(exceptions::throw_new(
            linker.exception(Builtin::Generic(Generic::MalformedParameterized)),
        )),
        Err(Failure::Parameters(message)) => {
            let message = linker.string_literal(&message).1;
            exceptions::throw_new_with_message(
                linker.exception(Builtin::MalformedParametersException),
                W::Call(message),
                &mut code,
            );
        }
        Err(Failure::Annotation(message)) => {
            let message = word(&message, linker);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::Annotation(
                    crate::wasm::bytecode::annotation::Class::FormatError,
                )),
                W::Call(message),
                &mut code,
            );
        }
        Err(Failure::Missing(name)) => {
            let class = linker.exception(Builtin::Generic(Generic::MissingType));
            let cause = linker.exception(Builtin::ClassNotFoundException);
            let name_literal = word(&name, linker);
            let message = word(&format!("Type {name} not present"), linker);
            code.extend(exceptions::new_throwable(
                cause,
                W::RefNull(NULL_REF),
                W::Call(name_literal),
                true,
            ));
            let exception =
                exceptions::new_throwable(class, W::RefNull(NULL_REF), W::Call(message), true);
            code.extend(
                exception
                    .into_iter()
                    .take(exceptions::THROWABLE_FIELDS.len())
                    .skip(1),
            );
            code.extend([W::Call(name_literal), W::StructNew(class), W::Throw(TAG)]);
        }
    }
    code
}
