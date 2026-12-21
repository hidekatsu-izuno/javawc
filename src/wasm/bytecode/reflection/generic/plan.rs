mod annotated;
mod dispatch;
mod metadata;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io::{Read, Seek},
    rc::Rc,
};

use anyhow::Result;
use wasm_encoder::{BlockType, Encode, Instruction as W};

use crate::java::classfile::{
    ClassNesting, MANDATED, MethodRef, SYNTHETIC,
    signatures::{self, Argument, MethodSignature, Type, TypeParameter},
};
use crate::wasm::{
    archive_runtime::{Import, method_metadata::Owner},
    bytecode::{
        Body, Signature, Value,
        boxing::Primitive,
        classes::OBJECT,
        concat::word,
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
    },
    dynamic_class::CLASS_ID_BASE,
};

use super::super::{Kind, Layout, Member, Registry, Type as Erased, linked_methods, method_object};
use super::{Annotated, CLASS_ARRAY, Query, TYPE_ARRAY, VARIABLE_ARRAY, types::Class as Generic};
use metadata::Metadata;

use crate::wasm::bytecode::Code;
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

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid CDI annotated type: {self:?}")
    }
}

impl std::error::Error for Failure {}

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
    ) -> Code {
        if !query.indexed()
            && let Some(mut code) = dispatch::shared(rows.clone())
        {
            code.extend(self.fallback.iter().cloned());
            code.push(W::End);
            return code;
        }
        let mut code = Vec::new();
        // Group by parameter position so identical recipes across different
        // executables can share the same dispatch as unindexed queries.
        let mut covered = BTreeSet::new();
        let indexed = query.indexed();
        #[cfg(test)]
        let indexed = indexed && !crate::wasm::bytecode::link::size_profile::baseline();
        if indexed {
            let mut columns = BTreeMap::<u32, Vec<_>>::new();
            for (&(id, index), value) in rows.clone() {
                columns.entry(index).or_default().push(((id, 0), value));
            }
            for (index, column) in columns {
                if let Some(shared) = dispatch::shared(column.iter().map(|(key, value)| (key, *value))) {
                    covered.insert(index);
                    code.extend([W::LocalGet(1), W::I32Const(index as i32), W::I32Eq, W::If(BlockType::Empty)]);
                    code.extend(shared);
                    code.push(W::End);
                }
            }
        }
        for (&(id, index), value) in rows {
            if covered.contains(&index) {
                continue;
            }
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
        code
    }

    // The initial bound counts each member separately. After dispatch::shared
    // has folded identical constructions, adjacent pages can be much smaller.
    // Limit retries even for a column with a single repeated construction.
    fn compact_pages(
        &self,
        query: Query,
        ranges: &[(u32, u32)],
        mut emit: impl FnMut(u32, u32, Code),
    ) {
        let page = |first, last| {
            self.emit_rows(query, self.rows.range((first, 0)..=(last, u32::MAX)))
        };
        let mut bytes = Vec::new();
        let mut size = |code: &Code| {
            bytes.clear();
            code.as_slice().encode(&mut bytes);
            bytes.len()
        };
        let mut ranges = ranges
            .iter()
            .map(|&(first, last)| (first, last, page(first, last)))
            .peekable();
        while let Some((first, mut last, mut code)) = ranges.next() {
            for _ in 1..4 {
                if code.len() >= MAX_PAGE_OPERATORS {
                    break;
                }
                #[cfg(test)]
                if crate::wasm::bytecode::link::size_profile::baseline() {
                    break;
                }
                let Some(&(_, end, ref other)) = ranges.peek() else {
                    break;
                };
                if code.len() + other.len() > MAX_PAGE_OPERATORS {
                    break;
                }
                let joined = page(first, end);
                // A change in ID density can turn a jump table into a chain
                // of comparisons. Reject larger instruction or byte counts.
                if joined.len() > code.len() + other.len()
                    || size(&joined) >= size(&code) + size(other)
                {
                    break;
                }
                ranges.next();
                last = end;
                code = joined;
            }
            emit(first, last, code);
        }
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
    pub(in crate::wasm::bytecode) fn site_type<R: Read + Seek>(
        &mut self,
        ty: &Type,
        owner: u32,
        member: Option<(u32, bool)>,
        linker: &mut Linker<R>,
    ) -> Result<Code> {
        let executable = member.map(|(id, constructor)| {
            (
                id,
                if constructor {
                    Kind::Constructor
                } else {
                    Kind::Method
                },
            )
        });
        self.ty(
            ty,
            Scope {
                class: owner,
                executable,
            },
            linker,
        )
        .map(|node| node.code)
        .map_err(anyhow::Error::new)
    }

    // A reflected class is a candidate for createAnnotatedType, even if
    // the application never asks CDI to inspect it. Resolve failures only
    // in that class's branch, preserving the distinction between an erased
    // descriptor and an optional type in the Signature attribute.
    pub(in crate::wasm::bytecode) fn site_error<R: Read + Seek>(
        error: anyhow::Error,
        cause: u32,
        linker: &mut Linker<R>,
    ) -> Result<Code> {
        use crate::wasm::bytecode::{classes::MissingRuntimeClass, exceptions::LinkageFailure};

        if let Some(failure) = error.downcast_ref::<Failure>() {
            return Ok(finish(Err(failure.clone()), linker));
        }
        let Some(name) = error
            .downcast_ref::<LinkageFailure>()
            .filter(|e| e.class == Builtin::NoClassDefFoundError && e.definitions.direct.is_none())
            .and_then(|e| e.message.as_deref())
            .or_else(|| error.downcast_ref::<MissingRuntimeClass>().map(|e| e.0.as_str()))
        else {
            return Err(error);
        };
        let mut code = Vec::new();
        super::super::records::MissingType::new(name, linker).emit(cause, &mut code);
        Ok(code)
    }

    pub(in crate::wasm::bytecode) fn site_parameters(
        &mut self,
        id: u32,
        parameters: &[TypeParameter],
    ) {
        if !parameters.is_empty() {
            self.method_parameters
                .entry(id)
                .or_insert_with(|| parameters.to_vec());
        }
    }

    // Reuse the reflection representation and type-variable registry for CDI.
    pub(in crate::wasm::bytecode) fn bean_type<R: Read + Seek>(
        &mut self,
        ty: &Type,
        owner: u32,
        linker: &mut Linker<R>,
    ) -> Result<Code> {
        self.ty(ty, Scope::class(owner), linker)
            .map(|node| node.code)
            .map_err(|failure| anyhow::anyhow!("invalid CDI bean type {ty:?}: {failure:?}"))
    }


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
                    registry.query(
                        kind,
                        Some(BTreeSet::from([owner])),
                        Some(BTreeSet::from([name.clone()])),
                    );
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
            // Runtime IDs are outside this image's local metadata table.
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
                if let Some(metadata) = query.class_metadata() {
                    fallback.push(W::LocalGet(0));
                    let import = if query.indexed() {
                        fallback.push(W::LocalGet(1));
                        Import::ReadDefinedRecordComponentMetadata
                    } else {
                        Import::ReadDefinedClassMetadata
                    };
                    fallback.extend([
                        W::I32Const(metadata as i32),
                        W::Call(linker.import(import)),
                        W::Return,
                    ]);
                } else {
                    fallback.extend(exceptions::throw_new(
                        linker.exception(Builtin::UnsupportedOperationException),
                    ));
                }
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

    pub(in crate::wasm::bytecode) fn share_erased(
        &mut self,
        members: &[Member],
        columns: &BTreeSet<super::super::metadata::Column>,
        wrapper: Option<(u32, u32)>,
        mut register: impl FnMut(Query, super::super::metadata::Erased) -> u32,
    ) {
        use super::super::metadata::{Column, Erased};
        #[cfg(test)]
        if crate::wasm::bytecode::link::size_profile::baseline() {
            return;
        }
        for (&query, table) in &mut self.queries {
            let Some(reader) = Erased::new(query, wrapper, &table.fallback) else {
                continue;
            };
            // Do not add a column, or a loop for a handful of declarations.
            let column = Column::for_operation(reader.operation()).unwrap();
            if !columns.contains(&column) || table.rows.len() < 128 {
                continue;
            }
            let matches = |&(id, index): &(u32, u32), value: &Code| {
                reader.matches(&members[id as usize], index, value)
            };
            if table.rows.iter().filter(|(key, row)| matches(key, row)).nth(127).is_none() {
                continue;
            }
            table.rows.retain(|key, row| !matches(key, row));
            let function = register(query, reader);
            table.fallback = vec![W::LocalGet(0)];
            if query.indexed() {
                table.fallback.push(W::LocalGet(1));
            }
            table.fallback.push(W::Call(function));
        }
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
            let mut pages = Vec::new();
            table.compact_pages(query, &ranges, |first, last, code| {
                if first != ranges[0].0 || last != ranges.last().unwrap().1 {
                    pages.push((last, register(query, first, Body::new([], code))));
                }
            });
            // A single merged page is emitted directly by the query function.
            if !pages.is_empty() {
                table.pages = pages;
                table.rows.clear();
            }
        }
    }

    pub(in crate::wasm::bytecode) fn emit(&self, query: Query) -> Body {
        let table = &self.queries[&query];
        if table.pages.is_empty() {
            return Body::new([], table.emit_rows(query, table.rows.iter()));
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

    // Use the same Exceptions attribute as the virtual platform class file.
    // A generic Signature can omit throws when no exception is a type variable.
    fn declared_exceptions<R: Read + Seek>(
        &mut self,
        id: u32,
        member: &Member,
        linker: &mut Linker<R>,
    ) -> Vec<String> {
        if let Some(file) = linker.classes.file(member.owner) {
            return self
                .metadata
                .method(id, &member.reference, &file)
                .map(|method| method.exceptions.clone())
                .unwrap_or_default();
        }
        let Some(owner) = linker.classes.builtin(member.owner) else {
            return Vec::new();
        };
        super::super::super::declarations::platform_method_exceptions(
            owner.name(),
            &member.reference.name,
            &member.reference.descriptor,
            linker.classes.target_release(),
        )
        .iter()
        .map(|&name| name.to_owned())
        .collect()
    }

    fn platform_field_signature<R: Read + Seek>(
        member: &Member,
        linker: &Linker<R>,
    ) -> Option<&'static str> {
        crate::wasm::platform_field_signature(
            linker.classes.builtin(member.owner)?.name(),
            &member.reference.name,
            &member.reference.descriptor,
            linker.classes.target_release(),
        )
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
                signature
                    .as_deref()
                    .or_else(|| Self::platform_field_signature(member, linker)),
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
                if let Some(exceptions) = linker.proxy_method_exceptions(member) {
                    let types = exceptions
                        .into_iter()
                        .map(Erased::Reference)
                        .collect::<Vec<_>>();
                    return self.erased_array(&types, linker);
                }
                let exceptions = self.declared_exceptions(id, member, linker);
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
            if let Some(declaration) = linker.reflection_executable(member) {
                code.push(W::GlobalGet(declaration));
            } else {
                let class = linker.builtin_instance(kind.builtin());
                method_object(
                    kind,
                    class,
                    member,
                    linker.linked_member_factory(kind),
                    &mut code,
                );
            }
        } else {
            code.push(W::Call(linker.class_mirror(scope.class).1));
        }
        code.push(W::I32Const(id as i32));
        reflection_type(Generic::VariableImpl, linker, &mut code);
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
                let mut code = vec![W::Call(word(&name, linker))];
                code.extend(component.code);
                reflection_type(Generic::ArrayImpl, linker, &mut code);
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
                reflection_type(Generic::ParameterizedImpl, linker, &mut code);
                if linker.servlet_deployment().is_some() {
                    linker.instance_types.reflect(ty, raw, &code);
                    linker.matching_types.record(ty, raw, &code);
                }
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
        reflection_type(Generic::WildcardImpl, linker, &mut code);
        Ok(Node { name, code })
    }
}

fn reflection_type<R: Read + Seek>(kind: Generic, linker: &mut Linker<R>, code: &mut Code) {
    let class = linker.builtin_instance(Builtin::Generic(kind));
    // Keep the operands (including nested types) at the query site. Only the
    // allocation and registration are common across otherwise distinct rows.
    if linker.classes.shared_builtin_state() && Owner::of(kind.name()).is_some() {
        code.push(W::Call(linker.generic_type_factory(kind)));
        return;
    }
    code.push(W::StructNew(class));
    linker.register_reflection_object(class, code);
}

pub(in crate::wasm::bytecode) fn type_factory<R: Read + Seek>(
    kind: Generic,
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let class = linker.builtin_instance(Builtin::Generic(kind));
    let mut params = Vec::new();
    // Annotated subtypes have the base type, annotations and owner first.
    let inherited = match kind.parent() {
        Builtin::Generic(parent) => parent.fields(),
        _ => &[],
    };
    for &field in inherited.iter().chain(kind.fields()) {
        params.push(match field {
            wasm_encoder::ValType::I32 => Value::Int,
            field if field == PAYLOAD => Value::Ref(OBJECT),
            _ => unreachable!("unexpected generic type field"),
        });
    }
    let mut code: Code = (0..params.len() as u32).map(W::LocalGet).collect();
    code.push(W::StructNew(class));
    linker.register_reflection_object(class, &mut code);
    let owner = Owner::of(kind.name()).expect("linked generic metadata");
    linked_methods::register(owner, linker, &mut code);
    code.push(W::End);
    let signature = Signature {
        params,
        result: Some(Value::Ref(class)),
    };
    (signature, Body::new([], code))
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
