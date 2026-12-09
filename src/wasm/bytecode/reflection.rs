//! Metadata and invocation adapters for methods in the linked class universe.

pub(super) mod defined;
pub(super) mod enclosing;
mod field;
pub(super) mod generic;
mod invoke;
pub(super) mod parameter_annotations;
pub(super) mod parameters;
mod records;
mod sealed;

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Seek},
};

use anyhow::{Context, Result, ensure};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, PUBLIC};

use super::{
    Body, Signature, Value,
    arrays::ARRAY_HEAP,
    boxing::Primitive,
    classes::Classes,
    collections, concurrent,
    exceptions::{self, Builtin, PAYLOAD},
    http,
    link::Linker,
    read_value, servlet,
};

pub(super) use invoke::Adapter;
pub(super) use invoke::dispatcher;
pub(super) use records::{
    RECORD_COMPONENT_FIELDS, RECORD_COMPONENT_INDEX, RECORD_COMPONENT_OWNER, Records,
};

pub(super) const CLASS_ID: u32 = 3;

const FIELD_PRIMITIVES: [(&str, Primitive); 8] = [
    ("Boolean", Primitive::Boolean),
    ("Byte", Primitive::Byte),
    ("Short", Primitive::Short),
    ("Char", Primitive::Char),
    ("Int", Primitive::Int),
    ("Long", Primitive::Long),
    ("Float", Primitive::Float),
    ("Double", Primitive::Double),
];
pub(super) const ACCESSIBLE: u32 = 0;
pub(super) const MEMBER_ID: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(super) enum Kind {
    Method,
    Constructor,
    Field,
}

impl Kind {
    const ALL: [Self; 3] = [Self::Method, Self::Constructor, Self::Field];

    pub fn builtin(self) -> Builtin {
        match self {
            Self::Method => Builtin::Method,
            Self::Constructor => Builtin::ReflectConstructor,
            Self::Field => Builtin::Field,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(super) enum Call {
    Invoke,
    Construct,
    Get(Option<Primitive>),
    Set(Option<Primitive>),
    CanAccess,
}

impl Call {
    pub fn kind(self) -> Option<Kind> {
        match self {
            Self::Invoke => Some(Kind::Method),
            Self::Construct => Some(Kind::Constructor),
            Self::Get(_) | Self::Set(_) => Some(Kind::Field),
            Self::CanAccess => None,
        }
    }

    fn field(name: &str, descriptor: &str) -> Option<Self> {
        match (name, descriptor) {
            ("get", "(Ljava/lang/Object;)Ljava/lang/Object;") => return Some(Self::Get(None)),
            ("set", "(Ljava/lang/Object;Ljava/lang/Object;)V") => return Some(Self::Set(None)),
            _ => {}
        }
        for (suffix, primitive) in FIELD_PRIMITIVES {
            if name.strip_prefix("get") == Some(suffix)
                && descriptor.strip_prefix("(Ljava/lang/Object;)") == Some(primitive.descriptor())
            {
                return Some(Self::Get(Some(primitive)));
            }
            if name.strip_prefix("set") == Some(suffix)
                && descriptor
                    .strip_prefix("(Ljava/lang/Object;")
                    .and_then(|rest| rest.strip_suffix(")V"))
                    == Some(primitive.descriptor())
            {
                return Some(Self::Set(Some(primitive)));
            }
        }
        None
    }

    pub fn has_receiver(self) -> bool {
        self != Self::Construct
    }

    pub fn writes(self) -> bool {
        matches!(self, Self::Set(_))
    }

    pub fn signature<R: Read + Seek>(
        self,
        dispatch: bool,
        linker: &mut Linker<R>,
    ) -> Result<Signature> {
        use super::classes::OBJECT;
        let mut params = Vec::new();
        if dispatch {
            let builtin = self.kind().map_or(Builtin::AccessibleObject, Kind::builtin);
            params.push(Value::Ref(linker.builtin_instance(builtin)));
        }
        if self.has_receiver() || !dispatch {
            params.push(Value::Ref(OBJECT));
        }
        let result = match self {
            Self::Invoke | Self::Construct => {
                params.push(Value::Ref(linker.classes.load("[Ljava/lang/Object;")?));
                Some(Value::Ref(OBJECT))
            }
            Self::Get(primitive) => Some(
                primitive
                    .and_then(Primitive::value)
                    .unwrap_or(Value::Ref(OBJECT)),
            ),
            Self::Set(primitive) => {
                params.push(
                    primitive
                        .and_then(Primitive::value)
                        .unwrap_or(Value::Ref(OBJECT)),
                );
                None
            }
            Self::CanAccess => dispatch.then_some(Value::Int),
        };
        Ok(Signature { params, result })
    }

    fn dispatch_arity(self) -> u32 {
        if matches!(self, Self::Invoke | Self::Set(_)) {
            3
        } else {
            2
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Operation {
    Lookup {
        kind: Kind,
        public: bool,
    },
    Enumerate {
        kind: Kind,
        public: bool,
    },
    Call(Call),
    Name,
    Owner,
    ReturnType,
    ParameterTypes,
    Parameters,
    ParameterAnnotations,
    Generic(generic::Query),
    Declaration(
        super::annotation::declarations::Method,
        super::annotation::declarations::Source,
    ),
    Parameter(parameters::Method),
    Count,
    Hash,
    Modifiers,
    TestModifier(u16),
    Equals,
    SetAccessible,
    TrySetAccessible,
    IsAccessible,
    RecordComponents,
    PermittedSubclasses,
    RecordComponent(u32),
}

impl Operation {
    pub fn access_override(self) -> Option<bool> {
        match self {
            Self::SetAccessible => Some(false),
            Self::TrySetAccessible => Some(true),
            _ => None,
        }
    }

    pub fn find(class: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        use Kind::{Constructor, Field, Method};
        if let Some(query) = generic::Query::find(class, name, descriptor) {
            return Some(Self::Generic(query));
        }
        if let Some((method, is_class)) =
            super::annotation::declarations::Method::find(class, name, descriptor)
        {
            return Some(Self::Declaration(method, is_class));
        }
        Some(match (class, name, descriptor) {
            (Builtin::Class, "getRecordComponents", "()[Ljava/lang/reflect/RecordComponent;") => {
                Self::RecordComponents
            }
            (Builtin::Class, "getPermittedSubclasses", "()[Ljava/lang/Class;") => {
                Self::PermittedSubclasses
            }
            (Builtin::RecordComponent, _, _) => Self::RecordComponent(
                records::ACCESSORS
                    .iter()
                    .position(|&method| method == (name, descriptor))? as u32,
            ),
            (
                Builtin::Class,
                "getMethod",
                "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
            ) => Self::Lookup {
                kind: Method,
                public: true,
            },
            (
                Builtin::Class,
                "getDeclaredMethod",
                "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
            ) => Self::Lookup {
                kind: Method,
                public: false,
            },
            (Builtin::Class, "getMethods", "()[Ljava/lang/reflect/Method;") => Self::Enumerate {
                kind: Method,
                public: true,
            },
            (Builtin::Class, "getDeclaredMethods", "()[Ljava/lang/reflect/Method;") => {
                Self::Enumerate {
                    kind: Method,
                    public: false,
                }
            }
            (
                Builtin::Class,
                "getConstructor" | "getDeclaredConstructor",
                "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
            ) => Self::Lookup {
                kind: Constructor,
                public: name == "getConstructor",
            },
            (
                Builtin::Class,
                "getConstructors" | "getDeclaredConstructors",
                "()[Ljava/lang/reflect/Constructor;",
            ) => Self::Enumerate {
                kind: Constructor,
                public: name == "getConstructors",
            },
            (
                Builtin::Class,
                "getField" | "getDeclaredField",
                "(Ljava/lang/String;)Ljava/lang/reflect/Field;",
            ) => Self::Lookup {
                kind: Field,
                public: name == "getField",
            },
            (Builtin::Class, "getFields" | "getDeclaredFields", "()[Ljava/lang/reflect/Field;") => {
                Self::Enumerate {
                    kind: Field,
                    public: name == "getFields",
                }
            }
            (
                Builtin::Method,
                "invoke",
                "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
            ) => Self::Call(Call::Invoke),
            (
                Builtin::ReflectConstructor,
                "newInstance",
                "([Ljava/lang/Object;)Ljava/lang/Object;",
            ) => Self::Call(Call::Construct),
            (
                Builtin::Method
                | Builtin::ReflectConstructor
                | Builtin::Field
                | Builtin::Executable,
                "getName",
                "()Ljava/lang/String;",
            ) => Self::Name,
            (
                Builtin::Method
                | Builtin::ReflectConstructor
                | Builtin::Field
                | Builtin::Executable,
                "getDeclaringClass",
                "()Ljava/lang/Class;",
            ) => Self::Owner,
            (Builtin::Method, "getReturnType", "()Ljava/lang/Class;")
            | (Builtin::Field, "getType", "()Ljava/lang/Class;") => Self::ReturnType,
            (
                Builtin::Method | Builtin::ReflectConstructor | Builtin::Executable,
                "getParameterTypes",
                "()[Ljava/lang/Class;",
            ) => Self::ParameterTypes,
            (
                Builtin::Method | Builtin::ReflectConstructor | Builtin::Executable,
                "getParameters",
                "()[Ljava/lang/reflect/Parameter;",
            ) => Self::Parameters,
            (
                Builtin::Method | Builtin::ReflectConstructor | Builtin::Executable,
                "getParameterAnnotations",
                "()[[Ljava/lang/annotation/Annotation;",
            ) => Self::ParameterAnnotations,
            (Builtin::ReflectParameter, name, descriptor) => {
                Self::Parameter(parameters::Method::find(name, descriptor)?)
            }
            (Builtin::Method | Builtin::ReflectConstructor, "hashCode", "()I") => Self::Hash,
            (
                Builtin::Method | Builtin::ReflectConstructor | Builtin::Executable,
                "getParameterCount",
                "()I",
            ) => Self::Count,
            (
                Builtin::Method
                | Builtin::ReflectConstructor
                | Builtin::Field
                | Builtin::Executable,
                "getModifiers",
                "()I",
            ) => Self::Modifiers,
            (Builtin::Method, "isBridge", "()Z") => Self::TestModifier(0x0040),
            (
                Builtin::Method | Builtin::ReflectConstructor | Builtin::Executable,
                "isVarArgs",
                "()Z",
            ) => Self::TestModifier(0x0080),
            (
                Builtin::Method
                | Builtin::ReflectConstructor
                | Builtin::Field
                | Builtin::Executable,
                "isSynthetic",
                "()Z",
            ) => Self::TestModifier(0x1000),
            (Builtin::Field, "isEnumConstant", "()Z") => {
                Self::TestModifier(crate::java::classfile::ENUM)
            }
            (
                Builtin::Method | Builtin::ReflectConstructor | Builtin::Field,
                "equals",
                "(Ljava/lang/Object;)Z",
            ) => Self::Equals,
            (
                Builtin::AccessibleObject
                | Builtin::Method
                | Builtin::ReflectConstructor
                | Builtin::Field,
                "setAccessible",
                "(Z)V",
            ) => Self::SetAccessible,
            (Builtin::AccessibleObject, "trySetAccessible", "()Z") => Self::TrySetAccessible,
            (Builtin::AccessibleObject, "isAccessible", "()Z") => Self::IsAccessible,
            (Builtin::AccessibleObject, "canAccess", "(Ljava/lang/Object;)Z") => {
                Self::Call(Call::CanAccess)
            }
            (Builtin::Field, name, descriptor) => Self::Call(Call::field(name, descriptor)?),
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Type {
    Reference(u32),
    Primitive(Primitive),
}

impl Type {
    pub fn parse<R: Read + Seek>(remaining: &mut &str, linker: &mut Linker<R>) -> Result<Self> {
        let first = *remaining
            .as_bytes()
            .first()
            .context("missing JVM type descriptor")?;
        if let Some(primitive) = Primitive::of(first) {
            *remaining = &remaining[1..];
            return Ok(Self::Primitive(primitive));
        }
        let value = read_value(remaining, &mut |name| linker.classes.load(name))?;
        let Value::Ref(class) = value else {
            unreachable!("reference descriptor")
        };
        Ok(Self::Reference(class))
    }

    fn id(self) -> i32 {
        match self {
            Self::Reference(class) => class as i32,
            Self::Primitive(primitive) => primitive.mirror_id(),
        }
    }

    pub fn value(self) -> Option<Value> {
        match self {
            Self::Reference(class) => Some(Value::Ref(class)),
            Self::Primitive(primitive) => primitive.value(),
        }
    }

    pub(super) fn mirror<R: Read + Seek>(self, linker: &mut Linker<R>) -> u32 {
        match self {
            Self::Reference(class) => linker.class_mirror(class).1,
            Self::Primitive(primitive) => linker.primitive_mirror(primitive).1,
        }
    }
}

#[derive(Clone)]
pub(super) struct Member {
    pub kind: Kind,
    pub owner: u32,
    pub access: u16,
    pub reference: MethodRef,
    pub params: Vec<Type>,
    pub result: Type,
    name: u32,
    owner_mirror: u32,
    param_mirrors: Vec<u32>,
    result_mirror: u32,
    pub scoped_resource: Option<super::resource::module::Access>,
    pub adapters: BTreeMap<Call, u32>,
}

impl Member {
    fn hash_code(&self) -> i32 {
        fn hash(text: &str) -> i32 {
            text.encode_utf16().fold(0_i32, |hash, unit| {
                hash.wrapping_mul(31).wrapping_add(i32::from(unit))
            })
        }
        let owner = hash(&self.reference.class.replace('/', "."));
        if self.kind == Kind::Constructor {
            owner
        } else {
            owner ^ hash(&self.reference.name)
        }
    }

    fn uses_caller(&self) -> bool {
        self.reference.class == Builtin::Class.name()
            && (self.reference.name == "newInstance"
                && self.reference.descriptor == "()Ljava/lang/Object;"
                || super::resource::lookup::is_caller_for_name(&self.reference))
            || self.reference.class == Builtin::ClassLoader.name()
                && super::resource::parallel::is_registration(&self.reference)
            || super::language::package::caller_query(&self.reference).is_some()
            || self.access_override().is_some()
            || self.scoped_resource.is_some()
    }

    pub fn access_override(&self) -> Option<bool> {
        let builtin = Builtin::by_name(&self.reference.class)?;
        Operation::find(builtin, &self.reference.name, &self.reference.descriptor)?
            .access_override()
    }

    fn new<R: Read + Seek>(
        kind: Kind,
        owner: u32,
        access: u16,
        reference: MethodRef,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let (mut descriptors, mut result) = if kind == Kind::Field {
            ("", reference.descriptor.as_str())
        } else {
            reference
                .descriptor
                .strip_prefix('(')
                .and_then(|descriptor| descriptor.split_once(')'))
                .context("invalid reflected method descriptor")?
        };
        let mut params = Vec::new();
        while !descriptors.is_empty() {
            let parameter = Type::parse(&mut descriptors, linker)?;
            ensure!(parameter.value().is_some(), "void method parameter");
            params.push(parameter);
        }
        let result_type = Type::parse(&mut result, linker)?;
        ensure!(result.is_empty(), "trailing reflected return descriptor");
        ensure!(
            kind != Kind::Field || result_type.value().is_some(),
            "void field descriptor"
        );
        let result = result_type;
        let param_mirrors = params.iter().map(|param| param.mirror(linker)).collect();
        let result_mirror = result.mirror(linker);
        let owner_mirror = linker.class_mirror(owner).1;
        let name = if kind == Kind::Constructor {
            reference.class.replace('/', ".")
        } else {
            reference.name.clone()
        };
        let name = linker
            .string_literal(&name.encode_utf16().collect::<Vec<_>>())
            .1;
        let scoped_resource = if linker.classes.target_release() >= 9 {
            super::resource::module::Access::method(&reference)
        } else {
            None
        };
        Ok(Self {
            kind,
            owner,
            access,
            reference,
            params,
            result,
            name,
            owner_mirror,
            param_mirrors,
            result_mirror,
            scoped_resource,
            adapters: BTreeMap::new(),
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub accessible_object: u32,
    pub class: u32,
    pub classes: u32,
    member_types: [(u32, u32); 3],
    reference_array: u32,
    equals: u32,
    null: u32,
    no_method: u32,
    no_field: u32,
}

impl Layout {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        let accessible_object = linker.classes.load_builtin(Builtin::AccessibleObject);
        let class = linker.builtin_instance(Builtin::Class);
        let classes = linker.classes.load("[Ljava/lang/Class;")?;
        let mut member_types = [(0, 0); 3];
        for kind in Kind::ALL {
            member_types[kind as usize] = (
                linker.builtin_instance(kind.builtin()),
                linker
                    .classes
                    .load(&format!("[L{};", kind.builtin().name()))?,
            );
        }
        let reference_array = linker.classes.reference_array().unwrap();
        let equals = linker.string_equals();
        let null = linker.exception(Builtin::NullPointerException);
        let no_method = linker.exception(Builtin::NoSuchMethodException);
        let no_field = linker.exception(Builtin::NoSuchFieldException);
        Ok(Self {
            accessible_object,
            class,
            classes,
            member_types,
            reference_array,
            equals,
            null,
            no_method,
            no_field,
        })
    }

    fn field(class: u32, local: u32, field_index: u32) -> [W<'static>; 3] {
        [
            W::LocalGet(local),
            W::RefCastNonNull(HeapType::Concrete(class)),
            W::StructGet {
                struct_type_index: class,
                field_index,
            },
        ]
    }

    pub fn member_id(self, code: &mut Vec<W<'static>>) {
        code.extend(Self::field(self.accessible_object, 0, MEMBER_ID));
    }

    pub fn accessible(self, code: &mut Vec<W<'static>>) {
        code.extend(Self::field(self.accessible_object, 0, ACCESSIBLE));
    }
}

#[derive(Clone, Copy)]
pub(super) enum Access {
    Allowed,
    Receiver(u32),
    Denied,
}

#[derive(Default)]
pub(super) struct Registry {
    pub layout: Option<Layout>,
    pub invokes: BTreeSet<(u32, Call)>,
    pub members: Vec<Member>,
    enclosure_kinds: BTreeSet<Kind>,
    enclosure_descriptors: BTreeMap<u32, u32>,
    pub access: BTreeMap<u32, Vec<Access>>,
    caller_adapters: BTreeMap<(u32, u32), u32>,
    queries: BTreeMap<Kind, Vec<Query>>,
    scanned: BTreeMap<(u32, Kind), usize>,
    by_owner: BTreeMap<(u32, Kind), BTreeMap<usize, u32>>,
    records: Option<Records>,
    permits: Option<sealed::Permits>,
    pub parameters: Option<parameters::Parameters>,
    pub parameter_annotations: Option<parameter_annotations::ParameterAnnotations>,
}

#[derive(PartialEq)]
struct Query {
    owners: Option<BTreeSet<u32>>,
    name: Option<String>,
}

impl Query {
    fn includes_owner(&self, owner: u32) -> bool {
        self.owners
            .as_ref()
            .is_none_or(|owners| owners.contains(&owner))
    }

    fn includes(&self, owner: u32, name: &str) -> bool {
        self.includes_owner(owner) && self.name.as_deref().is_none_or(|wanted| wanted == name)
    }
}

impl Registry {
    pub fn enable_runtime_enclosure(&mut self, kind: Kind) {
        self.enclosure_kinds.insert(kind);
        self.query(kind, None, None);
    }

    pub fn query(&mut self, kind: Kind, owners: Option<BTreeSet<u32>>, name: Option<String>) {
        let broad = Query {
            owners: None,
            name: None,
        };
        let queries = self.queries.entry(kind).or_default();
        let query = Query { owners, name };
        if queries.last() != Some(&broad) && !queries.contains(&query) {
            queries.push(query);
        }
    }

    pub fn set_accessible<R: Read + Seek>(
        &self,
        classes: &Classes<R>,
        caller: u32,
        trying: bool,
        null: u32,
        inaccessible: u32,
        message: u32,
    ) -> Body {
        let layout = self.layout.expect("reflection layout");
        let mut code = vec![W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)];
        code.extend(exceptions::throw_new(null));
        code.push(W::End);
        let field = W::StructSet {
            struct_type_index: layout.accessible_object,
            field_index: ACCESSIBLE,
        };
        if trying {
            layout.accessible(&mut code);
            code.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
        } else {
            code.extend([
                W::LocalGet(1),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::RefCastNonNull(HeapType::Concrete(layout.accessible_object)),
                W::I32Const(0),
                field.clone(),
                W::Return,
                W::End,
            ]);
        }
        let member_id = if trying { 1 } else { 2 };
        layout.member_id(&mut code);
        code.push(W::LocalSet(member_id));
        for (id, member) in self.members.iter().enumerate() {
            if classes.can_override_member_access(caller, member.owner, member.access)
                && !(member.kind == Kind::Constructor
                    && classes.builtin(member.owner) == Some(Builtin::Class))
            {
                continue;
            }
            code.extend([
                W::LocalGet(member_id),
                W::I32Const(id as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            if trying {
                code.extend([W::I32Const(0), W::Return]);
            } else {
                exceptions::throw_new_with_message(inaccessible, W::Call(message), &mut code);
            }
            code.push(W::End);
        }
        code.extend([
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(layout.accessible_object)),
            W::I32Const(1),
            field,
        ]);
        if trying {
            code.push(W::I32Const(1));
        }
        code.push(W::End);
        Body::new([ValType::I32], code)
    }

    pub fn enable_records(&mut self, records: Records) {
        self.query(Kind::Method, None, None);
        self.records = Some(records);
    }

    pub fn enable_permitted_subclasses(&mut self) {
        self.permits.get_or_insert_with(sealed::Permits::default);
    }

    pub fn expand<R: Read + Seek>(&mut self, linker: &mut Linker<R>) -> Result<()> {
        if self.layout.is_none() {
            return Ok(());
        }
        let owners = linker.reflected_classes();
        for &owner in &owners {
            for (&kind, queries) in &self.queries {
                let scanned = self.scanned.entry((owner, kind)).or_default();
                let (previous, pending) = queries.split_at(*scanned);
                *scanned = queries.len();
                if !pending.iter().any(|query| query.includes_owner(owner)) {
                    continue;
                }
                for (position, (access, reference)) in linker
                    .reflected_declarations(owner, kind)
                    .into_iter()
                    .enumerate()
                {
                    if !pending
                        .iter()
                        .any(|query| query.includes(owner, &reference.name))
                        || previous
                            .iter()
                            .any(|query| query.includes(owner, &reference.name))
                    {
                        continue;
                    }
                    // An optional dependency may leave a declaration's JVM type unresolved.
                    if let Ok(member) = Member::new(kind, owner, access, reference, linker) {
                        let id = self.members.len() as u32;
                        self.members.push(member);
                        self.by_owner
                            .entry((owner, kind))
                            .or_default()
                            .insert(position, id);
                    }
                }
            }
        }
        if !self.enclosure_kinds.is_empty() {
            for (id, member) in self.members.iter().enumerate() {
                if self.enclosure_kinds.contains(&member.kind) {
                    self.enclosure_descriptors
                        .entry(id as u32)
                        .or_insert_with(|| {
                            let descriptor: Vec<_> =
                                member.reference.descriptor.encode_utf16().collect();
                            linker.string_literal(&descriptor).1
                        });
                }
            }
        }
        if let Some(parameters) = &mut self.parameters {
            parameters.scan(&self.members, linker);
        }
        if let Some(annotations) = &mut self.parameter_annotations {
            annotations.scan(&self.members, linker);
        }
        if let Some(permits) = &mut self.permits {
            for &owner in &owners {
                permits.scan(owner, linker);
            }
        }
        if let Some(records) = &mut self.records {
            for owner in owners {
                let ids = declared_ids(&self.by_owner, owner, Kind::Method);
                records.scan(
                    owner,
                    ids.map(|id| (id, &self.members[id as usize])),
                    linker,
                )?;
            }
        }
        if !self.invokes.is_empty() {
            let calls: BTreeSet<_> = self.invokes.iter().map(|&(_, call)| call).collect();
            for (id, member) in self.members.iter_mut().enumerate() {
                for &call in &calls {
                    if call == Call::Invoke && member.uses_caller() {
                        for &(caller, call) in &self.invokes {
                            if call == Call::Invoke {
                                self.caller_adapters
                                    .entry((caller, id as u32))
                                    .or_insert_with(|| {
                                        linker.reflect_caller_adapter(id as u32, caller)
                                    });
                            }
                        }
                        continue;
                    }
                    if call.kind().is_none_or(|kind| member.kind == kind) {
                        member
                            .adapters
                            .entry(call)
                            .or_insert_with(|| linker.reflect_adapter(id as u32, call));
                    }
                }
            }
            for &(caller, _) in &self.invokes {
                let list = self.access.entry(caller).or_default();
                for member in &self.members[list.len()..] {
                    list.push(linker.reflect_access(caller, member));
                }
            }
        }
        Ok(())
    }

    fn adapter(&self, caller: u32, id: usize, call: Call) -> Option<u32> {
        let member = &self.members[id];
        if call == Call::Invoke && member.uses_caller() {
            self.caller_adapters.get(&(caller, id as u32)).copied()
        } else {
            member.adapters.get(&call).copied()
        }
    }

    pub fn emit<R: Read + Seek>(
        &self,
        operation: Operation,
        classes: &Classes<R>,
        mut code: Vec<W<'static>>,
        defined_helper: Option<u32>,
        clone_defined_parameters: Option<u32>,
    ) -> Body {
        let layout = self.layout.unwrap();
        let locals = match operation {
            Operation::Lookup { kind, public } => {
                self.search(layout, kind, public, classes, &mut code, defined_helper);
                vec![ValType::I32, ValType::I32, PAYLOAD]
            }
            Operation::Enumerate { kind, public } => {
                self.enumerate(layout, kind, public, classes, &mut code);
                vec![ValType::I32, PAYLOAD]
            }
            Operation::RecordComponents => {
                self.records.as_ref().unwrap().emit(layout, &mut code);
                vec![ValType::I32]
            }
            Operation::Parameters => self.parameters.as_ref().unwrap().emit(
                &self.members,
                layout,
                defined_helper,
                &mut code,
            ),
            Operation::ParameterAnnotations => self
                .parameter_annotations
                .as_ref()
                .unwrap()
                .emit(layout, &mut code),
            Operation::PermittedSubclasses => {
                self.permits
                    .as_ref()
                    .unwrap()
                    .emit(layout, &mut code, defined_helper);
                vec![ValType::I32]
            }
            Operation::RecordComponent(field) => {
                let component = classes.loaded(Builtin::RecordComponent.name()).unwrap();
                code.extend(Layout::field(component, 0, field));
                Vec::new()
            }
            Operation::SetAccessible | Operation::TrySetAccessible => {
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(layout.accessible_object)),
                ]);
                code.push(if matches!(operation, Operation::SetAccessible) {
                    W::LocalGet(1)
                } else {
                    W::I32Const(1)
                });
                code.push(W::StructSet {
                    struct_type_index: layout.accessible_object,
                    field_index: ACCESSIBLE,
                });
                if matches!(operation, Operation::TrySetAccessible) {
                    code.push(W::I32Const(1));
                }
                Vec::new()
            }
            Operation::IsAccessible => {
                layout.accessible(&mut code);
                Vec::new()
            }
            Operation::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(layout.accessible_object)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                layout.member_id(&mut code);
                code.extend(Layout::field(layout.accessible_object, 1, MEMBER_ID));
                code.extend([W::I32Eq, W::Else, W::I32Const(0), W::End]);
                Vec::new()
            }
            Operation::Call(_) => unreachable!("caller-sensitive invocation must be specialized"),
            _ => {
                self.metadata(layout, operation, clone_defined_parameters, &mut code);
                vec![ValType::I32]
            }
        };
        code.push(W::End);
        Body::new(locals, code)
    }

    fn ids<R>(&self, owner: u32, kind: Kind, public: bool, classes: &Classes<R>) -> Vec<u32> {
        if !public || kind == Kind::Constructor {
            return declared_ids(&self.by_owner, owner, kind)
                .filter(|&id| !public || self.members[id as usize].access & PUBLIC != 0)
                .collect();
        }
        if kind == Kind::Field {
            let mut ids = Vec::new();
            let mut seen = BTreeSet::new();
            let mut pending = vec![owner];
            while let Some(class) = pending.pop() {
                if !seen.insert(class) {
                    continue;
                }
                ids.extend(
                    declared_ids(&self.by_owner, class, kind)
                        .filter(|&id| self.members[id as usize].access & PUBLIC != 0),
                );
                if !classes.is_interface(class) {
                    pending.extend(classes.parent(class));
                }
                pending.extend(classes.interfaces(class).iter().rev().copied());
            }
            return ids;
        }
        let mut ids = Vec::new();
        let mut seen = BTreeSet::new();
        for candidate in classes
            .ancestors(owner)
            .chain(classes.superinterfaces(owner).iter().rev().copied())
        {
            if classes.is_interface(owner) && candidate == super::classes::OBJECT {
                continue;
            }
            for id in declared_ids(&self.by_owner, candidate, kind) {
                let member = &self.members[id as usize];
                if member.access & PUBLIC != 0
                    && (candidate == owner
                        || !classes.is_interface(candidate)
                        || member.access & crate::java::classfile::STATIC == 0)
                    && seen.insert((&member.reference.name, &member.reference.descriptor))
                {
                    ids.push(id);
                }
            }
        }
        ids
    }

    fn search<R>(
        &self,
        layout: Layout,
        kind: Kind,
        public: bool,
        classes: &Classes<R>,
        code: &mut Vec<W<'static>>,
        defined_lookup: Option<u32>,
    ) {
        let input_count = if kind == Kind::Method { 3 } else { 2 };
        let (requested, length, actual) = (input_count, input_count + 1, input_count + 2);
        let parameters = if kind == Kind::Constructor { 1 } else { 2 };
        if kind != Kind::Constructor {
            code.push(W::LocalGet(1));
            exceptions::check_nonnull(code, 1, layout.null);
            code.push(W::Drop);
        }
        code.extend(Layout::field(layout.class, 0, CLASS_ID));
        code.push(W::LocalSet(requested));
        if kind == Kind::Method
            && let Some(defined_lookup) = defined_lookup
        {
            code.extend([
                W::LocalGet(requested),
                W::I32Const(crate::wasm::dynamic_class::CLASS_ID_BASE),
                W::I32GeS,
                W::LocalGet(requested),
                W::I32Const(i32::MAX),
                W::I32Ne,
                W::I32And,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(defined_lookup),
                W::Return,
                W::End,
            ]);
        }
        if kind != Kind::Field {
            code.extend([
                W::LocalGet(parameters),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Else,
                W::LocalGet(parameters),
                W::RefCastNonNull(ARRAY_HEAP),
                W::ArrayLen,
                W::LocalSet(length),
                W::End,
            ]);
        }
        let (member_class, _) = layout.member_types[kind as usize];
        for owner in 0..classes.count() {
            let ids = self.ids(owner, kind, public, classes);
            if ids.is_empty() {
                continue;
            }
            code.extend([
                W::LocalGet(requested),
                W::I32Const(owner as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            let ids = if kind == Kind::Method {
                preferred(&ids, &self.members, classes)
            } else {
                ids
            };
            for id in ids {
                let member = &self.members[id as usize];
                code.push(W::Block(BlockType::Empty));
                if kind != Kind::Field {
                    code.extend([
                        W::LocalGet(length),
                        W::I32Const(member.params.len() as i32),
                        W::I32Ne,
                        W::BrIf(0),
                    ]);
                }
                if kind != Kind::Constructor {
                    code.extend([
                        W::Call(member.name),
                        W::LocalGet(1),
                        W::Call(layout.equals),
                        W::I32Eqz,
                        W::BrIf(0),
                    ]);
                }
                for (index, param) in member.params.iter().enumerate() {
                    code.extend([
                        W::LocalGet(parameters),
                        W::RefCastNonNull(HeapType::Concrete(layout.reference_array)),
                        W::I32Const(index as i32),
                        W::ArrayGet(layout.reference_array),
                        W::LocalTee(actual),
                        W::RefIsNull,
                        W::BrIf(0),
                    ]);
                    code.extend(Layout::field(layout.class, actual, CLASS_ID));
                    code.extend([W::I32Const(param.id()), W::I32Ne, W::BrIf(0)]);
                }
                method_object(kind, member_class, id, code);
                code.extend([W::Return, W::End]);
            }
            code.push(W::End);
        }
        code.extend(exceptions::throw_new(if kind == Kind::Field {
            layout.no_field
        } else {
            layout.no_method
        }));
    }

    fn enumerate<R>(
        &self,
        layout: Layout,
        kind: Kind,
        public: bool,
        classes: &Classes<R>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend(Layout::field(layout.class, 0, CLASS_ID));
        code.push(W::LocalSet(1));
        let (member_class, array) = layout.member_types[kind as usize];
        for owner in 0..classes.count() {
            let ids = self.ids(owner, kind, public, classes);
            if ids.is_empty() {
                continue;
            }
            code.extend([
                W::LocalGet(1),
                W::I32Const(owner as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            code.extend([
                W::I32Const(ids.len() as i32),
                W::ArrayNewDefault(array),
                W::LocalSet(2),
            ]);
            for (index, &id) in ids.iter().enumerate() {
                code.extend([
                    W::LocalGet(2),
                    W::RefCastNonNull(HeapType::Concrete(array)),
                    W::I32Const(index as i32),
                ]);
                method_object(kind, member_class, id, code);
                code.push(W::ArraySet(array));
            }
            code.extend([W::LocalGet(2), W::Return, W::End]);
        }
        code.extend([W::I32Const(0), W::ArrayNewDefault(array)]);
    }

    fn metadata(
        &self,
        layout: Layout,
        operation: Operation,
        clone_defined_parameters: Option<u32>,
        code: &mut Vec<W<'static>>,
    ) {
        layout.member_id(code);
        code.push(W::LocalSet(1));
        if clone_defined_parameters.is_some() {
            defined::metadata(
                layout.member_types[Kind::Method as usize].0,
                operation,
                clone_defined_parameters,
                code,
            );
        }
        for (id, member) in self.members.iter().enumerate() {
            code.extend([
                W::LocalGet(1),
                W::I32Const(id as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            match operation {
                Operation::Name => code.push(W::Call(member.name)),
                Operation::Owner => code.push(W::Call(member.owner_mirror)),
                Operation::ReturnType => code.push(W::Call(member.result_mirror)),
                Operation::ParameterTypes => {
                    code.extend(member.param_mirrors.iter().copied().map(W::Call));
                    code.push(W::ArrayNewFixed {
                        array_type_index: layout.classes,
                        array_size: member.params.len() as u32,
                    });
                }
                Operation::Count => code.push(W::I32Const(member.params.len() as i32)),
                Operation::Hash => code.push(W::I32Const(member.hash_code())),
                Operation::Modifiers => code.push(W::I32Const(i32::from(member.access))),
                Operation::TestModifier(flag) => {
                    code.push(W::I32Const(i32::from(member.access & flag != 0)))
                }
                _ => unreachable!("method metadata operation"),
            }
            code.extend([W::Return, W::End]);
        }
        code.push(W::Unreachable);
    }
}

fn declared_ids(
    by_owner: &BTreeMap<(u32, Kind), BTreeMap<usize, u32>>,
    owner: u32,
    kind: Kind,
) -> impl Iterator<Item = u32> + Clone + '_ {
    by_owner
        .get(&(owner, kind))
        .into_iter()
        .flat_map(BTreeMap::values)
        .copied()
}

fn method_object(kind: Kind, class: u32, id: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Const(0), W::I32Const(id as i32)]);
    if kind != Kind::Field {
        code.push(W::RefNull(super::link::NULL_REF));
    }
    if kind == Kind::Method {
        code.extend(std::iter::repeat_n(W::RefNull(super::link::NULL_REF), 4));
        code.extend([W::I32Const(0), W::I32Const(0)]);
    }
    code.push(W::StructNew(class));
}

fn preferred<R>(ids: &[u32], members: &[Member], classes: &Classes<R>) -> Vec<u32> {
    let mut chosen: Vec<u32> = Vec::new();
    for &id in ids {
        let member = &members[id as usize];
        if let Some(other) = chosen.iter_mut().find(|other| {
            let other = &members[**other as usize];
            member.reference.name == other.reference.name
                && member
                    .params
                    .iter()
                    .map(|param| param.id())
                    .eq(other.params.iter().map(|param| param.id()))
        }) {
            let old = &members[*other as usize];
            if let (Type::Reference(actual), Type::Reference(previous)) =
                (member.result, old.result)
                && actual != previous
                && classes.is_assignable(actual, previous)
            {
                *other = id;
            }
        } else {
            chosen.push(id);
        }
    }
    chosen
}

pub(super) fn builtin_signatures(builtin: Builtin) -> Vec<(String, String)> {
    fn methods<'a>(signatures: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<(String, String)> {
        signatures
            .filter(|(name, _)| !name.starts_with('<'))
            .map(|(name, descriptor)| (name.into(), descriptor.into()))
            .collect()
    }
    match builtin {
        Builtin::Sam(sam) if sam == super::sam::FUNCTION => {
            return methods(
                [
                    (sam.method, sam.descriptor),
                    ("identity", super::sam::FUNCTION_FACTORY),
                ]
                .into_iter(),
            );
        }
        Builtin::Sam(sam) if sam == super::sam::COMPARATOR => {
            return methods(
                [(sam.method, sam.descriptor)]
                    .into_iter()
                    .chain(super::language::Method::signatures(builtin)),
            );
        }
        Builtin::ReflectArray => return methods(super::arrays::reflect::Method::signatures()),
        Builtin::Collections(class) => {
            return methods(collections::Method::signatures(class));
        }
        Builtin::Streams(class) => return methods(super::streams::Method::signatures(class)),
        Builtin::Compiler(class) => {
            return methods(super::compiler::Method::operation_signatures(class));
        }
        Builtin::Annotation(super::annotation::Class::Servlet(class)) => {
            return methods(class.signatures());
        }
        Builtin::Annotation(class) => {
            return methods(super::annotation::Method::operation_signatures(class));
        }
        Builtin::Generic(class) => {
            return methods(generic::types::Method::signatures(class));
        }
        Builtin::Services(class) => {
            return methods(super::services::Method::operation_signatures(class));
        }
        Builtin::Http(class) => {
            return methods(
                http::Method::signatures(class)
                    .chain(super::exceptions::ThrowableMethod::signatures(builtin)),
            );
        }
        Builtin::Concurrent(class) => {
            return methods(concurrent::Method::operation_signatures(class));
        }
        Builtin::Servlet(class) => {
            return methods(
                servlet::Method::signatures(class)
                    .chain(super::exceptions::ThrowableMethod::signatures(builtin)),
            );
        }
        Builtin::Nio(class) => return methods(super::nio::Method::signatures(class)),
        Builtin::BufferedInputStream => {
            return methods(super::resource::buffered::Method::signatures());
        }
        Builtin::File => return methods(super::filesystem::Method::signatures()),
        Builtin::NioPath(class) => {
            return methods(super::filesystem::path::Method::signatures(class));
        }
        Builtin::CommandLine(class) => {
            return methods(super::command_line::Method::operation_signatures(class));
        }
        Builtin::IoException(class) => {
            return methods(super::exceptions::io::Method::signatures(class));
        }
        Builtin::Crypto(class) => {
            return methods(
                super::crypto::Method::signatures(class)
                    .chain(super::exceptions::ThrowableMethod::signatures(builtin)),
            );
        }
        Builtin::Document(class) => {
            return methods(
                super::documents::Method::signatures(class)
                    .chain(super::exceptions::ThrowableMethod::signatures(builtin)),
            );
        }
        Builtin::Formatter(class) => {
            return methods(
                super::formatter::Method::operation_signatures(class)
                    .chain(super::exceptions::ThrowableMethod::signatures(builtin)),
            );
        }
        Builtin::PrintStream => return methods(super::print_stream::Method::signatures()),
        Builtin::StandardIo => return methods(super::standard_io::Method::signatures()),
        Builtin::Writer(class) => {
            return methods(super::writers::Method::operation_signatures(class));
        }
        Builtin::StackTraceElement => return methods(super::stack_trace::Element::signatures()),
        Builtin::LoggingLevel => return methods(super::logging::Method::signatures()),
        Builtin::Reference(class) => return methods(super::references::Method::signatures(class)),
        Builtin::Text(class) => return methods(super::text::Method::signatures(class)),
        Builtin::SecurityDomain(class) => {
            return methods(super::security_domain::Method::operation_signatures(class));
        }
        Builtin::String => return methods(super::standard::StringMethod::signatures()),
        Builtin::StringBuilder => return methods(super::builder::Method::signatures()),
        Builtin::StringBuffer => return methods(super::builder::Method::buffer_signatures()),
        Builtin::StringJoiner => return methods(super::joiner::Method::signatures()),
        Builtin::Date => return methods(super::date::Method::signatures()),
        Builtin::Calendar(class) => return methods(super::calendar::Method::signatures(class)),
        Builtin::FilterInputStream | Builtin::DigestInputStream => {
            return methods(super::resource::filter::Method::signatures(builtin));
        }
        Builtin::Class | Builtin::ClassLoader | Builtin::Thread => {
            let mut declarations = methods(super::resource::LoaderMethod::signatures(builtin));
            if builtin == Builtin::Thread {
                declarations.extend(methods(super::threads::Method::signatures()));
            }
            if builtin == Builtin::Class {
                declarations.extend(methods(generic::signatures(builtin)));
                declarations.extend(methods(
                    [
                        ("getField", "(Ljava/lang/String;)Ljava/lang/reflect/Field;"),
                        (
                            "getDeclaredField",
                            "(Ljava/lang/String;)Ljava/lang/reflect/Field;",
                        ),
                        ("getFields", "()[Ljava/lang/reflect/Field;"),
                        ("getDeclaredFields", "()[Ljava/lang/reflect/Field;"),
                        (
                            "getMethod",
                            "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
                        ),
                        (
                            "getDeclaredMethod",
                            "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
                        ),
                        ("getMethods", "()[Ljava/lang/reflect/Method;"),
                        ("getDeclaredMethods", "()[Ljava/lang/reflect/Method;"),
                        (
                            "getConstructor",
                            "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
                        ),
                        (
                            "getDeclaredConstructor",
                            "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
                        ),
                        ("getConstructors", "()[Ljava/lang/reflect/Constructor;"),
                        (
                            "getDeclaredConstructors",
                            "()[Ljava/lang/reflect/Constructor;",
                        ),
                    ]
                    .into_iter(),
                ));
                declarations.extend(methods(
                    super::annotation::declarations::ACCESSORS
                        .iter()
                        .map(|&(name, descriptor, _)| (name, descriptor)),
                ));
                declarations.push(("getEnumConstants".into(), "()[Ljava/lang/Object;".into()));
                declarations.push((
                    "getPermittedSubclasses".into(),
                    "()[Ljava/lang/Class;".into(),
                ));
                declarations.push((
                    "getRecordComponents".into(),
                    "()[Ljava/lang/reflect/RecordComponent;".into(),
                ));
            }
            return declarations;
        }
        Builtin::Field => {
            let mut declarations = methods(
                [
                    ("get", "(Ljava/lang/Object;)Ljava/lang/Object;"),
                    ("set", "(Ljava/lang/Object;Ljava/lang/Object;)V"),
                    ("getType", "()Ljava/lang/Class;"),
                    ("getDeclaringClass", "()Ljava/lang/Class;"),
                    ("getModifiers", "()I"),
                    ("getName", "()Ljava/lang/String;"),
                ]
                .into_iter()
                .chain(generic::signatures(builtin)),
            );
            for (suffix, primitive) in FIELD_PRIMITIVES {
                let descriptor = primitive.descriptor();
                declarations.push((
                    format!("get{suffix}"),
                    format!("(Ljava/lang/Object;){descriptor}"),
                ));
                declarations.push((
                    format!("set{suffix}"),
                    format!("(Ljava/lang/Object;{descriptor})V"),
                ));
            }
            return declarations;
        }
        Builtin::RecordComponent => {
            return methods(
                records::ACCESSORS
                    .into_iter()
                    .chain(
                        super::annotation::declarations::ACCESSORS
                            .iter()
                            .map(|&(name, descriptor, _)| (name, descriptor)),
                    )
                    .chain(generic::signatures(builtin)),
            );
        }
        Builtin::AccessibleObject => {
            return methods(
                super::annotation::declarations::ACCESSORS
                    .iter()
                    .map(|&(name, descriptor, _)| (name, descriptor))
                    .chain([("isAnnotationPresent", "(Ljava/lang/Class;)Z")]),
            );
        }
        Builtin::ReflectParameter => {
            return methods(
                parameters::ACCESSORS
                    .into_iter()
                    .map(|(name, descriptor, _)| (name, descriptor))
                    .chain([("accessFlags", "()Ljava/util/Set;")])
                    .chain(generic::signatures(builtin)),
            );
        }
        Builtin::Url => return methods(super::resource::UrlMethod::signatures()),
        Builtin::OutputStream => {
            return methods(super::servlet::output::Method::standard_signatures());
        }
        Builtin::UrlConnection | Builtin::ArchiveUrlConnection => {
            return methods(super::resource::UrlMethod::connection_signatures());
        }
        _ => {}
    }
    if let Builtin::Sam(sam) = builtin {
        return sam
            .parent
            .is_none()
            .then(|| (sam.method.into(), sam.descriptor.into()))
            .into_iter()
            .collect();
    }
    let signatures: &[(&str, &str)] = match builtin {
        Builtin::Executable => &[
            ("getParameters", "()[Ljava/lang/reflect/Parameter;"),
            (
                "getParameterAnnotations",
                "()[[Ljava/lang/annotation/Annotation;",
            ),
        ],
        Builtin::Method => &[
            ("getDeclaringClass", "()Ljava/lang/Class;"),
            ("getModifiers", "()I"),
            ("getName", "()Ljava/lang/String;"),
            ("getParameterCount", "()I"),
            ("getParameterTypes", "()[Ljava/lang/Class;"),
            ("getReturnType", "()Ljava/lang/Class;"),
            ("hashCode", "()I"),
            ("getDefaultValue", "()Ljava/lang/Object;"),
            ("isBridge", "()Z"),
            ("isSynthetic", "()Z"),
            ("isVarArgs", "()Z"),
            (
                "invoke",
                "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
            ),
        ],
        Builtin::ReflectConstructor => &[
            ("getDeclaringClass", "()Ljava/lang/Class;"),
            ("getModifiers", "()I"),
            ("getName", "()Ljava/lang/String;"),
            ("getParameterCount", "()I"),
            ("getParameterTypes", "()[Ljava/lang/Class;"),
            ("hashCode", "()I"),
            ("isSynthetic", "()Z"),
            ("isVarArgs", "()Z"),
            ("newInstance", "([Ljava/lang/Object;)Ljava/lang/Object;"),
        ],
        Builtin::Object => &[
            ("clone", "()Ljava/lang/Object;"),
            ("equals", "(Ljava/lang/Object;)Z"),
            ("getClass", "()Ljava/lang/Class;"),
            ("hashCode", "()I"),
            ("toString", "()Ljava/lang/String;"),
        ],
        Builtin::Enum => &[
            ("name", "()Ljava/lang/String;"),
            ("toString", "()Ljava/lang/String;"),
            ("ordinal", "()I"),
            ("getDeclaringClass", "()Ljava/lang/Class;"),
            ("compareTo", "(Ljava/lang/Enum;)I"),
            ("compareTo", "(Ljava/lang/Object;)I"),
            (
                "valueOf",
                "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;",
            ),
        ],
        Builtin::Record => &[
            ("equals", "(Ljava/lang/Object;)Z"),
            ("hashCode", "()I"),
            ("toString", "()Ljava/lang/String;"),
        ],
        Builtin::Language(super::language::Class::CharSequence) => {
            super::language::CHAR_SEQUENCE_METHODS
        }
        Builtin::System => &[
            ("gc", "()V"),
            ("exit", "(I)V"),
            ("setIn", "(Ljava/io/InputStream;)V"),
            ("setOut", "(Ljava/io/PrintStream;)V"),
            ("setErr", "(Ljava/io/PrintStream;)V"),
            ("currentTimeMillis", "()J"),
            ("nanoTime", "()J"),
        ],
        Builtin::Closeable | Builtin::AutoCloseable => &[("close", "()V")],
        Builtin::Flushable => &[("flush", "()V")],
        Builtin::InputStream | Builtin::ArchiveInputStream => &[
            ("read", "()I"),
            ("read", "([B)I"),
            ("read", "([BII)I"),
            ("readAllBytes", "()[B"),
            ("readNBytes", "(I)[B"),
            ("readNBytes", "([BII)I"),
            ("available", "()I"),
            ("skip", "(J)J"),
            ("skipNBytes", "(J)V"),
            ("close", "()V"),
            ("mark", "(I)V"),
            ("markSupported", "()Z"),
            ("reset", "()V"),
        ],
        Builtin::Wrapper(_) | Builtin::Number => &[
            ("intValue", "()I"),
            ("longValue", "()J"),
            ("floatValue", "()F"),
            ("doubleValue", "()D"),
            ("byteValue", "()B"),
            ("shortValue", "()S"),
            ("booleanValue", "()Z"),
            ("charValue", "()C"),
        ],
        _ => &[],
    };
    let mut methods = methods(
        signatures
            .iter()
            .copied()
            .chain(generic::signatures(builtin))
            .chain(super::language::Method::signatures(builtin))
            .chain(
                super::annotation::declarations::ACCESSORS
                    .iter()
                    .filter_map(|&(name, descriptor, _)| match builtin {
                        Builtin::Language(super::language::Class::Package) => {
                            Some((name, descriptor))
                        }
                        Builtin::Language(super::language::Class::Module)
                            if matches!(
                                name,
                                "getAnnotation" | "getAnnotations" | "getDeclaredAnnotations"
                            ) =>
                        {
                            Some((name, descriptor))
                        }
                        _ => None,
                    }),
            )
            .chain(super::exceptions::ThrowableMethod::signatures(builtin)),
    );
    if builtin == Builtin::Language(super::language::Class::Package) {
        methods.push(("isAnnotationPresent".into(), "(Ljava/lang/Class;)Z".into()));
    }
    if let Builtin::Wrapper(primitive) = builtin
        && primitive.value().is_some()
    {
        methods.push(("valueOf".into(), primitive.factory_descriptor()));
        methods.push(("hashCode".into(), format!("({})I", primitive.descriptor())));
        methods.push((
            "toString".into(),
            format!("({})Ljava/lang/String;", primitive.descriptor()),
        ));
        if matches!(primitive, Primitive::Int | Primitive::Long) {
            methods.push((
                "toHexString".into(),
                format!("({})Ljava/lang/String;", primitive.descriptor()),
            ));
        }
        let named_conversions: &[(&str, &str)] = match primitive {
            Primitive::Int => &[
                ("parseInt", "(Ljava/lang/String;)I"),
                ("parseInt", "(Ljava/lang/String;I)I"),
            ],
            Primitive::Long => &[
                ("parseLong", "(Ljava/lang/String;)J"),
                ("parseLong", "(Ljava/lang/String;I)J"),
                ("sum", "(JJ)J"),
                ("min", "(JJ)J"),
                ("max", "(JJ)J"),
            ],
            Primitive::Boolean => &[
                ("parseBoolean", "(Ljava/lang/String;)Z"),
                ("valueOf", "(Ljava/lang/String;)Ljava/lang/Boolean;"),
            ],
            Primitive::Float => &[
                ("parseFloat", "(Ljava/lang/String;)F"),
                ("floatToIntBits", "(F)I"),
                ("floatToRawIntBits", "(F)I"),
                ("intBitsToFloat", "(I)F"),
                ("isFinite", "(F)Z"),
                ("isInfinite", "(F)Z"),
                ("isInfinite", "()Z"),
                ("isNaN", "(F)Z"),
                ("isNaN", "()Z"),
            ],
            Primitive::Double => &[
                ("parseDouble", "(Ljava/lang/String;)D"),
                ("doubleToLongBits", "(D)J"),
                ("doubleToRawLongBits", "(D)J"),
                ("longBitsToDouble", "(J)D"),
                ("isFinite", "(D)Z"),
                ("isInfinite", "(D)Z"),
                ("isInfinite", "()Z"),
                ("isNaN", "(D)Z"),
                ("isNaN", "()Z"),
            ],
            _ => &[],
        };
        methods.extend(
            named_conversions
                .iter()
                .map(|&(name, descriptor)| (name.into(), descriptor.into())),
        );
        methods.extend(
            super::boxing::bits::Operation::signatures(primitive)
                .map(|(name, descriptor)| (name.into(), descriptor.into())),
        );
        methods.push(("equals".into(), "(Ljava/lang/Object;)Z".into()));
    }
    methods
}
