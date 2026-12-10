//! Class and member linkage for archive entry points.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    io::{Read, Seek},
};

use anyhow::{Context, Result, bail, ensure};
use wasm_encoder::{
    AbstractHeapType, BlockType, CodeSection, ConstExpr, CustomSection, DataCountSection,
    ElementSection, Elements, EntityType, ExportKind, ExportSection, FunctionSection,
    GlobalSection, GlobalType, HeapType, ImportSection, Instruction as W, Module, RefType,
    TableSection, TableType, TagKind, TagSection, TagType, TypeSection, ValType,
};

use crate::java::{
    JavaVersion,
    binary_archive::{BinaryArchive, Kind},
    classfile::{
        ABSTRACT, ENUM, FINAL, FieldRef, Literal, MethodRef, NATIVE, PRIVATE, PROTECTED, PUBLIC,
        STATIC, SYNCHRONIZED,
    },
};
use crate::wasm::{
    archive_runtime::{self, Import},
    dynamic_class,
};

use super::{
    Body, Signature, Value,
    annotation::{
        declarations as annotation_declarations, instances, queries as annotation_queries,
    },
    arrays::{
        ArrayCopy, Component, DynamicArrays, Helper as ArrayHelper, RuntimeArrayTypes, TypeTests,
    },
    body::Emission,
    boxing::Primitive,
    classes::{Classes, NestHostFailure, OBJECT, package},
    collections::{self, resource_bundle::load as bundles},
    command::{self, Launch},
    concat, concurrent,
    data::{PassiveData, TextData},
    declarations::{object_constant_access, object_constant_declared_type, object_constants},
    enums,
    exceptions::{self, Builtin, BuiltinMethod, LinkageFailure, PAYLOAD, TAG},
    field_type, lambda, lower,
    platform::{self, NamedModule},
    proxy, record,
    reflection::{self, Call, Hint, Kind as MemberKind, Member, Operation, Registry, generic},
    resource::{
        self, Table, object_input::graph as object_graph, object_output::graph as output_graph,
    },
    services,
    servlet::{self, deployment},
    stack_trace, standard, streams,
    threads::{self, scheduler, shutdown},
};

mod batches;
mod class_names;
mod final_methods;
mod validation;

use batches::Batches;

pub(super) const CLASS_INITIALIZER: &str = "<clinit>";
pub(super) const CONSTRUCTOR: &str = "<init>";

#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) enum PackageLocation {
    Platform,
    ClassPath,
    Module(usize),
}

#[derive(Clone, Eq, Hash, PartialEq)]
struct PackageKey {
    name: String,
    loader: u8,
    location: PackageLocation,
}

#[derive(Clone, Eq, Hash, PartialEq)]
enum Task {
    Method(MethodRef),
    AnnotationInvoke(u32, instances::Method),
    ProxyInvoke(u32, u32, MethodRef),
    ProxyMethodObject,
    ProxyConstructor(u32),
    EmptyAnnotations,
    RepeatableAnnotations,
    DeclarationAnnotations(annotation_declarations::Source),
    QueryAnnotation(annotation_queries::Query),
    GenericQuery(generic::Query),
    GenericQueryPage(generic::Query, u32),
    ParameterPage(u32),
    ParameterAnnotationPage(u32),
    EnclosingExecutable(MemberKind),
    DefinedEnclosingExecutable(MemberKind),
    LinkedFinalMethods,
    FormatLocale,
    ServletTrailerSupplier,
    ServletAllow,
    FieldUpdaterAccess(u32),
    FieldUpdaterFactory(concurrent::field_updater::Kind, u32, u32, u32),
    MonitorBody(MethodRef),
    Monitor(super::monitor::Operation),
    MonitorAcquisitionDepth,
    ManagementThreadSnapshot,
    LinkedClassCount,
    ThreadContention(threads::contention::Action),
    MonitorContention,
    Thread(scheduler::Operation),
    LockQueue(super::concurrent::locks::queue::Operation),
    Reference(super::references::Helper),
    Initialize(u32),
    RegisterFinalizable,
    SaveInitializationError,
    Virtual(VirtualCall),
    VarHandleAccess(MethodRef),
    VarHandleFind(bool, u32),
    VarHandleFieldSearch(u32),
    VarHandleNestmates,
    Array(ArrayHelper),
    ArrayCopy,
    CharBuffer(super::nio::char_buffer::Helper),
    FillInputBuffer,
    Import(Import),
    Start(Launch),
    Main(Launch),
    ScheduleMain(u32),
    Literal(Vec<u16>),
    MethodType(super::language::method_type::Constant),
    MethodHandlesLookup(u32),
    InternMethodType,
    CreateMethodType,
    RenderMethodType(bool),
    DynamicConstant(u32, u16),
    CopyConstantFailure,
    ResourceSearch,
    ResourceUrlByAddress,
    NativeUrlConstructor,
    UrlHandlerLookup,
    ModuleResourceEntry,
    ModuleResourceAllowed,
    ModuleResourceNames,
    ScopedResource(resource::module::Access, i32),
    Resources(resource::Lookup),
    Mirror(u32),
    ClassPackage,
    Package(PackageKey, Option<usize>),
    LoaderPackageMap,
    RegisterLoaderPackage,
    DefinedClassPackage,
    CallerPackageQuery(resource::packages::CallerQuery, u8),
    BootstrapPackageQuery(resource::packages::CallerQuery),
    ProtectionDomain(
        u8,
        Option<String>,
        Option<super::security_domain::SignerChains>,
    ),
    ArchiveCodeSigners(super::security_domain::SignerChains),
    Loader(u8),
    LoaderParallelStatus,
    LoaderRegisterParallel(u32),
    LoaderRecordInitiation,
    NamedModule(NamedModule),
    ArchiveModule(usize),
    ModuleGraph(super::language::layer::View, bool),
    ModuleGraphLookup(super::language::layer::View),
    ResolvedModule(String),
    ModuleMetadataLookup(super::language::module_metadata::Kind),
    ModuleMetadata(super::language::module_metadata::Kind, String),
    CurrentThread,
    MainThread,
    ThreadGroupRoot(bool),
    VirtualThreadGroup,
    RuntimeVersion,
    RuntimeInstance,
    GuestExit,
    ResolveClass,
    ResolveClassPage(u32),
    ForName(u8),
    ForNameWithoutInitialization,
    ForNameLiteral(u8, u32),
    ForNameAbsent(u8),
    ForNameSet(u8, Vec<u32>),
    ServiceLoad(u32, services::LoaderChoice),
    JdbcDriverManager(u8, super::sql::manager::drivers::Operation),
    ServiceAccess(u32),
    ArrayClass,
    InitializeMirror,
    SerializationLookup,
    SerializationLookupPage(i32),
    SerializationFactory(resource::serialization::Target),
    NormalizeSerialPersistentFields,
    SerializationHook(resource::serialization::hooks::Kind),
    SerializationHookTarget(resource::serialization::hooks::Kind, u32),
    ObjectGraph(object_graph::Helper),
    ObjectGraphFactory(u32, u32),
    ObjectGraphField(u32, u32),
    ObjectGraphRecord(u32),
    ObjectInputCallback(u32),
    ObjectOutputGraph(output_graph::Helper),
    ObjectOutputFactory(u32),
    ObjectOutputDescriptor(resource::serialization::Target),
    ObjectOutputFields(u32),
    ObjectOutputDefaultFields(u32),
    ClassAssignable,
    DefinedClassAssignable,
    DefinedPermittedSubclasses,
    SealedSubtypeAllowed,
    AnnotationMetadata,
    DynamicAnnotationMetadata,
    ClassNewInstance(u32),
    PrimitiveMirror(Primitive),
    LookupDefinedMethod(bool),
    ReflectMissingExecutable,
    ReadDefinedParameters,
    ScopedReflectLookup(MethodRef),
    VerifyReflectClass,
    InvokeDefinedMethod,
    InitializeDefinedClass,
    UnboxDefinedArgument,
    ReflectInvoke(u32, Call),
    ReflectRoute(Call),
    ReflectRoutePage(Call, u32),
    ReflectOverride(u32, bool),
    ReflectHelper(reflection::InvokeHelper),
    ReflectAdapter(u32, Call),
    NestHostFailure(NestHostFailure),
    MissingClassCause {
        legacy_symbol: Option<(u32, String)>,
        missing: String,
    },
    ReflectCallerAdapter(u32, u32),
    Dynamic(u32, u16),
    LambdaInvoke(u32, usize),
    IntegralChars,
    ConcatStrings(u32),
    BitSetHelper(collections::BitSetHelper),
    ListHelper(collections::ListHelper),
    TreeSetHelper(collections::TreeSetHelper, bool),
    DequeHelper(collections::DequeHelper),
    StreamHelper(streams::Helper),
    MapHelper(collections::map::Helper),
    EnumMapNull,
    BundleRequest(bundles::Scope, bundles::Request),
    BundleCandidate(bundles::Scope),
    BundlePath(bundles::Scope),
    BundleFactory(bundles::Source, u32),
    Services(services::Helper),
    StackCapture(stack_trace::Capture),
    StackPrint(stack_trace::Sink),
    FutureRefresh,
    FutureSupport(concurrent::stages::Support),
    HttpUpload(super::http::upload::Support),
    DomNode,
    Servlet(deployment::Phase),
}

#[derive(Clone, Eq, Hash, PartialEq)]
struct VirtualCall {
    receiver: u32,
    method: MethodRef,
}

#[derive(Clone)]
struct MethodSlot {
    owner: u32,
    access: u16,
    method: MethodRef,
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
enum DispatchTarget {
    Method(u32),
    Exception(u32),
}

enum ForNameCandidate {
    Linked(u32),
    Absent,
}

pub(super) struct FieldSlot {
    pub owner: u32,
    pub index: u32,
    pub kind: Value,
    pub receiver: u32,
    pub is_final: bool,
}

#[derive(Clone, Copy)]
struct ClassName {
    hash: u32,
    literal: u32,
    scope: u8,
    mirror: Option<u32>,
}

pub(super) struct Linker<R> {
    pub classes: Classes<R>,
    queue: Vec<Task>,
    indices: HashMap<Task, u32>,
    literal_name_sets: Vec<Vec<u32>>,
    signatures: HashMap<String, Signature>,
    globals: Vec<Value>,
    fields: HashMap<FieldRef, u32>,
    finalizer_owner: Option<u32>,
    allocated: BTreeSet<u32>,
    implementations: HashMap<VirtualCall, BTreeMap<u32, DispatchTarget>>,
    uses_exceptions: bool,
    identity_counter: Option<u32>,
    monitors: Option<u32>,
    thread_contention_globals: Option<threads::contention::Globals>,
    thread_globals: Option<scheduler::Globals>,
    shutdown_globals: Option<shutdown::Globals>,
    thread_scheduling: bool,
    command_status: Option<u32>,
    dynamic_arrays: Option<DynamicArrays>,
    loader_parallel_flags: BTreeMap<u32, u32>,
    known_levels: Option<u32>,
    logging_registry: Option<super::logging::jul::logger::Registry>,
    system_policy: Option<u32>,
    log_record_sequence: Option<u32>,
    verification_failures: HashMap<u32, VerificationFailure>,
    checked_catch_dependencies: HashSet<u32>,
    data: PassiveData,
    streams: [Option<u32>; 2],
    streams_initialized: Option<u32>,
    standard_input: Option<resource::buffered::InputField>,
    standard_line_input: Option<u32>,
    ssl_default: Option<u32>,
    jdbc_settings: Option<super::sql::manager::Settings>,
    proxy_default: Option<(u32, u32)>,
    url_connection_default_caching: Option<u32>,
    url_connection_protocol_caching: Option<u32>,
    authenticator_default: Option<u32>,
    default_locale: Option<u32>,
    default_charset: Option<u32>,
    format_locale: Option<u32>,
    display_locale: Option<u32>,
    filesystem_singletons: [Option<u32>; 4],
    loading_filesystem_providers: Option<u32>,
    bundle_catalogues: HashMap<bundles::Scope, Vec<bundles::Entry>>,
    resource_table: Option<Table>,
    pub(super) web_payload: Option<u32>,
    service_catalogue: Option<services::Catalogue>,
    trace_layout: Option<stack_trace::CaptureLayout>,
    monitor_snapshots: bool,
    synchronizer_tracking: Option<u32>,
    object_class: bool,
    mirrors: BTreeMap<u32, u32>,
    class_lookup: bool,
    runtime_class_definition: bool,
    classpath_scanned: bool,
    unlinked_class_names: Vec<ClassName>,
    class_names: BTreeMap<u32, ClassName>,
    mirror_initializers: BTreeMap<u32, u32>,
    sealed_subtype_names: BTreeMap<u32, Vec<u32>>,
    enum_lookup: Option<enums::Lookup>,
    nest_failure_states: HashMap<String, u32>,
    reflection: Registry,
    reflection_permissions: BTreeMap<u32, u32>,
    pub(super) annotation_instances: instances::Instances,
    proxies: proxy::Plan,
    proxy_method_slots: HashMap<(u32, u32), u32>,
    declaration_annotations: Option<annotation_declarations::Declarations>,
    class_packages: BTreeMap<u32, Option<u32>>,
    package_objects: HashMap<PackageKey, u32>,
    package_registrations: BTreeMap<u32, Option<u32>>,
    generic_queries: generic::Plan,
    lambdas: HashMap<u32, lambda::Lambda>,
    servlet: Option<deployment::Plan>,
    servlet_default_locale: Option<(u32, u32)>,
}

impl<R: Read + Seek> Linker<R> {
    fn new(archive: BinaryArchive<R>, target: JavaVersion, preview: bool) -> Self {
        Self {
            classes: Classes::new(archive, target, preview),
            queue: Vec::new(),
            indices: HashMap::new(),
            literal_name_sets: Vec::new(),
            signatures: HashMap::new(),
            globals: Vec::new(),
            fields: HashMap::new(),
            finalizer_owner: None,
            allocated: BTreeSet::new(),
            implementations: HashMap::new(),
            uses_exceptions: false,
            identity_counter: None,
            monitors: None,
            thread_contention_globals: None,
            thread_globals: None,
            shutdown_globals: None,
            thread_scheduling: false,
            command_status: None,
            dynamic_arrays: None,
            loader_parallel_flags: BTreeMap::new(),
            known_levels: None,
            logging_registry: None,
            system_policy: None,
            log_record_sequence: None,
            verification_failures: HashMap::new(),
            checked_catch_dependencies: HashSet::new(),
            data: PassiveData::default(),
            streams: [None; 2],
            streams_initialized: None,
            standard_input: None,
            standard_line_input: None,
            ssl_default: None,
            jdbc_settings: None,
            proxy_default: None,
            url_connection_default_caching: None,
            url_connection_protocol_caching: None,
            authenticator_default: None,
            default_locale: None,
            default_charset: None,
            format_locale: None,
            display_locale: None,
            filesystem_singletons: [None; 4],
            loading_filesystem_providers: None,
            bundle_catalogues: HashMap::new(),
            resource_table: None,
            web_payload: None,
            service_catalogue: None,
            trace_layout: None,
            monitor_snapshots: false,
            synchronizer_tracking: None,
            object_class: false,
            mirrors: BTreeMap::new(),
            class_lookup: false,
            runtime_class_definition: false,
            classpath_scanned: false,
            unlinked_class_names: Vec::new(),
            class_names: BTreeMap::new(),
            mirror_initializers: BTreeMap::new(),
            sealed_subtype_names: BTreeMap::new(),
            enum_lookup: None,
            nest_failure_states: HashMap::new(),
            reflection: Registry::default(),
            reflection_permissions: BTreeMap::new(),
            annotation_instances: instances::Instances::default(),
            proxies: proxy::Plan::default(),
            proxy_method_slots: HashMap::new(),
            declaration_annotations: None,
            class_packages: BTreeMap::new(),
            package_objects: HashMap::new(),
            package_registrations: BTreeMap::new(),
            generic_queries: generic::Plan::default(),
            lambdas: HashMap::new(),
            servlet: None,
            servlet_default_locale: None,
        }
    }

    fn request(&mut self, task: Task) -> u32 {
        *self.indices.entry(task.clone()).or_insert_with(|| {
            let index = self.queue.len() as u32;
            self.queue.push(task);
            index
        })
    }

    pub fn initialize(&mut self, class: u32) -> u32 {
        self.request(Task::Initialize(class))
    }

    fn verification_failure(&mut self, class: u32, name: &str) -> VerificationFailure {
        if let Some(&failure) = self.verification_failures.get(&class) {
            return failure;
        }
        let failure = VerificationFailure {
            exception: self.exception(Builtin::NoClassDefFoundError),
            message: concat::word(name, self),
            cause: self.request(Task::MissingClassCause {
                legacy_symbol: None,
                missing: name.into(),
            }),
        };
        self.verification_failures.insert(class, failure);
        failure
    }

    fn check_catch_dependencies(&mut self, class: u32) {
        if !self.checked_catch_dependencies.insert(class) {
            return;
        }
        let mut pending = vec![class];
        let mut parent = self.classes.parent(class);
        while let Some(class) = parent {
            if !self.checked_catch_dependencies.insert(class) {
                break;
            }
            pending.push(class);
            parent = self.classes.parent(class);
        }
        let mut inherited =
            parent.and_then(|class| self.verification_failures.get(&class).copied());
        for class in pending.into_iter().rev() {
            if let Some(failure) = inherited {
                self.verification_failures.entry(class).or_insert(failure);
            } else if let Some(file) = self.classes.file(class) {
                let caught = file
                    .methods
                    .iter()
                    .filter_map(|method| method.code.as_ref())
                    .flat_map(|code| &code.handlers)
                    .filter_map(|handler| handler.class.as_deref());
                for name in caught {
                    if self.classes.loaded(name).is_some() {
                        continue;
                    }
                    // Loading a missing handler type is a verification error for the owner.
                    // A Class mirror can still exist until linking is requested at run time.
                    if let Err(error) = self.classes.load(name)
                        && let Some(missing) = missing_catch_class(&error)
                    {
                        inherited = Some(self.verification_failure(class, missing));
                        break;
                    }
                }
            }
        }
    }

    pub fn enable_runtime_class_definition(&mut self) {
        self.runtime_class_definition = true;
    }

    pub fn annotation_metadata(&mut self) -> u32 {
        self.request(Task::AnnotationMetadata)
    }

    pub fn monitor(&mut self, operation: super::monitor::Operation) -> u32 {
        self.request(Task::Monitor(operation))
    }

    pub(super) fn monitor_acquisition_depth(&mut self) -> u32 {
        self.request(Task::MonitorAcquisitionDepth)
    }

    pub(super) fn management_thread_snapshot(&mut self) -> u32 {
        self.request(Task::ManagementThreadSnapshot)
    }

    pub(super) fn linked_class_count(&mut self) -> u32 {
        self.request(Task::LinkedClassCount)
    }

    pub(super) fn enable_monitor_snapshots(&mut self) -> Result<stack_trace::CaptureLayout> {
        self.monitor_snapshots = true;
        self.enable_stack_traces()
    }

    pub fn synchronizer_tracking(&mut self) -> u32 {
        *self.synchronizer_tracking.get_or_insert_with(|| {
            let index = self.globals.len() as u32;
            self.globals.push(Value::Int);
            index
        })
    }

    pub fn thread_op(&mut self, operation: scheduler::Operation) -> u32 {
        self.thread_scheduling = true;
        self.request(Task::Thread(operation))
    }

    pub(super) fn thread_cpu_schedule(&self) -> Option<u32> {
        self.indices
            .get(&Task::Import(Import::ThreadCpuSchedule))
            .copied()
    }

    pub(super) fn thread_contention(&mut self, action: threads::contention::Action) -> u32 {
        self.request(Task::ThreadContention(action))
    }

    pub(super) fn thread_contention_globals(&mut self) -> threads::contention::Globals {
        if let Some(globals) = self.thread_contention_globals {
            return globals;
        }
        let globals = threads::contention::Globals::new(self);
        self.thread_contention_globals = Some(globals);
        globals
    }

    pub fn lock_queue(&mut self, operation: super::concurrent::locks::queue::Operation) -> u32 {
        self.request(Task::LockQueue(operation))
    }

    pub fn thread_globals(&mut self) -> scheduler::Globals {
        if let Some(globals) = self.thread_globals {
            return globals;
        }
        let globals = scheduler::Globals::new(self);
        self.thread_globals = Some(globals);
        globals
    }

    pub fn shutdown_globals(&mut self) -> shutdown::Globals {
        if let Some(globals) = self.shutdown_globals {
            return globals;
        }
        let status = self.command_status();
        let globals = shutdown::Globals::new(self, status);
        self.shutdown_globals = Some(globals);
        globals
    }

    pub fn guest_exit(&mut self) -> u32 {
        self.request(Task::GuestExit)
    }

    pub fn runtime_instance(&mut self) -> u32 {
        self.request(Task::RuntimeInstance)
    }

    fn command_status(&mut self) -> u32 {
        if let Some(status) = self.command_status {
            return status;
        }
        let status = self.global(Value::Int);
        self.command_status = Some(status);
        status
    }

    pub fn monitor_contention(&mut self) -> u32 {
        self.request(Task::MonitorContention)
    }

    pub fn reference(&mut self, operation: super::references::Helper) -> u32 {
        self.request(Task::Reference(operation))
    }

    pub fn monitor_table(&mut self) -> u32 {
        if let Some(index) = self.monitors {
            return index;
        }
        let entry = self.classes.load_builtin(Builtin::MonitorEntry);
        let index = self.global(Value::Ref(entry));
        self.monitors = Some(index);
        index
    }

    pub fn known_levels(&mut self) -> u32 {
        if let Some(index) = self.known_levels {
            return index;
        }
        let class = self.classes.load_builtin(Builtin::LoggingLevel);
        let index = self.global(Value::Ref(class));
        self.known_levels = Some(index);
        index
    }

    pub fn logging_registry(&mut self) -> super::logging::jul::logger::Registry {
        if let Some(registry) = self.logging_registry {
            return registry;
        }
        let registry = super::logging::jul::logger::Registry::new(self);
        self.logging_registry = Some(registry);
        registry
    }

    pub(super) fn system_policy(&mut self) -> u32 {
        if let Some(policy) = self.system_policy {
            return policy;
        }
        let class = self
            .classes
            .load_builtin(super::security_domain::Class::Policy.builtin());
        let policy = self.global(Value::Ref(class));
        self.system_policy = Some(policy);
        policy
    }

    pub fn log_record_sequence(&mut self) -> u32 {
        if let Some(sequence) = self.log_record_sequence {
            return sequence;
        }
        let sequence = self.global(Value::Long);
        self.log_record_sequence = Some(sequence);
        sequence
    }

    pub fn archive_bundle(&mut self) -> u32 {
        self.request(Task::BundleRequest(
            bundles::Scope::Archive,
            bundles::Request::Default,
        ))
    }

    pub fn runtime_version(&mut self) -> u32 {
        self.request(Task::RuntimeVersion)
    }

    pub fn import(&mut self, import: Import) -> u32 {
        self.request(Task::Import(import))
    }

    pub(super) fn finalizer_owner(&mut self) -> u32 {
        if let Some(owner) = self.finalizer_owner {
            return owner;
        }
        let owner = self.global(Value::Long);
        self.finalizer_owner = Some(owner);
        owner
    }

    pub fn future_refresh(&mut self) -> u32 {
        self.request(Task::FutureRefresh)
    }

    pub fn future_support(&mut self, support: concurrent::stages::Support) -> u32 {
        self.request(Task::FutureSupport(support))
    }

    pub fn http_upload(&mut self, support: super::http::upload::Support) -> u32 {
        self.request(Task::HttpUpload(support))
    }

    pub fn dom_node(&mut self) -> u32 {
        self.request(Task::DomNode)
    }

    pub fn continue_filters(&mut self) -> Result<u32> {
        ensure!(
            self.servlet
                .as_ref()
                .is_some_and(deployment::Plan::has_filters),
            "FilterChain requires a deployment with registered filters"
        );
        Ok(self.request(Task::Servlet(deployment::Phase::Continue)))
    }

    pub fn servlet_phase(&mut self, phase: deployment::Phase) -> u32 {
        self.request(Task::Servlet(phase))
    }

    pub(super) fn servlet_trailer_supplier(&mut self) -> u32 {
        self.request(Task::ServletTrailerSupplier)
    }

    pub(super) fn servlet_allow(&mut self) -> u32 {
        self.request(Task::ServletAllow)
    }

    pub(super) fn servlet_default_locale(&mut self, class: u32) -> Result<u32> {
        if let Some((global, _)) = self.servlet_default_locale {
            return Ok(global);
        }
        let getter = self.call(
            class,
            &MethodRef {
                class: "java/util/Locale".into(),
                name: "getDefault".into(),
                descriptor: "()Ljava/util/Locale;".into(),
            },
            false,
        )?;
        let locale = self.classes.load("java/util/Locale")?;
        let global = self.global(Value::Ref(locale));
        self.servlet_default_locale = Some((global, getter));
        Ok(global)
    }

    pub fn has_servlet_error_pages(&self) -> bool {
        self.servlet
            .as_ref()
            .is_some_and(deployment::Plan::has_errors)
    }

    pub fn notify_servlet_attribute(&mut self, scope: servlet::Scope) -> Option<u32> {
        self.servlet
            .as_ref()
            .is_some_and(|plan| plan.has_attribute_listeners(scope))
            .then(|| self.servlet_phase(deployment::Phase::AttributeChange(scope)))
    }

    pub fn session_event(&mut self, phase: deployment::Phase) -> Option<u32> {
        self.servlet
            .as_ref()
            .is_some_and(|plan| plan.has_session_event(phase))
            .then(|| self.servlet_phase(phase))
    }

    pub fn dynamic_call(&mut self, owner: u32, index: u16) -> Result<(Signature, u32)> {
        let file = self
            .classes
            .file(owner)
            .context("missing invokedynamic caller")?;
        let site = file.dynamic_call(index)?;
        if lambda::is_bootstrap(&site) {
            lambda::check_bootstrap(&site)?;
        } else if record::is_bootstrap(&site) {
            record::check_bootstrap(&site)?;
        } else if super::switch::is_bootstrap(&site) {
            super::switch::check_bootstrap(&site)?;
        } else {
            concat::check_bootstrap(&site)?;
        }
        let signature = self.signature(&site.descriptor)?;
        Ok((signature, self.request(Task::Dynamic(owner, index))))
    }

    pub fn dynamic_constant(&mut self, owner: u32, index: u16) -> Result<(Value, u32)> {
        let file = self
            .classes
            .file(owner)
            .context("missing dynamic constant caller")?;
        let site = file
            .dynamic_constant(index)?
            .context("expected a dynamic constant")?;
        let kind = field_type(&site.descriptor, |name| self.classes.load(name))?;
        Ok((kind, self.request(Task::DynamicConstant(owner, index))))
    }

    pub fn method_type_constant(&mut self, owner: u32, descriptor: &str) -> Result<u32> {
        let signature = super::language::method_type::Constant::resolve(owner, descriptor, self)?;
        Ok(self.request(Task::MethodType(signature)))
    }

    pub fn intern_method_type(&mut self) -> u32 {
        self.request(Task::InternMethodType)
    }

    pub fn create_method_type(&mut self) -> u32 {
        self.request(Task::CreateMethodType)
    }

    pub fn render_method_type(&mut self, descriptor: bool) -> u32 {
        self.request(Task::RenderMethodType(descriptor))
    }

    pub fn constant_handle_owner(
        &mut self,
        owner: u32,
        target: &MethodRef,
        interface: bool,
    ) -> Result<(u32, bool)> {
        let class = self.method_owner(owner, target, interface)?;
        let method = self.find_method(class, target, target.name == CONSTRUCTOR)?;
        Ok((class, method.access & crate::java::classfile::VARARGS != 0))
    }

    pub fn copy_constant_failure(&mut self) -> u32 {
        self.request(Task::CopyConstantFailure)
    }

    pub fn register_lambda(&mut self, class: u32, lambda: lambda::Lambda) {
        self.allocated.insert(class);
        self.lambdas.insert(class, lambda);
    }

    pub fn register_annotation_instance(&mut self, class: u32) {
        self.allocated.insert(class);
    }

    pub fn empty_annotations(&mut self) -> u32 {
        self.request(Task::EmptyAnnotations)
    }

    pub fn repeatable_annotations(&mut self) -> u32 {
        self.request(Task::RepeatableAnnotations)
    }

    pub fn declaration_annotations(&mut self, source: annotation_declarations::Source) -> u32 {
        self.request(Task::DeclarationAnnotations(source))
    }

    pub fn query_annotation(&mut self, query: annotation_queries::Query) -> u32 {
        self.request(Task::QueryAnnotation(query))
    }

    pub fn generic_query(&mut self, query: generic::Query) -> u32 {
        self.request(Task::GenericQuery(query))
    }

    pub fn enclosing_executable(&mut self, kind: MemberKind) -> u32 {
        self.request(Task::EnclosingExecutable(kind))
    }

    pub fn lambda_initializer(&mut self, class: u32) -> Option<u32> {
        (!self.default_interfaces(class).is_empty()).then(|| self.initialize(class))
    }

    pub fn check_lambda_interface(
        &self,
        from: u32,
        class: u32,
        sam: Option<(&str, &str)>,
    ) -> Result<()> {
        self.check_class_access(from, class)?;
        ensure!(
            self.classes.is_interface(class),
            "{} is not an interface",
            self.classes.name(class)
        );
        if let Some((name, descriptor)) = sam {
            let method = self.find_method(
                class,
                &MethodRef {
                    class: self.classes.name(class).into(),
                    name: name.into(),
                    descriptor: descriptor.into(),
                },
                false,
            )?;
            ensure!(
                method.access & (PUBLIC | STATIC) == PUBLIC,
                "invalid lambda interface method"
            );
        }
        Ok(())
    }

    pub fn bit_set_helper(&mut self, helper: collections::BitSetHelper) -> u32 {
        self.request(Task::BitSetHelper(helper))
    }

    pub fn list_helper(&mut self, helper: collections::ListHelper) -> u32 {
        self.request(Task::ListHelper(helper))
    }

    pub fn tree_set_helper(&mut self, helper: collections::TreeSetHelper) -> u32 {
        self.request(Task::TreeSetHelper(helper, false))
    }

    pub fn tree_map_helper(&mut self, helper: collections::TreeSetHelper) -> u32 {
        self.request(Task::TreeSetHelper(helper, true))
    }

    pub fn deque_helper(&mut self, helper: collections::DequeHelper) -> u32 {
        self.request(Task::DequeHelper(helper))
    }

    pub fn stream_helper(&mut self, helper: streams::Helper) -> u32 {
        self.request(Task::StreamHelper(helper))
    }

    pub fn map_helper(&mut self, helper: collections::map::Helper) -> u32 {
        self.request(Task::MapHelper(helper))
    }

    pub fn service_helper(&mut self, helper: services::Helper) -> u32 {
        self.request(Task::Services(helper))
    }

    pub fn service_access(&mut self, caller: u32) -> u32 {
        self.classes.nest_host(caller);
        self.request(Task::ServiceAccess(caller))
    }

    pub fn integral_chars(&mut self) -> u32 {
        self.request(Task::IntegralChars)
    }

    pub fn concatenate_strings(&mut self, count: u32) -> u32 {
        self.request(Task::ConcatStrings(count))
    }

    pub fn object_to_string(&mut self) -> Result<u32> {
        let method = MethodRef {
            class: Builtin::Object.name().into(),
            name: "toString".into(),
            descriptor: "()Ljava/lang/String;".into(),
        };
        Ok(self.virtual_call(OBJECT, &method, false)?.0)
    }

    pub fn object_clone(&mut self) -> u32 {
        self.request(Task::Method(MethodRef {
            class: Builtin::Object.name().into(),
            name: "clone".into(),
            descriptor: "()Ljava/lang/Object;".into(),
        }))
    }

    pub fn string_literal(&mut self, value: &[u16]) -> (Value, u32) {
        let class = self.runtime_string();
        (
            Value::Ref(class),
            self.request(Task::Literal(value.to_vec())),
        )
    }

    pub fn runtime_string(&mut self) -> u32 {
        self.builtin_instance(Builtin::String)
    }

    pub fn builtin_instance(&mut self, builtin: Builtin) -> u32 {
        let class = self.classes.load_builtin(builtin);
        self.allocated.insert(class);
        class
    }

    pub fn jdbc_settings(&mut self) -> super::sql::manager::Settings {
        if let Some(settings) = self.jdbc_settings {
            return settings;
        }
        let settings = super::sql::manager::Settings::allocate(self);
        self.jdbc_settings = Some(settings);
        settings
    }

    pub fn ssl_default(&mut self) -> u32 {
        if let Some(default) = self.ssl_default {
            return default;
        }
        let class = self.builtin_instance(Builtin::Crypto(super::crypto::Class::SslContext));
        let default = self.global(Value::Ref(class));
        self.ssl_default = Some(default);
        default
    }

    pub fn proxy_default(&mut self) -> (u32, u32) {
        if let Some(default) = self.proxy_default {
            return default;
        }
        let selector = self
            .classes
            .load_builtin(Builtin::Http(super::http::Class::ProxySelector));
        let default = (self.global(Value::Ref(selector)), self.global(Value::Int));
        self.proxy_default = Some(default);
        default
    }

    pub fn global(&mut self, value: Value) -> u32 {
        let index = self.globals.len() as u32;
        self.globals.push(value);
        index
    }

    pub fn url_connection_default_caching(&mut self) -> u32 {
        if let Some(slot) = self.url_connection_default_caching {
            return slot;
        }
        // A zero-initialized slot indicates the default-enabled state.
        let slot = self.global(Value::Int);
        self.url_connection_default_caching = Some(slot);
        slot
    }

    pub fn url_connection_protocol_caching(&mut self) -> u32 {
        if let Some(slot) = self.url_connection_protocol_caching {
            return slot;
        }
        let map = self
            .classes
            .load_builtin(Builtin::Collections(collections::Class::HashMap));
        let slot = self.global(Value::Ref(map));
        self.url_connection_protocol_caching = Some(slot);
        slot
    }

    pub fn authenticator_default(&mut self) -> u32 {
        if let Some(default) = self.authenticator_default {
            return default;
        }
        let class = self
            .classes
            .load_builtin(Builtin::Http(super::http::Class::Authenticator));
        let default = self.global(Value::Ref(class));
        self.authenticator_default = Some(default);
        default
    }

    pub fn default_locale(&mut self) -> u32 {
        if let Some(global) = self.default_locale {
            return global;
        }
        let class = self.builtin_instance(Builtin::Collections(collections::Class::Locale));
        let global = self.global(Value::Ref(class));
        self.default_locale = Some(global);
        global
    }

    pub fn default_charset(&mut self) -> u32 {
        if let Some(global) = self.default_charset {
            return global;
        }
        let charset = self.builtin_instance(Builtin::Document(super::documents::Class::Charset));
        let global = self.global(Value::Ref(charset));
        self.default_charset = Some(global);
        global
    }

    pub fn format_locale_slot(&mut self) -> u32 {
        if let Some(global) = self.format_locale {
            return global;
        }
        let class = self.builtin_instance(Builtin::Collections(collections::Class::Locale));
        let global = self.global(Value::Ref(class));
        self.format_locale = Some(global);
        global
    }

    pub fn format_locale(&mut self) -> u32 {
        self.request(Task::FormatLocale)
    }

    pub(super) fn display_locale_slot(&mut self) -> u32 {
        if let Some(global) = self.display_locale {
            return global;
        }
        let class = self.builtin_instance(Builtin::Collections(collections::Class::Locale));
        let global = self.global(Value::Ref(class));
        self.display_locale = Some(global);
        global
    }

    pub fn filesystem_singleton(
        &mut self,
        singleton: super::filesystem::path::system::Singleton,
        builtin: Builtin,
    ) -> u32 {
        let index = singleton as usize;
        if let Some(global) = self.filesystem_singletons[index] {
            return global;
        }
        let value = Value::Ref(self.classes.load_builtin(builtin));
        let global = self.global(value);
        self.filesystem_singletons[index] = Some(global);
        global
    }

    pub fn loading_filesystem_providers(&mut self) -> u32 {
        if let Some(global) = self.loading_filesystem_providers {
            return global;
        }
        let global = self.global(Value::Int);
        self.loading_filesystem_providers = Some(global);
        global
    }

    pub fn bundle_candidate(&mut self, scope: bundles::Scope) -> u32 {
        self.request(Task::BundleCandidate(scope))
    }

    pub fn bundle_path(&mut self, scope: bundles::Scope) -> u32 {
        self.request(Task::BundlePath(scope))
    }

    pub fn bundle_factory(&mut self, source: bundles::Source, cache: u32) -> u32 {
        self.request(Task::BundleFactory(source, cache))
    }

    pub fn bundle_entries(&mut self, scope: bundles::Scope) -> Result<Vec<bundles::Entry>> {
        if let Some(entries) = self.bundle_catalogues.get(&scope) {
            return Ok(entries.clone());
        }
        let entry_type = self
            .classes
            .load_builtin(Builtin::Collections(collections::Class::BundleCacheEntry));
        let names = if scope.module_name().is_some() {
            Vec::new()
        } else {
            self.classes.bundle_class_names()
        };
        let mut entries = Vec::new();
        for name in names {
            let class = self
                .classes
                .load(&name)
                .with_context(|| format!("loading resource bundle {name}"))?;
            let module = self.class_scope(Some(class)).1;
            if module.map(|module| module.name) == scope.module_name()
                && self.classes.access(class) & ABSTRACT == 0
                && self.classes.file(class).is_some_and(|file| {
                    file.methods.iter().any(|method| {
                        method.name == CONSTRUCTOR
                            && method.descriptor == "()V"
                            && method.access & PUBLIC != 0
                    })
                })
            {
                entries.push(bundles::Entry {
                    name: name.replace('/', "."),
                    source: bundles::Source::Class(class),
                    cache: self.global(Value::Ref(entry_type)),
                });
            }
        }
        if scope == bundles::Scope::Archive {
            for (name, resource) in self.classes.resource_names() {
                let Ok(name) = String::from_utf16(&name) else {
                    continue;
                };
                if let Some(stem) = name.strip_suffix(".properties")
                    && !stem.contains('.')
                    && let Some(entry) = resource.entries.first()
                {
                    entries.push(bundles::Entry {
                        name: stem.replace('/', "."),
                        source: bundles::Source::Properties(*entry),
                        cache: self.global(Value::Ref(entry_type)),
                    });
                }
            }
        }
        self.bundle_catalogues.insert(scope, entries.clone());
        Ok(entries)
    }

    pub fn passive_data(&mut self, data: Vec<u8>) -> u32 {
        self.data.append(data)
    }

    pub fn passive_utf16(&mut self, units: &[u16]) -> Result<TextData> {
        self.data.append_utf16(units)
    }

    pub fn resources(&mut self, lookup: resource::Lookup) -> u32 {
        self.request(Task::Resources(lookup))
    }

    pub fn module_resource_entry(&mut self) -> u32 {
        self.request(Task::ModuleResourceEntry)
    }

    pub fn module_resource_allowed(&mut self) -> u32 {
        self.request(Task::ModuleResourceAllowed)
    }

    fn scoped_resource(&mut self, access: resource::module::Access, from: u32) -> u32 {
        let caller = self.classes.class_module_id(from);
        self.request(Task::ScopedResource(access, caller))
    }

    pub fn resource_url_by_address(&mut self) -> u32 {
        self.request(Task::ResourceUrlByAddress)
    }

    pub fn native_url_constructor(&mut self) -> u32 {
        self.request(Task::NativeUrlConstructor)
    }

    pub fn url_handler_lookup(&mut self) -> u32 {
        self.request(Task::UrlHandlerLookup)
    }

    pub fn var_handle_nestmates(&mut self) -> u32 {
        self.request(Task::VarHandleNestmates)
    }

    pub fn var_handle_field_search(&mut self, target: Option<Hint>) -> Result<u32> {
        let owners = match target {
            Some(Hint::ClassLiteral(root)) => Some(
                self.classes
                    .ancestors(root)
                    .flat_map(|class| {
                        std::iter::once(class)
                            .chain(self.classes.superinterfaces(class).iter().copied())
                    })
                    .collect(),
            ),
            _ => None,
        };
        self.enable_reflection()?;
        self.reflection.query(MemberKind::Field, owners, None);
        let enumerator = self.request(Task::ScopedReflectLookup(MethodRef {
            class: Builtin::Class.name().into(),
            name: "getDeclaredFields".into(),
            descriptor: "()[Ljava/lang/reflect/Field;".into(),
        }));
        Ok(self.request(Task::VarHandleFieldSearch(enumerator)))
    }

    pub fn module_resource_names(&mut self) -> u32 {
        self.request(Task::ModuleResourceNames)
    }

    pub fn resource_table(&mut self) -> Result<Table> {
        if let Some(table) = self.resource_table {
            return Ok(table);
        }
        let table = Table::build(self)?;
        self.resource_table = Some(table);
        Ok(table)
    }

    pub fn stack_capture(&mut self, capture: stack_trace::Capture) -> u32 {
        self.request(Task::StackCapture(capture))
    }

    pub fn stack_print(&mut self, sink: stack_trace::Sink) -> u32 {
        self.request(Task::StackPrint(sink))
    }

    pub fn enable_stack_traces(&mut self) -> Result<stack_trace::CaptureLayout> {
        if let Some(layout) = self.trace_layout {
            return Ok(layout);
        }
        let layout = stack_trace::CaptureLayout::new(self)?;
        self.stack_capture(stack_trace::Capture::Ensure);
        self.trace_layout = Some(layout);
        Ok(layout)
    }

    pub fn class_mirror(&mut self, class: u32) -> (Value, u32) {
        self.check_catch_dependencies(class);
        let kind = Value::Ref(self.builtin_instance(Builtin::Class));
        (kind, self.request(Task::Mirror(class)))
    }

    pub fn serialization_lookup(&mut self) -> u32 {
        self.request(Task::SerializationLookup)
    }

    pub fn serialization_factory(&mut self, target: resource::serialization::Target) -> u32 {
        self.request(Task::SerializationFactory(target))
    }

    pub fn normalize_serial_persistent_fields(&mut self) -> u32 {
        self.request(Task::NormalizeSerialPersistentFields)
    }

    pub fn serialization_hook(&mut self, kind: resource::serialization::hooks::Kind) -> u32 {
        self.request(Task::SerializationHook(kind))
    }

    pub fn serialization_callback(
        &mut self,
        callback: resource::serialization::hooks::Callback,
        class: u32,
    ) -> Option<u32> {
        let method = callback.method(class, self)?;
        Some(self.request(Task::Method(method)))
    }

    pub fn object_graph(&mut self, helper: object_graph::Helper) -> u32 {
        self.request(Task::ObjectGraph(helper))
    }

    pub fn object_output_graph(&mut self, helper: output_graph::Helper) -> u32 {
        self.request(Task::ObjectOutputGraph(helper))
    }

    pub fn object_output_descriptor(&mut self, target: resource::serialization::Target) -> u32 {
        self.request(Task::ObjectOutputDescriptor(target))
    }

    pub fn object_output_fields(&mut self, class: u32) -> u32 {
        self.request(Task::ObjectOutputFields(class))
    }

    pub fn object_output_default_fields(&mut self, class: u32) -> u32 {
        self.request(Task::ObjectOutputDefaultFields(class))
    }

    pub fn class_package(&mut self) -> u32 {
        self.request(Task::ClassPackage)
    }

    pub fn loader_package_map(&mut self) -> u32 {
        self.request(Task::LoaderPackageMap)
    }

    pub fn register_loader_package(&mut self) -> u32 {
        self.request(Task::RegisterLoaderPackage)
    }

    pub fn defined_class_package(&mut self) -> u32 {
        self.request(Task::DefinedClassPackage)
    }

    pub(super) fn linked_final_methods(&mut self) -> u32 {
        self.request(Task::LinkedFinalMethods)
    }

    pub fn bootstrap_package(&mut self) -> u32 {
        self.package_for_class(OBJECT)
            .expect("java.lang runtime package")
    }

    pub fn bootstrap_package_query(&mut self, query: resource::packages::CallerQuery) -> u32 {
        self.request(Task::BootstrapPackageQuery(query))
    }

    fn caller_package_query(&mut self, caller: u32, query: resource::packages::CallerQuery) -> u32 {
        self.request(Task::CallerPackageQuery(
            query,
            self.caller_loader_scope(caller),
        ))
    }

    pub fn linked_packages(&self) -> Vec<(u32, String, PackageLocation)> {
        let mut packages: Vec<_> = self
            .package_objects
            .iter()
            .map(|(key, &global)| (global, key.name.clone(), key.location.clone()))
            .collect();
        packages.sort_unstable_by_key(|(global, _, _)| *global);
        packages
    }

    fn expand_packages(&mut self) {
        if self.indices.contains_key(&Task::ClassPackage) {
            if self.runtime_class_definition {
                self.defined_class_package();
            }
            for class in self.reflected_classes() {
                if self.class_packages.contains_key(&class) {
                    continue;
                }
                let package = self.package_for_class(class);
                self.class_packages.insert(class, package);
            }
        }
        if self.indices.contains_key(&Task::LoaderPackageMap) {
            self.register_loader_package();
            let classes: BTreeSet<_> = self
                .queue
                .iter()
                .filter_map(|task| match *task {
                    Task::Mirror(class) | Task::Initialize(class) => Some(class),
                    _ => None,
                })
                .collect();
            for class in classes {
                if self.package_registrations.contains_key(&class) || self.has_split_package(class)
                {
                    continue;
                }
                let package = self.package_for_class(class);
                self.package_registrations.insert(class, package);
            }
            let scopes: BTreeSet<_> = self.package_objects.keys().map(|key| key.loader).collect();
            for scope in scopes {
                if scope != 0 {
                    self.loader(scope);
                }
            }
        }
    }

    fn package_for_class(&mut self, class: u32) -> Option<u32> {
        let key = self.package_key(class)?;
        let owner = self.classes.defining_class(class);
        let origin = self.classes.archive_unit(owner);
        if !self.package_objects.contains_key(&key) {
            let class = self.builtin_instance(Builtin::Language(super::language::Class::Package));
            let global = self.global(Value::Ref(class));
            self.package_objects.insert(key.clone(), global);
        }
        Some(self.request(Task::Package(key, origin)))
    }

    fn split_package_registration(&mut self, class: u32) -> Option<u32> {
        self.has_split_package(class)
            .then(|| self.package_for_class(class))
            .flatten()
    }

    fn has_split_package(&self, class: u32) -> bool {
        self.classes.archive_unit(class).is_some()
            && self.classes.archive_module(class).is_none()
            && self
                .classes
                .split_package(package(self.classes.name(class)))
    }

    fn package_key(&self, class: u32) -> Option<PackageKey> {
        if self.classes.component(class).is_some() {
            return None;
        }
        let owner = self.classes.defining_class(class);
        let name = package(self.classes.name(owner));
        if name.is_empty() && self.classes.target_release() < 9 {
            return None;
        }
        let (loader, _) = self.class_scope(Some(owner));
        let location = if let Some(unit) = self.classes.archive_module(owner) {
            PackageLocation::Module(unit)
        } else if self.is_application_class(owner) {
            PackageLocation::ClassPath
        } else {
            PackageLocation::Platform
        };
        Some(PackageKey {
            name: name.to_owned(),
            loader,
            location,
        })
    }

    fn package_definition(&mut self, key: PackageKey, origin: Option<usize>) -> Definition {
        use super::language::{Class, package};

        let section = format!("{}/", key.name);
        let mut attributes = Default::default();
        let location = match key.location {
            PackageLocation::ClassPath if !key.name.is_empty() => origin.and_then(|unit| {
                attributes = package::ATTRIBUTES.map(|name| {
                    self.classes
                        .package_attribute(unit, &section, name)
                        .map(str::to_owned)
                });
                self.classes
                    .package_attribute(unit, &section, "Sealed")
                    .is_some_and(|value| value.eq_ignore_ascii_case("true"))
                    .then(|| self.classes.archive_location(unit))
            }),
            PackageLocation::ClassPath => None,
            PackageLocation::Module(unit) => Some(self.classes.archive_location(unit)),
            PackageLocation::Platform => {
                platform::module_of(self.classes.target_release(), &key.name)
                    .map(|module| format!("jrt:/{}", module.name))
            }
        };
        let class = self.builtin_instance(Builtin::Language(Class::Package));
        let global = self.package_objects[&key];
        let name = key.name.replace('/', ".");
        let fields = package::fields(
            &name,
            global,
            origin,
            &attributes,
            location.as_deref(),
            self,
        );
        let validation = if let Some(unit) = origin
            && key.location == PackageLocation::ClassPath
            && self.classes.split_package(&key.name)
        {
            package::verify_origin(class, global, unit, &name, location.is_some(), self)
        } else {
            Vec::new()
        };
        Definition::Package {
            class,
            global,
            loader: key.loader,
            fields,
            validation,
        }
    }

    pub fn class_assignable(&mut self) -> u32 {
        self.request(Task::ClassAssignable)
    }

    pub fn object_class_function(&mut self) -> u32 {
        self.request(Task::Method(MethodRef {
            class: Builtin::Object.name().into(),
            name: "getClass".into(),
            descriptor: "()Ljava/lang/Class;".into(),
        }))
    }

    pub fn loader_parallel_flag(&mut self, class: u32) -> u32 {
        if let Some(&flag) = self.loader_parallel_flags.get(&class) {
            return flag;
        }
        let flag = self.global(Value::Int);
        self.loader_parallel_flags.insert(class, flag);
        flag
    }

    pub fn loader_parallel_status(&mut self) -> u32 {
        self.builtin_instance(Builtin::Class);
        self.request(Task::LoaderParallelStatus)
    }

    fn loader_register_parallel(&mut self, caller: u32) -> u32 {
        let caller = self.classes.defining_class(caller);
        self.request(Task::LoaderRegisterParallel(caller))
    }

    pub fn find_loaded_class(&mut self) -> u32 {
        self.request(Task::Method(MethodRef {
            class: Builtin::ClassLoader.name().into(),
            name: "findLoadedClass".into(),
            descriptor: "(Ljava/lang/String;)Ljava/lang/Class;".into(),
        }))
    }

    pub fn sealed_subtype_allowed(&mut self) -> u32 {
        self.request(Task::SealedSubtypeAllowed)
    }

    fn expand_sealed_subtype_names(&mut self) {
        if !self.indices.contains_key(&Task::SealedSubtypeAllowed) {
            return;
        }
        let pending: Vec<_> = (0..self.classes.count())
            .filter(|class| !self.sealed_subtype_names.contains_key(class))
            .filter_map(|class| {
                let file = self.classes.file(class)?;
                file.permitted_subclasses.as_ref()?;
                Some((class, file))
            })
            .collect();
        for (class, file) in pending {
            let names = file
                .permitted_subclasses
                .as_ref()
                .unwrap()
                .iter()
                .map(|name| concat::word(&name.replace('/', "."), self))
                .collect();
            self.sealed_subtype_names.insert(class, names);
        }
    }

    pub fn record_class_initiation(&mut self) -> u32 {
        self.request(Task::LoaderRecordInitiation)
    }

    fn class_new_instance(&mut self, caller: u32) -> u32 {
        self.request(Task::ClassNewInstance(caller))
    }

    pub fn enum_map_null(&mut self) -> u32 {
        self.request(Task::EnumMapNull)
    }

    pub fn primitive_mirror(&mut self, primitive: Primitive) -> (Value, u32) {
        let kind = Value::Ref(self.builtin_instance(Builtin::Class));
        (kind, self.request(Task::PrimitiveMirror(primitive)))
    }

    pub fn primitive_type_field(
        &mut self,
        field: &FieldRef,
        is_static: bool,
        write: bool,
    ) -> Result<Option<(Value, u32)>> {
        if field.name == "TYPE"
            && field.descriptor == "Ljava/lang/Class;"
            && let Some(primitive) = Primitive::by_wrapper(&field.class)
        {
            ensure!(
                is_static && !write,
                "{}.TYPE is a static final field",
                field.class
            );
            return Ok(Some(self.primitive_mirror(primitive)));
        }
        Ok(None)
    }

    pub fn wrapper_factory(&mut self, primitive: Primitive) -> u32 {
        self.builtin_instance(Builtin::Wrapper(primitive));
        self.request(Task::Method(MethodRef {
            class: primitive.wrapper().into(),
            name: "valueOf".into(),
            descriptor: primitive.factory_descriptor(),
        }))
    }

    pub fn string_equals(&mut self) -> u32 {
        self.request(Task::Method(MethodRef {
            class: Builtin::String.name().into(),
            name: "equals".into(),
            descriptor: "(Ljava/lang/Object;)Z".into(),
        }))
    }

    pub(super) fn enable_reflection(&mut self) -> Result<()> {
        if self.reflection.layout.is_none() {
            self.reflection.layout = Some(reflection::Layout::new(self)?);
        }
        Ok(())
    }

    pub fn reflected_classes(&self) -> BTreeSet<u32> {
        let mut classes = BTreeSet::new();
        for task in &self.queue {
            if let Task::Mirror(owner) = *task {
                classes.extend(self.classes.ancestors(owner));
                classes.extend(self.classes.superinterfaces(owner));
            }
        }
        classes
    }

    pub fn reflected_declarations(&self, owner: u32, kind: MemberKind) -> Vec<(u16, MethodRef)> {
        if self.proxies.contains(owner) {
            return match kind {
                MemberKind::Method => self.proxies.declarations(owner, self),
                MemberKind::Constructor => vec![(
                    PUBLIC,
                    MethodRef {
                        class: self.classes.name(owner).into(),
                        name: CONSTRUCTOR.into(),
                        descriptor: "(Ljava/lang/reflect/InvocationHandler;)V".into(),
                    },
                )],
                MemberKind::Field => Vec::new(),
            };
        }
        if let Some(lambda) = self.lambdas.get(&owner) {
            if kind != MemberKind::Method {
                return Vec::new();
            }
            return lambda.declarations(self.classes.name(owner));
        }
        if let Some(file) = self.classes.file(owner) {
            if kind == MemberKind::Field {
                return file
                    .fields
                    .iter()
                    .map(|field| {
                        (
                            field.access,
                            FieldRef {
                                class: file.name.clone(),
                                name: field.name.clone(),
                                descriptor: field.descriptor.clone(),
                            },
                        )
                    })
                    .collect();
            }
            return file
                .methods
                .iter()
                .filter(|method| {
                    if kind == MemberKind::Constructor {
                        method.name == CONSTRUCTOR
                    } else {
                        !method.name.starts_with('<')
                    }
                })
                .map(|method| {
                    (
                        method.access,
                        MethodRef {
                            class: file.name.clone(),
                            name: method.name.clone(),
                            descriptor: method.descriptor.clone(),
                        },
                    )
                })
                .collect();
        }
        self.classes
            .builtin(owner)
            .map_or_else(Vec::new, |builtin| {
                super::declarations::members(builtin, kind, self.classes.target_release())
            })
    }

    pub fn reflect_adapter(&mut self, id: u32, call: Call) -> u32 {
        self.request(Task::ReflectAdapter(id, call))
    }

    pub fn reflect_helper(&mut self, helper: reflection::InvokeHelper) -> u32 {
        self.request(Task::ReflectHelper(helper))
    }

    pub fn reflect_caller_adapter(&mut self, id: u32, caller: u32) -> u32 {
        self.request(Task::ReflectCallerAdapter(id, caller))
    }

    pub fn reflect_target(&mut self, member: &Member) -> u32 {
        let method = member.reference.clone();
        if self.proxies.contains(member.owner) {
            if member.kind == MemberKind::Constructor {
                return self.request(Task::ProxyConstructor(member.owner));
            }
            if let Some((owner, declaration)) =
                self.proxies
                    .method(member.owner, &method.name, &method.descriptor, self)
            {
                return self.request(Task::ProxyInvoke(member.owner, owner, declaration));
            }
        }
        if let Some(index) = self
            .lambdas
            .get(&member.owner)
            .and_then(|lambda| lambda.method(&method))
        {
            return self.request(Task::LambdaInvoke(member.owner, index));
        }
        if member.kind == MemberKind::Constructor || member.access & (PRIVATE | STATIC) != 0 {
            self.request(Task::Method(method))
        } else {
            self.request(Task::Virtual(VirtualCall {
                receiver: member.owner,
                method,
            }))
        }
    }

    pub fn reflect_allocate(&mut self, owner: u32) -> Result<()> {
        self.classes.allocate(owner)?;
        self.allocated.insert(owner);
        Ok(())
    }

    pub(super) fn proxy_method_object(
        &mut self,
        class: u32,
        owner: u32,
        reference: &MethodRef,
    ) -> Result<(u32, u32, u32)> {
        self.enable_reflection()?;
        let mut reflection = std::mem::take(&mut self.reflection);
        let member = reflection.force_method(owner, reference, self);
        self.reflection = reflection;
        let member = member?;
        let next = self.proxy_method_slots.len() as u32;
        let slot = *self
            .proxy_method_slots
            .entry((class, member))
            .or_insert(next);
        Ok((self.request(Task::ProxyMethodObject), slot, member))
    }

    pub(super) fn proxy_loaders(&self, interface: Option<u32>, base: u32) -> Vec<(u8, u32)> {
        let scope = interface.map_or(0, |interface| self.class_scope(Some(interface)).0);
        let mut loaders = vec![(scope, interface.unwrap_or(base))];
        let application = self.application_loader();
        if application != scope
            && let Some(owner) = self.classes.java_types().find(|&class| {
                self.classes.component(class).is_none() && self.is_application_class(class)
            })
        {
            loaders.push((application, owner));
        }
        loaders
    }

    pub fn reflect_access(
        &mut self,
        from: u32,
        caller: super::classes::ReflectedType,
        member: &Member,
    ) -> reflection::Access {
        use reflection::Access;
        let (allowed, same_package) = self.classes.reflect_type_access(caller, member.owner);
        if !allowed {
            return Access::Denied;
        }
        match self.member_access_allowed(from, member.owner, member.access, Some(same_package)) {
            Ok(true) => {}
            Ok(false) => return Access::Denied,
            Err(failure) => return Access::NestFailure(self.nest_host_failure(failure)),
        }
        if member.access & (STATIC | PROTECTED) == PROTECTED && !same_package {
            return match member.kind {
                MemberKind::Constructor => Access::Denied,
                _ => Access::Receiver(from),
            };
        }
        Access::Allowed
    }

    pub fn nest_host_failure(&mut self, failure: NestHostFailure) -> u32 {
        self.request(Task::NestHostFailure(failure))
    }

    pub fn missing_class_cause(&mut self, owner: u32, symbol: &str, missing: &str) -> u32 {
        self.request(Task::MissingClassCause {
            legacy_symbol: (self.classes.target_release() <= 11).then(|| (owner, symbol.into())),
            missing: missing.into(),
        })
    }

    fn emit_missing_class_cause(&mut self, legacy: bool, missing: &str) -> Definition {
        let mut code = Vec::new();
        if legacy {
            // Older HotSpot versions save the error message after the first
            // failed resolution, but do not retain the loader's exception.
            let seen = self.global(Value::Int);
            code.extend([
                W::GlobalGet(seen),
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
                W::I32Const(1),
                W::GlobalSet(seen),
            ]);
        }
        let class = self.exception(Builtin::ClassNotFoundException);
        let name = concat::word(&missing.replace('/', "."), self);
        code.extend(exceptions::new_throwable(
            class,
            W::RefNull(NULL_REF),
            W::Call(name),
            true,
        ));
        code.push(W::End);
        Definition::Method(
            Signature {
                params: Vec::new(),
                result: Some(Value::Ref(class)),
            },
            Body::new([], code),
        )
    }

    fn emit_nest_host_failure(&mut self, failure: NestHostFailure) -> Definition {
        let seen = if let Some(&slot) = self.nest_failure_states.get(&failure.member) {
            slot
        } else {
            let slot = self.global(Value::Int);
            self.nest_failure_states
                .insert(failure.member.clone(), slot);
            slot
        };
        let not_found = self.exception(Builtin::ClassNotFoundException);
        let no_class = self.exception(Builtin::NoClassDefFoundError);
        let binary_name = concat::word(&failure.missing.replace('/', "."), self);
        let missing_name = concat::word(&failure.missing, self);
        let host_message = concat::word(&failure.to_string(), self);
        // HotSpot keeps the missing dependency in the member's constant pool.
        // A later resolution recreates the linkage error without the loader's cause.
        let mut code = vec![
            W::GlobalGet(seen),
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            W::I32Const(1),
            W::GlobalSet(seen),
        ];
        code.extend(exceptions::new_throwable(
            not_found,
            W::RefNull(NULL_REF),
            W::Call(binary_name),
            true,
        ));
        code.extend([W::End, W::LocalSet(0)]);
        for message in [missing_name, host_message] {
            code.extend(exceptions::new_throwable(
                no_class,
                W::LocalGet(0),
                W::Call(message),
                true,
            ));
            code.push(W::LocalSet(0));
        }
        code.extend([W::LocalGet(0), W::Throw(TAG), W::End]);
        Definition::Method(
            Signature {
                params: Vec::new(),
                result: None,
            },
            Body::new([PAYLOAD], code),
        )
    }

    pub fn loader(&mut self, scope: u8) -> u32 {
        self.builtin_instance(Builtin::ArchiveClassLoader);
        self.request(Task::Loader(scope))
    }

    pub fn current_thread(&mut self) -> u32 {
        self.builtin_instance(Builtin::Thread);
        self.request(Task::CurrentThread)
    }

    pub(super) fn main_thread_group(&mut self) -> u32 {
        self.request(Task::ThreadGroupRoot(false))
    }

    pub(super) fn system_thread_group(&mut self) -> u32 {
        self.request(Task::ThreadGroupRoot(true))
    }

    pub(super) fn virtual_thread_group(&mut self) -> u32 {
        self.request(Task::VirtualThreadGroup)
    }

    pub fn resolve_class(&mut self) -> u32 {
        self.class_lookup = true;
        self.request(Task::ResolveClass)
    }

    pub fn array_class(&mut self) -> u32 {
        self.request(Task::ArrayClass)
    }

    pub fn dynamic_arrays(&mut self) -> Result<DynamicArrays> {
        if let Some(arrays) = self.dynamic_arrays {
            return Ok(arrays);
        }
        for primitive in Primitive::VALUES {
            self.classes.load(&format!("[{}", primitive.descriptor()))?;
        }
        let arrays = DynamicArrays {
            heap: self.classes.define_dynamic_array()?,
            mirror: self.builtin_instance(Builtin::Class),
            read_class: self.import(Import::ReadArrayClass),
            register_class: self.import(Import::RegisterArrayClass),
            object_class: self.object_class_function(),
            assignable: self.class_assignable(),
        };
        self.dynamic_arrays = Some(arrays);
        Ok(arrays)
    }

    pub fn bootstrap_domain(&mut self) -> u32 {
        self.request(Task::ProtectionDomain(0, None, None))
    }

    pub fn initialize_mirror(&mut self) -> u32 {
        self.request(Task::InitializeMirror)
    }

    pub(super) fn initialize_defined_class(&mut self) -> u32 {
        self.request(Task::InitializeDefinedClass)
    }

    fn for_name(&mut self, caller: u32) -> u32 {
        self.request(Task::ForName(self.caller_loader_scope(caller)))
    }

    pub fn literal_names(&mut self, names: &[&[u16]]) -> Hint {
        let mut literals: Vec<_> = names
            .iter()
            .map(|name| self.string_literal(name).1)
            .collect();
        literals.sort_unstable();
        literals.dedup();
        if let [literal] = literals.as_slice() {
            return Hint::StringLiteral(*literal);
        }
        let index = self.literal_name_sets.len() as u32;
        self.literal_name_sets.push(literals);
        Hint::StringSet(index)
    }

    fn for_name_with_hint(&mut self, caller: u32, hint: Option<Hint>) -> Option<u32> {
        let scope = self.caller_loader_scope(caller);
        let literals = match hint? {
            Hint::StringLiteral(literal) => {
                let task = match self.for_name_candidate(scope, literal)? {
                    ForNameCandidate::Linked(class) => Task::ForNameLiteral(scope, class),
                    ForNameCandidate::Absent => Task::ForNameAbsent(scope),
                };
                return Some(self.request(task));
            }
            Hint::StringSet(set) => self.literal_name_sets[set as usize].clone(),
            _ => return None,
        };
        let mut classes: Vec<_> = literals
            .into_iter()
            .map(|literal| match self.for_name_candidate(scope, literal)? {
                ForNameCandidate::Linked(class) => Some(class),
                ForNameCandidate::Absent => None,
            })
            .collect::<Option<_>>()?;
        classes.sort_unstable();
        classes.dedup();
        Some(self.request(Task::ForNameSet(scope, classes)))
    }

    fn for_name_candidate(&mut self, scope: u8, literal: u32) -> Option<ForNameCandidate> {
        let Task::Literal(units) = &self.queue[literal as usize] else {
            return None;
        };
        if !archive_runtime::valid_binary_class_name(units) {
            return None;
        }
        let name = String::from_utf16(units).ok()?.replace('.', "/");
        if name.starts_with("javawc/internal/") {
            return None;
        }
        let class = match self.classes.load(&name) {
            Ok(class) => class,
            Err(error) => {
                let failure = error.downcast_ref::<LinkageFailure>()?;
                return (failure.class == Builtin::NoClassDefFoundError
                    && failure.message.as_deref() == Some(name.as_str()))
                .then_some(ForNameCandidate::Absent);
            }
        };
        if self.classes.defining_class(class) != class
            || self.classes.name(class) != name
            || (self.classes.file(class).is_none() && self.classes.builtin(class).is_none())
            || !self.classes.system_type_available(class)
        {
            return None;
        }
        if !resource::loader_can_see(self.class_scope(Some(class)).0, scope) {
            return None;
        }
        Some(ForNameCandidate::Linked(class))
    }

    fn caller_loader_scope(&self, caller: u32) -> u8 {
        self.class_scope(Some(self.classes.defining_class(caller)))
            .0
    }

    pub fn application_loader(&self) -> u8 {
        if self.classes.separate_application_loader() {
            resource::APPLICATION
        } else {
            resource::SYSTEM
        }
    }

    fn is_application_class(&self, class: u32) -> bool {
        self.classes.file(class).is_some()
            || self
                .classes
                .builtin(class)
                .is_some_and(super::declarations::application_class)
    }

    fn class_scope(&self, element: Option<u32>) -> (u8, Option<NamedModule>) {
        if element.is_some_and(|class| self.is_application_class(class)) {
            return (self.application_loader(), None);
        }
        let release = self.classes.target_release();
        if release < 9 {
            return (0, None);
        }
        let module = element
            .and_then(|class| platform::module_of(release, package(self.classes.name(class))))
            .unwrap_or(NamedModule::BASE);
        (module.loader, Some(module))
    }

    fn module_for_mirror(&mut self, scope: u8, module: Option<NamedModule>) -> Vec<W<'static>> {
        if self.classes.target_release() < 9 {
            return vec![W::RefNull(NULL_REF)];
        }
        if let Some(module) = module {
            return vec![W::Call(self.request(Task::NamedModule(module)))];
        }
        let loader = self.loader(scope);
        let module = self.request(Task::Method(MethodRef {
            class: Builtin::ClassLoader.name().into(),
            name: "getUnnamedModule".into(),
            descriptor: "()Ljava/lang/Module;".into(),
        }));
        vec![W::Call(loader), W::Call(module)]
    }

    pub fn module_graph(&mut self, view: super::language::layer::View, boot: bool) -> u32 {
        self.request(Task::ModuleGraph(view, boot))
    }

    pub fn module_graph_lookup(&mut self, view: super::language::layer::View) -> u32 {
        self.request(Task::ModuleGraphLookup(view))
    }

    pub fn resolved_module(&mut self, name: &str) -> u32 {
        self.request(Task::ResolvedModule(name.to_owned()))
    }

    pub fn module_metadata(&mut self, kind: super::language::module_metadata::Kind) -> u32 {
        self.request(Task::ModuleMetadataLookup(kind))
    }

    pub fn module_metadata_for(
        &mut self,
        kind: super::language::module_metadata::Kind,
        name: &str,
    ) -> u32 {
        self.request(Task::ModuleMetadata(kind, name.to_owned()))
    }

    pub fn boot_module(&mut self, name: &str) -> u32 {
        let task = if let Some(module) = platform::module_named(self.classes.target_release(), name)
        {
            Task::NamedModule(module)
        } else {
            let (&unit, _) = self
                .classes
                .archive_modules()
                .iter()
                .find(|(_, module)| module.name == name)
                .expect("resolved archive module");
            Task::ArchiveModule(unit)
        };
        self.request(task)
    }

    fn protection_domain(&mut self, class: u32) -> Result<u32> {
        let owner = self.classes.defining_class(class);
        let (scope, module) = self.class_scope(Some(owner));
        if self.classes.component(class).is_some() || scope == 0 {
            return Ok(self.request(Task::ProtectionDomain(0, None, None)));
        }
        let location = if let Some(module) = module {
            Some(format!("jrt:/{}", module.name))
        } else {
            self.classes
                .archive_unit(owner)
                .map(|unit| self.classes.archive_location(unit))
        };
        let signers = self
            .classes
            .archive_signer_chains(owner)
            .map(super::security_domain::encode_signers)
            .transpose()?;
        Ok(self.request(Task::ProtectionDomain(scope, location, signers)))
    }

    fn mirror_definition(&mut self, class: u32) -> Result<Definition> {
        let element = self
            .classes
            .array_element_class(class)
            .map(|element| self.classes.defining_class(element));
        let (scope, module) = self.class_scope(element);
        let package_name = if self.classes.is_linked_proxy(class) {
            package(self.classes.name(class)).replace('/', ".")
        } else {
            element.map_or("java.lang".to_owned(), |element| {
                package(self.classes.name(element)).replace('/', ".")
            })
        };
        let package_name = concat::word(&package_name, self);
        let mut prefix = W::RefNull(NULL_REF);
        if let Some(element) = element {
            let name = package(self.classes.name(element));
            if !name.is_empty() {
                let units: Vec<_> = name.encode_utf16().chain([u16::from(b'/')]).collect();
                prefix = W::Call(self.string_literal(&units).1);
            }
        }
        let name: Vec<_> = self.classes.binary_name(class).encode_utf16().collect();
        let name = self.string_literal(&name).1;
        let simple: Vec<_> = self.classes.simple_name(class).encode_utf16().collect();
        let simple = self.string_literal(&simple).1;
        let module =
            if let Some(unit) = element.and_then(|class| self.classes.archive_module(class)) {
                vec![W::Call(self.request(Task::ArchiveModule(unit)))]
            } else {
                self.module_for_mirror(scope, module)
            };
        let flags = self.classes.access(class);
        let modifiers = self.classes.reflected_modifiers(class);
        let kind = self.classes.file(class).map_or(0, |file| {
            i32::from(file.record_components().is_some()) * resource::class_type::RECORD
                | i32::from(file.permitted_subclasses.is_some()) * resource::class_type::SEALED
        });
        let (nesting, enclosing) = resource::class_type::linked_enclosure(class, self);
        let component = match self.classes.component(class) {
            Some(Component::Reference(component)) => W::Call(self.class_mirror(component).1),
            Some(Component::Primitive(descriptor)) => {
                let component = Primitive::of(descriptor).expect("primitive array component");
                W::Call(self.primitive_mirror(component).1)
            }
            None => W::RefNull(NULL_REF),
        };
        let domain = self.protection_domain(class)?;
        let rank = self
            .classes
            .name(class)
            .bytes()
            .take_while(|&byte| byte == b'[')
            .count();
        let superclass = if self.classes.is_interface(class) {
            None
        } else {
            self.classes.parent(class)
        };
        let superclass = superclass
            .map(|parent| W::Call(self.class_mirror(parent).1))
            .unwrap_or(W::RefNull(NULL_REF));
        let register = self.split_package_registration(class);
        Ok(self.singleton(
            Builtin::Class,
            register
                .into_iter()
                .flat_map(|function| [W::Call(function), W::Drop])
                .chain([
                    W::I32Const(i32::from(scope)),
                    prefix,
                    W::Call(name),
                    W::I32Const(class as i32),
                ])
                .chain(module)
                .chain([
                    W::I32Const(i32::from(flags)),
                    W::I32Const(kind | nesting),
                    W::Call(domain),
                    component,
                    W::RefNull(NULL_REF),
                    W::I32Const(rank as i32),
                    superclass,
                    W::RefNull(NULL_REF),
                    W::Call(simple),
                    W::Call(package_name),
                    enclosing,
                    W::RefNull(NULL_REF),
                    W::I32Const(i32::from(modifiers)),
                    W::RefNull(NULL_REF),
                ]),
        ))
    }

    fn singleton(
        &mut self,
        builtin: Builtin,
        fields: impl IntoIterator<Item = W<'static>>,
    ) -> Definition {
        let class = self.builtin_instance(builtin);
        let kind = Value::Ref(class);
        let global = self.global(kind);
        Definition::Method(
            Signature {
                params: Vec::new(),
                result: Some(kind),
            },
            resource::singleton(class, global, fields),
        )
    }

    fn expand_mirrors(&mut self) {
        if self.indices.contains_key(&Task::VarHandleNestmates) {
            for class in self.reflected_classes() {
                self.classes.nest_host(class);
            }
        }
        if !self.object_class {
            return;
        }
        let classes: Vec<_> = self
            .allocated
            .iter()
            .copied()
            .chain(
                self.classes
                    .java_types()
                    .filter(|&class| self.classes.component(class).is_some()),
            )
            .filter(|class| !self.mirrors.contains_key(class))
            .collect();
        for class in classes {
            let function = self.class_mirror(class).1;
            self.mirrors.insert(class, function);
        }
    }

    fn expand_proxies(&mut self) -> Result<()> {
        if !self.proxies.needed {
            return Ok(());
        }
        let mut interfaces: Vec<_> = self
            .queue
            .iter()
            .filter_map(|task| match *task {
                Task::Mirror(class)
                    if self.classes.is_interface(class)
                        && self
                            .classes
                            .file(class)
                            .is_none_or(|file| file.permitted_subclasses.is_none()) =>
                {
                    Some(class)
                }
                _ => None,
            })
            .collect();
        interfaces.sort_unstable();
        interfaces.dedup();
        let mut proxies = std::mem::take(&mut self.proxies);
        let result = proxies.expand(&interfaces, self);
        self.proxies = proxies;
        result
    }

    fn expand_serialization(&mut self) {
        use resource::serialization::Target;

        if !self.indices.contains_key(&Task::SerializationLookup) {
            return;
        }
        let targets: Vec<_> = self
            .queue
            .iter()
            .filter_map(|task| match *task {
                Task::Mirror(class) => Some(Target::Linked(class)),
                Task::PrimitiveMirror(primitive) => Some(Target::Primitive(primitive)),
                _ => None,
            })
            .collect();
        for target in targets {
            self.serialization_factory(target);
        }
    }

    fn expand_object_graph(&mut self) {
        if !self
            .indices
            .contains_key(&Task::ObjectGraph(object_graph::Helper::Allocate))
        {
            return;
        }
        let serializable = self.classes.load_builtin(Builtin::Serializable);
        let targets: Vec<_> = self
            .classes
            .java_types()
            .filter(|&class| self.classes.is_assignable(class, serializable))
            .filter(|&class| {
                !self.classes.is_interface(class)
                    && (self.classes.file(class).is_some()
                        || resource::serialization::platform::linked(class, self).is_some())
            })
            .collect();
        for class in targets {
            let name = self.classes.binary_name(class);
            let literal = concat::word(&name, self);
            self.request(Task::ObjectGraphFactory(class, literal));
            self.request(Task::ObjectGraphField(class, literal));
            if self
                .indices
                .contains_key(&Task::ObjectGraph(object_graph::Helper::ReadCallback))
                && resource::serialization::hooks::Callback::Read
                    .method(class, self)
                    .is_some()
            {
                self.request(Task::ObjectInputCallback(class));
            }
            self.expand_serialization_hook(
                resource::serialization::hooks::Kind::ReadResolve,
                class,
            );
            if self
                .indices
                .contains_key(&Task::ObjectGraph(object_graph::Helper::ConstructRecord))
                && self
                    .classes
                    .file(class)
                    .is_some_and(|file| file.record_components().is_some())
            {
                self.request(Task::ObjectGraphRecord(class));
            }
        }
        if self
            .indices
            .contains_key(&Task::ObjectGraph(object_graph::Helper::LinkedClass))
        {
            let components: Vec<_> = self.object_graph_linked_classes().collect();
            for class in components {
                let name = self.classes.binary_name(class);
                concat::word(&name, self);
                self.class_mirror(class);
            }
        }
    }

    fn object_graph_linked_classes(&self) -> impl Iterator<Item = u32> + '_ {
        (0..self.classes.count()).filter(|&class| {
            (self.classes.file(class).is_some() || self.classes.builtin(class).is_some())
                && self.classes.defining_class(class) == class
                && self.classes.system_type_available(class)
                && !self.classes.name(class).starts_with("javawc/internal/")
        })
    }

    fn expand_object_output(&mut self) {
        if !self
            .indices
            .contains_key(&Task::ObjectOutputGraph(output_graph::Helper::Object))
        {
            return;
        }
        let serializable = self.classes.load_builtin(Builtin::Serializable);
        let targets: Vec<_> = self
            .allocated
            .iter()
            .copied()
            .filter(|&class| self.classes.is_assignable(class, serializable))
            .collect();
        for class in targets {
            if self.classes.file(class).is_some()
                || resource::serialization::platform::linked(class, self).is_some()
            {
                self.request(Task::ObjectOutputFactory(class));
            }
            // A replacement may supply the entire wire representation for a
            // class with no direct object stream layout.
            self.expand_serialization_hook(
                resource::serialization::hooks::Kind::WriteReplace,
                class,
            );
        }
        let arrays: Vec<_> = self
            .classes
            .java_types()
            .filter(|&class| self.classes.component(class).is_some())
            .collect();
        for array in arrays {
            self.request(Task::ObjectOutputFactory(array));
        }
        let mirrors: Vec<_> = self
            .queue
            .iter()
            .filter_map(|task| match *task {
                Task::Mirror(class) => Some(resource::serialization::Target::Linked(class)),
                Task::PrimitiveMirror(primitive) => {
                    Some(resource::serialization::Target::Primitive(primitive))
                }
                _ => None,
            })
            .collect();
        for target in mirrors {
            if let resource::serialization::Target::Linked(class) = target
                && (self.classes.name(class).starts_with("javawc/internal/")
                    || !output_graph::supports_descriptor(class, self))
            {
                continue;
            }
            self.object_output_descriptor(target);
        }
    }

    fn expand_serialization_hook(
        &mut self,
        kind: resource::serialization::hooks::Kind,
        class: u32,
    ) {
        if self.indices.contains_key(&Task::SerializationHook(kind))
            && kind.method(class, self).is_some()
        {
            self.request(Task::SerializationHookTarget(kind, class));
        }
    }

    fn expand_class_names(&mut self) -> Result<()> {
        if self.dynamic_arrays.is_some() {
            let targets: Vec<_> = self
                .queue
                .iter()
                .filter_map(|task| match task {
                    Task::Array(ArrayHelper::Test(class)) => Some(*class),
                    _ => None,
                })
                .filter(|class| !self.indices.contains_key(&Task::Mirror(*class)))
                .collect();
            for target in targets {
                self.class_mirror(target);
            }
        }
        if self.indices.contains_key(&Task::ArrayClass) {
            let arrays: Vec<_> = self
                .classes
                .java_types()
                .filter(|&class| self.classes.component(class).is_some())
                .filter(|&class| !self.indices.contains_key(&Task::Mirror(class)))
                .collect();
            for class in arrays {
                self.class_mirror(class);
            }
        }
        self.expand_named_classes();
        if self.indices.contains_key(&Task::InitializeMirror) {
            let classes: Vec<_> = self
                .class_names
                .keys()
                .copied()
                .filter(|class| !self.mirror_initializers.contains_key(class))
                .collect();
            for class in classes {
                let initialize = self.initialize(class);
                self.mirror_initializers.insert(class, initialize);
            }
        }
        Ok(())
    }

    fn expand_named_classes(&mut self) {
        if !self.class_lookup {
            return;
        }
        if !self.classpath_scanned {
            self.classpath_scanned = true;
            let application = self.application_loader();
            for name in self.classes.classpath_class_names() {
                if self.classes.load(&name).is_err() {
                    let record = self.class_name_record(&name, application, None);
                    self.unlinked_class_names.push(record);
                }
            }
        }
        let classes: Vec<_> = (0..self.classes.count())
            .filter(|&class| {
                !self.class_names.contains_key(&class)
                    && self.classes.component(class).is_none()
                    && (self.classes.file(class).is_some() || self.classes.builtin(class).is_some())
                    && self.classes.system_type_available(class)
                    && !self.classes.name(class).starts_with("javawc/internal/")
            })
            .collect();
        for class in classes {
            let name = self.classes.name(class).to_owned();
            let mirror = self.class_mirror(class).1;
            let scope = self.class_scope(Some(class)).0;
            let record = self.class_name_record(&name, scope, Some(mirror));
            self.class_names.insert(class, record);
        }
    }

    fn class_name_record(&mut self, name: &str, scope: u8, mirror: Option<u32>) -> ClassName {
        let name: Vec<_> = name.replace('/', ".").encode_utf16().collect();
        let hash = name.iter().fold(0u32, |hash, &unit| {
            hash.wrapping_mul(31).wrapping_add(u32::from(unit))
        });
        let literal = self.string_literal(&name).1;
        ClassName {
            hash,
            literal,
            scope,
            mirror,
        }
    }

    fn initialize_mirror_body(&self) -> Body {
        let mirror = self
            .classes
            .loaded(Builtin::Class.name())
            .expect("class mirror type");
        let mut code = Vec::new();
        super::documents::field(mirror, reflection::CLASS_ID, 0, &mut code);
        code.push(W::LocalSet(1));
        if let Some(&initialize) = self.indices.get(&Task::InitializeDefinedClass) {
            code.extend([
                W::LocalGet(1),
                W::I32Const(dynamic_class::CLASS_ID_BASE),
                W::I32GeS,
                W::LocalGet(1),
                W::I32Const(i32::MAX),
                W::I32Ne,
                W::I32And,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Call(initialize),
                W::Return,
                W::End,
            ]);
        }
        for (&class, &initialize) in &self.mirror_initializers {
            code.extend([
                W::LocalGet(1),
                W::I32Const(class as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::Call(initialize),
                W::Return,
                W::End,
            ]);
        }
        code.push(W::End);
        Body::new([ValType::I32], code)
    }

    fn array_mirrors(&self) -> impl Iterator<Item = (Component, u32)> + '_ {
        self.classes.java_types().filter_map(|class| {
            let component = self.classes.component(class)?;
            Some((component, self.indices[&Task::Mirror(class)]))
        })
    }

    fn expand_enum_lookup(&mut self) -> Result<()> {
        let Some(mut lookup) = self.enum_lookup.take() else {
            return Ok(());
        };
        for class in 0..self.classes.count() {
            if self
                .classes
                .parent(class)
                .and_then(|id| self.classes.builtin(id))
                != Some(Builtin::Enum)
            {
                continue;
            }
            if let Some(declaring) = &mut lookup.declaring {
                declaring
                    .entry(class)
                    .or_insert_with(|| self.class_mirror(class).1);
            }
            if !lookup.inspect_constants
                || !self.indices.contains_key(&Task::Mirror(class))
                || lookup.classes.contains_key(&class)
            {
                continue;
            }
            let constants = if let Some(builtin) = self.classes.builtin(class)
                && let Some(names) = enums::constants(builtin, self.classes.target_release())
            {
                names
                    .iter()
                    .map(|&name| {
                        let field = self.object_constant(builtin, name).index;
                        let name = self
                            .string_literal(&name.encode_utf16().collect::<Vec<_>>())
                            .1;
                        (name, field)
                    })
                    .collect()
            } else if let Some(file) = self.classes.file(class)
                && file.access & ENUM != 0
            {
                let mut constants = Vec::new();
                for (index, field) in file.fields.iter().enumerate() {
                    if field.access & (ENUM | STATIC) != ENUM | STATIC
                        || field.descriptor != format!("L{};", file.name)
                    {
                        continue;
                    }
                    let reference = FieldRef {
                        class: file.name.clone(),
                        name: field.name.clone(),
                        descriptor: field.descriptor.clone(),
                    };
                    let storage = self.field_storage(class, &file, index, &reference)?;
                    let name = self
                        .string_literal(&field.name.encode_utf16().collect::<Vec<_>>())
                        .1;
                    constants.push((name, storage.index));
                }
                constants
            } else {
                continue;
            };
            let name = self.classes.name(class);
            let array = self.classes.load(&format!("[L{name};"))?;
            lookup.classes.insert(
                class,
                enums::EnumClass {
                    array,
                    initializer: self.initialize(class),
                    constants,
                },
            );
        }
        self.enum_lookup = Some(lookup);
        Ok(())
    }

    fn object_class_body(&self, mut code: Vec<W<'static>>) -> Body {
        if let Some(arrays) = self.dynamic_arrays {
            arrays.if_array(0, &mut code);
            arrays.read(0, &mut code);
            code.extend([W::Return, W::End]);
        }
        for (&class, &mirror) in self.mirrors.iter().rev() {
            code.extend([
                W::LocalGet(0),
                W::RefTestNonNull(HeapType::Concrete(class)),
                W::If(BlockType::Empty),
                W::Call(mirror),
                W::Return,
                W::End,
            ]);
        }
        code.extend([W::Unreachable, W::End]);
        Body::new([], code)
    }

    pub fn exception(&mut self, builtin: Builtin) -> u32 {
        self.uses_exceptions = true;
        let class = self.classes.load_builtin(builtin);
        self.allocated.insert(class);
        class
    }

    pub fn catch_type(&mut self, class: Option<&str>) -> Result<u32> {
        self.uses_exceptions = true;
        let throwable = self.classes.load_builtin(Builtin::Throwable);
        let class = class
            .map(|name| self.classes.load(name))
            .transpose()
            .map_err(|error| {
                if let Some(missing) = missing_catch_class(&error) {
                    lower::MissingVerificationClass(missing.to_owned()).into()
                } else {
                    error
                }
            })?
            .unwrap_or(throwable);
        ensure!(
            self.classes.is_subclass(class, throwable),
            "{} is not a Throwable",
            self.classes.name(class)
        );
        Ok(class)
    }

    pub fn allocate(&mut self, from: u32, class: &str) -> Result<u32> {
        let class = self.classes.load(class)?;
        self.check_class_access(from, class)?;
        self.classes.allocate(class)?;
        self.allocated.insert(class);
        Ok(class)
    }

    pub fn cast_target(&mut self, from: u32, name: &str) -> Result<u32> {
        let class = self.classes.load(name)?;
        self.check_class_access(from, class)?;
        Ok(class)
    }

    pub fn signature(&mut self, descriptor: &str) -> Result<Signature> {
        if let Some(signature) = self.signatures.get(descriptor) {
            return Ok(signature.clone());
        }
        let signature =
            Signature::parse(descriptor, |class| self.classes.verification_type(class))?;
        // A descriptor may contain a nominal reference whose class has not
        // been loaded. Symbolic instructions still resolve their own targets.
        self.signatures
            .insert(descriptor.to_owned(), signature.clone());
        Ok(signature)
    }

    pub fn assignable(&self, actual: Value, expected: Value) -> bool {
        match (actual, expected) {
            (Value::Ref(actual), Value::Ref(expected)) => {
                self.classes.verification_assignable(actual, expected)
            }
            (Value::Null, Value::Ref(_)) => true,
            _ => actual == expected,
        }
    }

    pub fn array_helper(&mut self, operation: ArrayHelper) -> u32 {
        self.request(Task::Array(operation))
    }

    pub fn char_buffer_helper(&mut self, operation: super::nio::char_buffer::Helper) -> u32 {
        self.request(Task::CharBuffer(operation))
    }

    pub fn fill_input_buffer(&mut self) -> u32 {
        self.request(Task::FillInputBuffer)
    }

    pub fn type_test(&mut self, expected: u32, code: &mut Vec<W<'static>>) {
        if expected == OBJECT {
            code.extend([W::RefIsNull, W::I32Eqz]);
        } else if self.classes.is_interface(expected)
            || matches!(
                self.classes.component(expected),
                Some(Component::Reference(_))
            )
        {
            code.push(W::Call(self.array_helper(ArrayHelper::Test(expected))));
        } else {
            code.push(W::RefTestNonNull(HeapType::Concrete(expected)));
        }
    }

    pub fn checked_cast(&mut self, class: u32, temporary: u32, code: &mut Vec<W<'static>>) {
        if class == OBJECT {
            return;
        }
        code.extend([
            W::LocalTee(temporary),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(temporary),
        ]);
        self.type_test(class, code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            self.exception(Builtin::ClassCastException),
        ));
        code.extend([W::End, W::End, W::LocalGet(temporary)]);
    }

    pub fn call(&mut self, from: u32, target: &MethodRef, interface: bool) -> Result<u32> {
        self.call_with_hint(from, target, interface, None, None)
    }

    pub fn call_with_hint(
        &mut self,
        from: u32,
        target: &MethodRef,
        interface: bool,
        first_argument: Option<Hint>,
        second_argument: Option<Hint>,
    ) -> Result<u32> {
        ensure!(
            !target.name.starts_with('<'),
            "invokestatic cannot call {}",
            target.name
        );
        if !interface
            && target.class == "java/lang/System"
            && target.name == "arraycopy"
            && target.descriptor == "(Ljava/lang/Object;ILjava/lang/Object;II)V"
        {
            return Ok(self.request(Task::ArrayCopy));
        }
        let class = self.method_owner(from, target, interface)?;
        let method = self.find_method(class, target, false)?;
        self.check_member_access(from, method.owner, method.access, &target.name)?;
        ensure!(
            method.access & STATIC != 0,
            LinkageFailure::new(
                Builtin::IncompatibleClassChangeError,
                format_args!("{}.{} is an instance method", target.class, target.name),
            )
        );
        if self.classes.builtin(method.owner) == Some(Builtin::Class) {
            if resource::lookup::is_caller_for_name(target) {
                return Ok(self
                    .for_name_with_hint(from, first_argument)
                    .unwrap_or_else(|| self.for_name(from)));
            }
            if target.name == "forName"
                && target.descriptor == resource::lookup::LOADER_DESCRIPTOR
                && matches!(second_argument, Some(Hint::IntZero))
            {
                return Ok(self.request(Task::ForNameWithoutInitialization));
            }
        }
        if self.classes.builtin(method.owner) == Some(Builtin::ClassLoader)
            && resource::parallel::is_registration(target)
        {
            return Ok(self.loader_register_parallel(from));
        }
        if let Some(query) = super::language::package::caller_query(&method.method) {
            return Ok(self.caller_package_query(from, query));
        }
        let caller = self.classes.defining_class(from);
        if let Some(kind) = concurrent::field_updater::Kind::factory(&method.method) {
            return self.field_updater_factory(kind, caller, first_argument, second_argument);
        }
        if let Some(BuiltinMethod::Sql(super::sql::Method::Manager(
            super::sql::manager::Method::Drivers(operation),
        ))) = self
            .classes
            .builtin_method(method.owner, &target.name, &target.descriptor)
            && operation.caller_sensitive()
        {
            return Ok(self.request(Task::JdbcDriverManager(
                self.caller_loader_scope(caller),
                operation,
            )));
        }
        if super::language::lookup::is_original(&method.method) {
            return Ok(self.request(Task::MethodHandlesLookup(caller)));
        }
        if let Some(BuiltinMethod::Services(services::Method::Load(choice))) = self
            .classes
            .builtin_method(method.owner, &target.name, &target.descriptor)
            && self.classes.target_release() >= 9
            && self.classes.file(caller).is_some()
        {
            return Ok(self.request(Task::ServiceLoad(caller, choice)));
        }
        if let Some(BuiltinMethod::Collections(collections::Method::ResourceBundle(
            collections::resource_bundle::Method::Load(operation),
        ))) = self
            .classes
            .builtin_method(method.owner, &target.name, &target.descriptor)
        {
            let scope = match self.class_scope(Some(from)).1 {
                Some(module) => bundles::Scope::Named(module),
                None => bundles::Scope::Archive,
            };
            return Ok(self.request(Task::BundleRequest(scope, operation)));
        }
        Ok(self.request(Task::Method(method.method)))
    }

    pub fn construct(
        &mut self,
        from: u32,
        target: &MethodRef,
        class: u32,
        receiver: u32,
    ) -> Result<Option<u32>> {
        self.check_class_access(from, class)?;
        if class == OBJECT {
            ensure!(
                target.descriptor == "()V",
                "missing java.lang.Object constructor {}",
                target.descriptor
            );
            return Ok((receiver != OBJECT).then(|| self.request(Task::RegisterFinalizable)));
        }
        let method = self.find_method(class, target, true)?;
        self.check_member_access(from, class, method.access, CONSTRUCTOR)?;
        ensure!(
            method.access & STATIC == 0,
            LinkageFailure::new(
                Builtin::IncompatibleClassChangeError,
                format_args!("constructor must be an instance method"),
            )
        );
        if method.access & PROTECTED != 0 && !self.same_package(from, class) {
            ensure!(
                self.classes.is_subclass(receiver, from),
                "incompatible protected constructor receiver"
            );
        }
        Ok(Some(self.request(Task::Method(method.method))))
    }

    pub fn virtual_call(
        &mut self,
        from: u32,
        target: &MethodRef,
        interface: bool,
    ) -> Result<(u32, u32)> {
        self.virtual_call_with_hints(from, target, interface, None, None)
    }

    pub fn virtual_call_with_hints(
        &mut self,
        from: u32,
        target: &MethodRef,
        interface: bool,
        receiver_hint: Option<Hint>,
        first_argument: Option<Hint>,
    ) -> Result<(u32, u32)> {
        ensure!(
            !target.name.starts_with('<'),
            "virtual invocation cannot call {}",
            target.name
        );
        let symbolic = self.method_owner(from, target, interface)?;
        if self.classes.builtin(symbolic)
            == Some(Builtin::Language(super::language::Class::VarHandle))
            && super::language::var_handle::is_plain_access(&target.name)
        {
            return Ok((
                self.request(Task::VarHandleAccess(target.clone())),
                symbolic,
            ));
        }
        if self.classes.component(symbolic).is_some()
            && target.name == "clone"
            && target.descriptor == "()Ljava/lang/Object;"
        {
            return Ok((self.array_helper(ArrayHelper::Clone), symbolic));
        }
        let method = self.find_method(symbolic, target, false)?;
        self.check_member_access(from, method.owner, method.access, &target.name)?;
        ensure!(
            method.access & STATIC == 0,
            LinkageFailure::new(
                Builtin::IncompatibleClassChangeError,
                format_args!("{}.{} is a static method", target.class, target.name),
            )
        );
        let receiver =
            self.protected_receiver(from, symbolic, method.owner, method.access, &target.name)?;
        let builtin = self.classes.builtin(method.owner);
        if builtin == Some(super::language::lookup::BUILTIN)
            && target.descriptor == super::language::var_handle::fields::FIND
            && matches!(
                target.name.as_str(),
                "findVarHandle" | "findStaticVarHandle"
            )
        {
            let search = self.var_handle_field_search(first_argument)?;
            let task = Task::VarHandleFind(target.name == "findStaticVarHandle", search);
            return Ok((self.request(task), receiver));
        }
        if builtin.is_some()
            && self.classes.target_release() >= 9
            && let Some(access) = resource::module::Access::method(target)
        {
            return Ok((self.scoped_resource(access, from), receiver));
        }
        if builtin == Some(Builtin::Class)
            && target.name == "newInstance"
            && target.descriptor == "()Ljava/lang/Object;"
        {
            return Ok((self.class_new_instance(from), receiver));
        }
        if builtin == Some(Builtin::ClassLoader) && target.name == "loadClass" {
            // Link the full name table for calls in the application. Creating a reflective
            // adapter for loadClass by itself should not pull in every host API.
            self.classes.load_runtime_classes();
        }
        if let Some(builtin) = builtin
            && let Some(operation) = Operation::find(builtin, &target.name, &target.descriptor)
        {
            if let Operation::Call(call) = operation {
                return Ok((self.reflect_call(from, call)?, receiver));
            }
            if let Some(trying) = operation.access_override() {
                self.enable_reflection()?;
                return Ok((self.request(Task::ReflectOverride(from, trying)), receiver));
            }
            if builtin == Builtin::Class
                && let Some(function) = self.scoped_reflection_lookup(
                    operation,
                    &method.method,
                    receiver_hint,
                    first_argument,
                )?
            {
                return Ok((function, receiver));
            }
        }
        let index = self.request(Task::Virtual(VirtualCall {
            receiver: symbolic,
            method: method.method,
        }));
        // The verifier accepts any reference for invokeinterface's receiver.
        Ok((index, if interface { OBJECT } else { receiver }))
    }

    pub fn get_class_hint(&self, function: u32, receiver: Option<Value>) -> Option<Hint> {
        if matches!(self.queue[function as usize], Task::ForNameSet(..)) {
            return Some(Hint::ClassSet(function));
        }
        if let Task::ForNameLiteral(scope, class) = &self.queue[function as usize] {
            let singleton = *scope == 0
                || (self.classes.builtin(*class).is_some()
                    && self.classes.name(*class).starts_with("java/"));
            return Some(if singleton {
                Hint::ClassLiteral(*class)
            } else {
                // The loader can already have a runtime-defined class of the same name.
                Hint::ClassByName(*class)
            });
        }
        let Some(Value::Ref(class)) = receiver else {
            return None;
        };
        // Verification permits arbitrary references where an interface is expected.
        // Array mirrors can also represent dynamically allocated array layouts.
        if class == OBJECT
            || self.classes.is_interface(class)
            || self.classes.component(class).is_some()
        {
            return None;
        }
        match &self.queue[function as usize] {
            Task::Virtual(call)
                if call.method.class == Builtin::Object.name()
                    && call.method.name == "getClass"
                    && call.method.descriptor == "()Ljava/lang/Class;" =>
            {
                Some(Hint::ClassBound(class))
            }
            _ => None,
        }
    }

    fn scoped_reflection_lookup(
        &mut self,
        operation: Operation,
        method: &MethodRef,
        receiver: Option<Hint>,
        first_argument: Option<Hint>,
    ) -> Result<Option<u32>> {
        let (Operation::Lookup { kind, public } | Operation::Enumerate { kind, public }) =
            operation
        else {
            return Ok(None);
        };
        let name =
            if matches!(operation, Operation::Lookup { .. }) && kind != MemberKind::Constructor {
                first_argument.and_then(|hint| match hint {
                    Hint::StringLiteral(index) => match &self.queue[index as usize] {
                        Task::Literal(units) => String::from_utf16(units).ok(),
                        _ => None,
                    },
                    _ => None,
                })
            } else {
                None
            };
        let inherited = public && kind != MemberKind::Constructor;
        match receiver {
            Some(Hint::ClassBound(base)) => {
                self.reflection
                    .query_subclasses(kind, base, inherited, name);
            }
            Some(hint @ (Hint::ClassLiteral(_) | Hint::ClassByName(_) | Hint::ClassSet(_))) => {
                let classes = match &hint {
                    Hint::ClassLiteral(class) | Hint::ClassByName(class) => {
                        std::slice::from_ref(class)
                    }
                    Hint::ClassSet(function) => {
                        let Task::ForNameSet(_, classes) = &self.queue[*function as usize] else {
                            unreachable!("finite Class.forName lookup");
                        };
                        classes.as_slice()
                    }
                    _ => unreachable!(),
                };
                let owners = if inherited {
                    classes
                        .iter()
                        .flat_map(|&class| {
                            self.classes
                                .ancestors(class)
                                .chain(self.classes.superinterfaces(class).iter().copied())
                        })
                        .collect()
                } else {
                    classes.iter().copied().collect()
                };
                self.reflection.query(kind, Some(owners), name);
            }
            _ if name.is_some() => self.reflection.query(kind, None, name),
            _ => return Ok(None),
        }
        self.enable_reflection()?;
        Ok(Some(
            self.request(Task::ScopedReflectLookup(method.clone())),
        ))
    }

    pub(super) fn field_updater_factory(
        &mut self,
        kind: concurrent::field_updater::Kind,
        caller: u32,
        target: Option<Hint>,
        name: Option<Hint>,
    ) -> Result<u32> {
        let declared_field = MethodRef {
            class: Builtin::Class.name().into(),
            name: "getDeclaredField".into(),
            descriptor: "(Ljava/lang/String;)Ljava/lang/reflect/Field;".into(),
        };
        let (lookup, _) =
            self.virtual_call_with_hints(caller, &declared_field, false, target, name)?;
        self.enable_reflection()?;
        self.reflection
            .invokes
            .insert((caller, Call::Get(Some(kind.primitive()))));
        let policy = self.request(Task::FieldUpdaterAccess(caller));
        Ok(self.request(Task::FieldUpdaterFactory(kind, caller, lookup, policy)))
    }

    fn reflect_call(&mut self, from: u32, call: Call) -> Result<u32> {
        self.enable_reflection()?;
        self.reflection.invokes.insert((from, call));
        Ok(self.request(Task::ReflectInvoke(from, call)))
    }

    pub fn special_call(
        &mut self,
        from: u32,
        target: &MethodRef,
        interface: bool,
    ) -> Result<(u32, u32)> {
        let selected = self.special_method(from, target, interface)?;
        let index = self.request(Task::Method(selected.method));
        Ok((index, from))
    }

    pub(super) fn reflect_missing_executable(&mut self) -> u32 {
        self.request(Task::ReflectMissingExecutable)
    }

    pub fn constant_special_handle(
        &mut self,
        from: u32,
        target: &MethodRef,
        interface: bool,
    ) -> Result<(u32, bool)> {
        let selected = self.special_method(from, target, interface)?;
        self.check_member_access(from, selected.owner, selected.access, &target.name)?;
        // OpenJDK 11 and 17 try to repeat this lookup from the interface's absent superclass.
        ensure!(
            self.classes.target_release() >= 21
                || target.class != "java/lang/Object"
                || !self.classes.is_interface(from),
            LinkageFailure::with_message(
                Builtin::IllegalArgumentException,
                format_args!("nothing to resolve")
            )
        );
        let varargs = selected.access & crate::java::classfile::VARARGS != 0;
        Ok((self.request(Task::Method(selected.method)), varargs))
    }

    fn special_method(
        &mut self,
        from: u32,
        target: &MethodRef,
        interface: bool,
    ) -> Result<MethodSlot> {
        ensure!(
            !target.name.starts_with('<'),
            "invalid special call to {}",
            target.name
        );
        let symbolic = self.method_owner(from, target, interface)?;
        ensure!(
            if interface {
                from == symbolic || self.classes.interfaces(from).contains(&symbolic)
            } else {
                self.classes.is_subclass(from, symbolic)
            },
            LinkageFailure::with_message(
                Builtin::IncompatibleClassChangeError,
                format_args!(
                    "invokespecial requires the current type, a superclass or a direct superinterface"
                )
            )
        );
        let resolved = self.find_method(symbolic, target, false)?;
        self.check_member_access(from, resolved.owner, resolved.access, &target.name)?;
        ensure!(
            resolved.access & STATIC == 0,
            LinkageFailure::new(
                Builtin::IncompatibleClassChangeError,
                format_args!("invokespecial requires an instance method"),
            )
        );
        let selected = if !interface && from != symbolic {
            let parent = self.classes.parent(from).context("missing superclass")?;
            self.find_method(parent, target, false)?
        } else {
            resolved
        };
        ensure!(
            selected.access & STATIC == 0,
            LinkageFailure::new(
                Builtin::IncompatibleClassChangeError,
                format_args!("invokespecial requires an instance method"),
            )
        );
        ensure!(
            selected.access & ABSTRACT == 0,
            LinkageFailure::new(
                Builtin::AbstractMethodError,
                format_args!("invokespecial requires a concrete method"),
            )
        );
        Ok(selected)
    }

    fn method_owner(&mut self, from: u32, reference: &MethodRef, interface: bool) -> Result<u32> {
        let owner = self.classes.load(&reference.class)?;
        self.check_class_access(from, owner)?;
        ensure!(
            interface == self.classes.is_interface(owner),
            LinkageFailure::new(
                Builtin::IncompatibleClassChangeError,
                format_args!(
                    "method reference has the wrong kind for {}",
                    reference.class
                ),
            )
        );
        Ok(owner)
    }

    fn find_method(&self, class: u32, reference: &MethodRef, exact: bool) -> Result<MethodSlot> {
        let declared = if exact {
            self.declared_method(class, reference)
        } else if self.classes.is_interface(class) {
            self.declared_method(class, reference).or_else(|| {
                self.declared_method(OBJECT, reference)
                    .filter(|method| method.access & (PUBLIC | STATIC) == PUBLIC)
            })
        } else {
            self.classes
                .ancestors(class)
                .find_map(|owner| self.declared_method(owner, reference))
        };
        if let Some(method) = declared {
            return Ok(method);
        }
        if !exact {
            let candidates = self.inherited_interface_methods(class, reference);
            if let Ok(method) = self.default_method(&candidates) {
                return Ok(method.clone());
            }
            if let Some(method) = candidates.into_iter().next() {
                return Ok(method);
            }
        }
        let detail = format!(
            "missing method {}.{}{}",
            reference.class, reference.name, reference.descriptor
        );
        // A runtime class can have API members that javawc has yet to implement.
        let object_method = matches!(
            (reference.name.as_str(), reference.descriptor.as_str()),
            ("clone", "()Ljava/lang/Object;")
                | ("hashCode", "()I")
                | (
                    "notify" | "notifyAll" | "wait" | "finalize" | "registerNatives",
                    "()V"
                )
                | ("wait", "(J)V" | "(JI)V")
        );
        if self.classes.file(class).is_some()
            && (exact || self.archive_member_hierarchy(class) && !object_method)
        {
            return Err(
                LinkageFailure::new(Builtin::NoSuchMethodError, format_args!("{detail}")).into(),
            );
        }
        bail!("{detail}")
    }

    fn archive_member_hierarchy(&self, class: u32) -> bool {
        self.classes.file(class).is_some()
            && self
                .classes
                .ancestors(class)
                .chain(self.classes.superinterfaces(class).iter().copied())
                .all(|owner| {
                    self.classes
                        .builtin(owner)
                        .is_none_or(|builtin| builtin == Builtin::Object || builtin.is_marker())
                })
    }

    fn declared_method(&self, owner: u32, reference: &MethodRef) -> Option<MethodSlot> {
        let access = if self.proxies.contains(owner) {
            if reference.name == CONSTRUCTOR
                && reference.descriptor == "(Ljava/lang/reflect/InvocationHandler;)V"
            {
                PUBLIC
            } else {
                self.proxies
                    .method(owner, &reference.name, &reference.descriptor, self)?;
                PUBLIC | FINAL
            }
        } else if self.classes.builtin(owner).is_some() {
            self.classes
                .builtin_method(owner, &reference.name, &reference.descriptor)?
                .access(self.classes.target_release())
        } else {
            self.classes
                .file(owner)?
                .methods
                .iter()
                .find(|method| {
                    method.name == reference.name && method.descriptor == reference.descriptor
                })?
                .access
        };
        let mut method = reference.clone();
        method.class = self.classes.name(owner).into();
        Some(MethodSlot {
            owner,
            access,
            method,
        })
    }

    fn inherited_interface_methods(&self, class: u32, method: &MethodRef) -> Vec<MethodSlot> {
        self.classes
            .superinterfaces(class)
            .iter()
            .copied()
            .filter_map(|owner| self.declared_method(owner, method))
            .filter(|method| method.access & (PRIVATE | STATIC) == 0)
            .collect()
    }

    fn default_method<'a>(
        &self,
        candidates: &'a [MethodSlot],
    ) -> std::result::Result<&'a MethodSlot, Builtin> {
        let mut defaults = candidates
            .iter()
            .filter(|method| method.access & ABSTRACT == 0)
            .filter(|method| {
                !candidates.iter().any(|other| {
                    other.owner != method.owner
                        && self.classes.is_assignable(other.owner, method.owner)
                })
            });
        let method = defaults.next().ok_or(Builtin::AbstractMethodError)?;
        if defaults.next().is_some() {
            Err(Builtin::IncompatibleClassChangeError)
        } else {
            Ok(method)
        }
    }

    pub fn field(
        &mut self,
        from: u32,
        current: &MethodRef,
        reference: &FieldRef,
        is_static: bool,
        write: bool,
    ) -> Result<FieldSlot> {
        self.field_slot(from, Some(current), reference, is_static, write)
    }

    pub fn constant_field(
        &mut self,
        from: u32,
        reference: &FieldRef,
        is_static: bool,
    ) -> Result<FieldSlot> {
        self.field_slot(from, None, reference, is_static, false)
    }

    fn field_slot(
        &mut self,
        from: u32,
        current: Option<&MethodRef>,
        reference: &FieldRef,
        is_static: bool,
        write: bool,
    ) -> Result<FieldSlot> {
        let symbolic = self.classes.load(&reference.class)?;
        self.check_class_access(from, symbolic)?;
        if let Some(slot) = self.system_stream(symbolic, reference, is_static, write)? {
            return Ok(slot);
        }
        let mut pending = vec![symbolic];
        let mut visited = HashSet::new();
        while let Some(owner) = pending.pop() {
            if !visited.insert(owner) {
                continue;
            }
            if let Some(slot) = self.object_constant_field(owner, reference, is_static, write)? {
                let builtin = self.classes.builtin(owner).expect("runtime constant owner");
                self.check_member_access(
                    from,
                    owner,
                    object_constant_access(builtin),
                    &reference.name,
                )?;
                return Ok(slot);
            }
            if let Some(field) = self.literal_field(owner, reference) {
                self.check_member_access(from, owner, field.access, &reference.name)?;
                ensure!(
                    is_static,
                    LinkageFailure::new(
                        Builtin::IncompatibleClassChangeError,
                        format_args!("{}.{} is a static field", reference.class, reference.name)
                    )
                );
                ensure!(
                    !write,
                    LinkageFailure::new(
                        Builtin::IllegalAccessError,
                        format_args!("{}.{} is a final field", reference.class, reference.name)
                    )
                );
                return Ok(self.literal_constant(owner, field));
            }
            if let Some((mut slot, access)) = self.builtin_instance_field(owner, reference) {
                self.check_member_access(from, owner, access, &reference.name)?;
                ensure!(
                    !is_static,
                    LinkageFailure::new(
                        Builtin::IncompatibleClassChangeError,
                        format_args!(
                            "{}.{} is an instance field",
                            reference.class, reference.name
                        ),
                    )
                );
                ensure!(
                    access & FINAL == 0
                        || !write
                        || from == owner
                            && current.is_some_and(|method| method.name == CONSTRUCTOR),
                    LinkageFailure::new(
                        Builtin::IllegalAccessError,
                        format_args!(
                            "final field {}.{} must be written in {CONSTRUCTOR}",
                            reference.class, reference.name
                        ),
                    )
                );
                slot.receiver =
                    self.protected_receiver(from, symbolic, owner, access, &reference.name)?;
                return Ok(slot);
            }
            if !self.classes.is_interface(owner) {
                pending.extend(self.classes.parent(owner));
            }
            pending.extend(self.classes.interfaces(owner).iter().rev().copied());
            let Some(file) = self.classes.file(owner) else {
                continue;
            };
            let Some(position) = file.fields.iter().position(|field| {
                field.name == reference.name && field.descriptor == reference.descriptor
            }) else {
                continue;
            };
            let field = &file.fields[position];
            self.check_member_access(from, owner, field.access, &field.name)?;
            ensure!(
                (field.access & STATIC != 0) == is_static,
                LinkageFailure::new(
                    Builtin::IncompatibleClassChangeError,
                    format_args!("static/instance mismatch on {}.{}", file.name, field.name),
                )
            );
            let receiver = if is_static {
                symbolic
            } else {
                self.protected_receiver(from, symbolic, owner, field.access, &field.name)?
            };
            if field.access & FINAL != 0 && write {
                let initializer = if is_static {
                    CLASS_INITIALIZER
                } else {
                    CONSTRUCTOR
                };
                ensure!(
                    from == owner && current.is_some_and(|method| method.name == initializer),
                    LinkageFailure::new(
                        Builtin::IllegalAccessError,
                        format_args!(
                            "final field {}.{} must be written in {initializer}",
                            file.name, field.name
                        ),
                    )
                );
            }
            let mut slot = self.field_storage(owner, &file, position, reference)?;
            slot.receiver = receiver;
            return Ok(slot);
        }
        let detail = format!(
            "missing field {}.{}:{}",
            reference.class, reference.name, reference.descriptor
        );
        if self.archive_member_hierarchy(symbolic) {
            return Err(
                LinkageFailure::new(Builtin::NoSuchFieldError, format_args!("{detail}")).into(),
            );
        }
        bail!("{detail}")
    }

    pub fn reflected_field_storage(&mut self, member: &Member) -> Result<FieldSlot> {
        let owner = member.owner;
        if let Some((slot, _)) = self.builtin_instance_field(owner, &member.reference) {
            return Ok(slot);
        }
        if let Some(slot) = self.system_stream(owner, &member.reference, true, false)? {
            return Ok(slot);
        }
        if let Some(slot) = self.object_constant_field(owner, &member.reference, true, false)? {
            return Ok(slot);
        }
        if let Some(field) = self.literal_field(owner, &member.reference) {
            return Ok(self.literal_constant(owner, field));
        }
        let file = self.classes.file(owner).with_context(|| {
            format!(
                "missing reflected field layout for {}.{}:{}",
                member.reference.class, member.reference.name, member.reference.descriptor,
            )
        })?;
        let position = file
            .fields
            .iter()
            .position(|field| {
                field.name == member.reference.name
                    && field.descriptor == member.reference.descriptor
            })
            .context("missing reflected field declaration")?;
        self.field_storage(owner, &file, position, &member.reference)
    }

    fn builtin_instance_field(
        &mut self,
        owner: u32,
        reference: &FieldRef,
    ) -> Option<(FieldSlot, u16)> {
        let (index, kind, access) = match (
            self.classes.builtin(owner)?,
            reference.name.as_str(),
            reference.descriptor.as_str(),
        ) {
            (Builtin::FilterOutputStream, "out", "Ljava/io/OutputStream;") => (
                super::print_stream::OUT,
                Value::Ref(self.classes.load_builtin(Builtin::OutputStream)),
                PROTECTED,
            ),
            (Builtin::UrlConnection, "url", "Ljava/net/URL;") => (
                0,
                Value::Ref(self.classes.load_builtin(Builtin::Url)),
                PROTECTED,
            ),
            (Builtin::UrlConnection, "useCaches", "Z") => {
                (resource::URL_CONNECTION_USE_CACHES, Value::Int, PROTECTED)
            }
            (Builtin::BufferedOutputStream, "buf", "[B") => (
                resource::output::BUFFER,
                Value::Ref(self.classes.load("[B").ok()?),
                PROTECTED,
            ),
            (Builtin::BufferedOutputStream, "count", "I") => {
                (resource::output::COUNT, Value::Int, PROTECTED)
            }
            (Builtin::Writer(super::writers::Class::CharArrayWriter), "buf", "[C") => (
                super::writers::char_array::BUFFER,
                Value::Ref(self.classes.load("[C").ok()?),
                PROTECTED,
            ),
            (Builtin::Writer(super::writers::Class::CharArrayWriter), "count", "I") => {
                (super::writers::char_array::COUNT, Value::Int, PROTECTED)
            }
            (Builtin::DataOutputStream, "written", "I") => {
                (resource::data_output::WRITTEN, Value::Int, PROTECTED)
            }
            (Builtin::Document(super::documents::Class::StreamTokenizer), "ttype", "I") => (
                super::documents::stream_tokenizer::TTYPE,
                Value::Int,
                PUBLIC,
            ),
            (Builtin::Document(super::documents::Class::StreamTokenizer), "nval", "D") => (
                super::documents::stream_tokenizer::NVAL,
                Value::Double,
                PUBLIC,
            ),
            (
                Builtin::Document(super::documents::Class::StreamTokenizer),
                "sval",
                "Ljava/lang/String;",
            ) => (
                super::documents::stream_tokenizer::SVAL,
                Value::Ref(self.classes.load_builtin(Builtin::String)),
                PUBLIC,
            ),
            (Builtin::Text(super::text::Class::DateFormat), "calendar", "Ljava/util/Calendar;") => {
                (
                    super::text::date_format::CALENDAR,
                    Value::Ref(
                        self.classes
                            .load_builtin(Builtin::Calendar(super::calendar::Class::Calendar)),
                    ),
                    PROTECTED,
                )
            }
            (
                Builtin::ZipReader(super::zip_reader::Class::Deflating),
                "def",
                "Ljava/util/zip/Deflater;",
            ) => (
                super::zip_reader::output::DEF,
                Value::Ref(
                    self.classes
                        .load_builtin(Builtin::ZipReader(super::zip_reader::Class::Deflater)),
                ),
                PROTECTED,
            ),
            (Builtin::ZipReader(super::zip_reader::Class::Deflating), "buf", "[B") => (
                super::zip_reader::output::BUFFER,
                Value::Ref(self.classes.load("[B").ok()?),
                PROTECTED,
            ),
            (
                Builtin::ZipReader(super::zip_reader::Class::Inflating),
                "inf",
                "Ljava/util/zip/Inflater;",
            ) => (
                super::zip_reader::inflating::DEF,
                Value::Ref(
                    self.classes
                        .load_builtin(Builtin::ZipReader(super::zip_reader::Class::Inflater)),
                ),
                PROTECTED,
            ),
            (Builtin::ZipReader(super::zip_reader::Class::Inflating), "buf", "[B") => (
                super::zip_reader::inflating::BUFFER,
                Value::Ref(self.classes.load("[B").ok()?),
                PROTECTED,
            ),
            (Builtin::ZipReader(super::zip_reader::Class::Inflating), "len", "I") => (
                super::zip_reader::inflating::BUFFER_LEN,
                Value::Int,
                PROTECTED,
            ),
            (
                Builtin::ZipReader(super::zip_reader::Class::GzipOutput),
                "crc",
                "Ljava/util/zip/CRC32;",
            ) => (
                super::zip_reader::output::CRC,
                Value::Ref(
                    self.classes
                        .load_builtin(Builtin::ZipReader(super::zip_reader::Class::Crc)),
                ),
                PROTECTED,
            ),
            (
                Builtin::ZipReader(super::zip_reader::Class::Attributes),
                "map",
                "Ljava/util/Map;",
            ) => (
                super::zip_reader::manifest::attributes::BACKING,
                Value::Ref(
                    self.classes
                        .load_builtin(Builtin::Collections(collections::Class::Map)),
                ),
                PROTECTED,
            ),
            (Builtin::IoException(exceptions::io::Class::OptionalData), "length", "I") => {
                (exceptions::io::OPTIONAL_LENGTH, Value::Int, PUBLIC)
            }
            (
                Builtin::ZipReader(super::zip_reader::Class::GzipInput),
                "crc",
                "Ljava/util/zip/CRC32;",
            ) => (
                super::zip_reader::gzip_input::CRC,
                Value::Ref(
                    self.classes
                        .load_builtin(Builtin::ZipReader(super::zip_reader::Class::Crc)),
                ),
                PROTECTED,
            ),
            (Builtin::ZipReader(super::zip_reader::Class::GzipInput), "eos", "Z") => {
                (super::zip_reader::gzip_input::EOS, Value::Int, PROTECTED)
            }
            (Builtin::IoException(exceptions::io::Class::OptionalData), "eof", "Z") => {
                (exceptions::io::OPTIONAL_EOF, Value::Int, PUBLIC)
            }
            (
                Builtin::IoException(exceptions::io::Class::WriteAborted),
                "detail",
                "Ljava/lang/Exception;",
            ) => (
                exceptions::io::ABORT_DETAIL,
                Value::Ref(self.classes.load_builtin(Builtin::Exception)),
                PUBLIC,
            ),
            (Builtin::FilterInputStream, "in", "Ljava/io/InputStream;") => (
                resource::filter::IN,
                Value::Ref(self.classes.load_builtin(Builtin::InputStream)),
                PROTECTED | crate::java::classfile::VOLATILE,
            ),
            (Builtin::SequenceInputStream, "e", "Ljava/util/Enumeration;") => (
                resource::sequence::ELEMENTS,
                Value::Ref(
                    self.classes
                        .load_builtin(Builtin::Collections(collections::Class::Enumeration)),
                ),
                if self.classes.target_release() >= 21 {
                    PRIVATE | FINAL
                } else {
                    0
                },
            ),
            (Builtin::SequenceInputStream, "in", "Ljava/io/InputStream;") => (
                resource::sequence::CURRENT,
                Value::Ref(self.classes.load_builtin(Builtin::InputStream)),
                if self.classes.target_release() >= 21 {
                    PRIVATE
                } else {
                    0
                },
            ),
            (Builtin::PushbackInputStream, "buf", "[B") => (
                resource::data_input::pushback::BUFFER,
                Value::Ref(self.classes.load("[B").ok()?),
                PROTECTED,
            ),
            (Builtin::PushbackInputStream, "pos", "I") => (
                resource::data_input::pushback::POSITION,
                Value::Int,
                PROTECTED,
            ),
            (Builtin::DigestInputStream, "digest", "Ljava/security/MessageDigest;") => (
                resource::filter::DIGEST,
                Value::Ref(
                    self.classes
                        .load_builtin(Builtin::Crypto(super::crypto::Class::MessageDigest)),
                ),
                PROTECTED,
            ),
            (Builtin::Document(super::documents::Class::DomException), "code", "S") => {
                (super::documents::dom::EXCEPTION_CODE, Value::Int, PUBLIC)
            }
            (
                Builtin::Document(super::documents::Class::CharacterReader),
                "lock",
                "Ljava/lang/Object;",
            ) => (super::documents::READER_LOCK, Value::Ref(OBJECT), PROTECTED),
            (Builtin::Document(super::documents::Class::CharacterReader), "skipBuffer", "[C") => (
                super::documents::READER_SKIP_BUFFER,
                Value::Ref(self.classes.load("[C").ok()?),
                PRIVATE,
            ),
            (Builtin::Concurrent(concurrent::Class::AtomicInteger), "value", "I") => (
                concurrent::ATOMIC_VALUE,
                Value::Int,
                PRIVATE | crate::java::classfile::VOLATILE,
            ),
            (Builtin::Instant, "seconds", "J") => {
                (super::instant::SECONDS, Value::Long, PRIVATE | FINAL)
            }
            (Builtin::Instant, "nanos", "I") => {
                (super::instant::NANOS, Value::Int, PRIVATE | FINAL)
            }
            (Builtin::Period, "years", "I") => (super::period::YEARS, Value::Int, PRIVATE | FINAL),
            (Builtin::Period, "months", "I") => {
                (super::period::MONTHS, Value::Int, PRIVATE | FINAL)
            }
            (Builtin::Period, "days", "I") => (super::period::DAYS, Value::Int, PRIVATE | FINAL),
            (Builtin::DateTimeParseException, "parsedString", "Ljava/lang/String;") => (
                super::temporal::PARSED_TEXT,
                Value::Ref(self.runtime_string()),
                PRIVATE | FINAL,
            ),
            (Builtin::DateTimeParseException, "errorIndex", "I") => {
                (super::temporal::ERROR_INDEX, Value::Int, PRIVATE | FINAL)
            }
            (Builtin::Concurrent(concurrent::Class::AtomicLong), "value", "J") => (
                concurrent::ATOMIC_VALUE,
                Value::Long,
                PRIVATE | crate::java::classfile::VOLATILE,
            ),
            (Builtin::Concurrent(concurrent::Class::AtomicIntegerArray), "array", "[I") => (
                concurrent::ATOMIC_VALUE,
                Value::Ref(self.classes.load("[I").ok()?),
                PRIVATE | FINAL,
            ),
            (Builtin::Concurrent(concurrent::Class::AtomicLongArray), "array", "[J") => (
                concurrent::ATOMIC_VALUE,
                Value::Ref(self.classes.load("[J").ok()?),
                PRIVATE | FINAL,
            ),
            (
                Builtin::Concurrent(concurrent::Class::AtomicReferenceArray),
                "array",
                "[Ljava/lang/Object;",
            ) => (
                concurrent::ATOMIC_VALUE,
                Value::Ref(self.classes.load("[Ljava/lang/Object;").ok()?),
                PRIVATE | FINAL,
            ),
            (Builtin::Collections(collections::Class::Uuid), "mostSigBits", "J") => {
                (collections::uuid::MOST, Value::Long, PRIVATE | FINAL)
            }
            (Builtin::Collections(collections::Class::Uuid), "leastSigBits", "J") => {
                (collections::uuid::LEAST, Value::Long, PRIVATE | FINAL)
            }
            (super::desktop::rectangle::OWNER, name, "I") => {
                (super::desktop::rectangle::slot(name)?, Value::Int, PUBLIC)
            }
            (super::desktop::point::OWNER, "x", "I") => (0, Value::Int, PUBLIC),
            (super::desktop::point::OWNER, "y", "I") => (1, Value::Int, PUBLIC),
            (Builtin::Compiler(class), name, descriptor) => {
                let &(index, access, _, _) = class.instance_fields().iter().find(
                    |&&(_, _, field_name, field_descriptor)| {
                        field_name == name && field_descriptor == descriptor
                    },
                )?;
                let kind = field_type(descriptor, |name| self.classes.load(name)).ok()?;
                (index, kind, access)
            }
            (Builtin::Naming(class), name, descriptor) => {
                let &(index, access, _, _) = class.instance_fields().iter().find(
                    |&&(_, _, field_name, field_descriptor)| {
                        field_name == name && field_descriptor == descriptor
                    },
                )?;
                let kind = field_type(descriptor, |name| self.classes.load(name)).ok()?;
                (index, kind, access)
            }
            (Builtin::Beans(class), name, descriptor) => {
                let &(index, access, _, _) = class.instance_fields().iter().find(
                    |&&(_, _, field_name, field_descriptor)| {
                        field_name == name && field_descriptor == descriptor
                    },
                )?;
                let kind = field_type(descriptor, |name| self.classes.load(name)).ok()?;
                (index, kind, access)
            }
            (Builtin::Sql(class), name, descriptor) => {
                let &(index, access, _, _) = class.instance_fields().iter().find(
                    |&&(_, _, field_name, field_descriptor)| {
                        field_name == name && field_descriptor == descriptor
                    },
                )?;
                let kind = field_type(descriptor, |name| self.classes.load(name)).ok()?;
                (index, kind, access)
            }
            (
                Builtin::CommandLine(super::command_line::Class::UnmatchedQuote),
                "variableName",
                "Ljava/lang/String;",
            ) => (
                super::command_line::VARIABLE_NAME,
                Value::Ref(self.runtime_string()),
                PUBLIC | FINAL,
            ),
            (Builtin::Collections(collections::Class::AbstractList), "modCount", "I") => {
                (collections::LIST_MOD_COUNT, Value::Int, PROTECTED)
            }
            (
                Builtin::Collections(collections::Class::Properties),
                "defaults",
                "Ljava/util/Properties;",
            ) => (
                collections::map::PROPERTY_DEFAULTS,
                Value::Ref(owner),
                collections::map::defaults_field_access(self.classes.target_release()),
            ),
            (
                Builtin::Collections(collections::Class::Vector),
                "elementData",
                "[Ljava/lang/Object;",
            ) => (
                collections::vector::ELEMENT_DATA,
                Value::Ref(self.classes.load("[Ljava/lang/Object;").ok()?),
                PROTECTED,
            ),
            (Builtin::Collections(collections::Class::Vector), "elementCount", "I") => {
                (collections::vector::ELEMENT_COUNT, Value::Int, PROTECTED)
            }
            (Builtin::Collections(collections::Class::Vector), "capacityIncrement", "I") => (
                collections::vector::CAPACITY_INCREMENT,
                Value::Int,
                PROTECTED,
            ),
            (Builtin::MissingResourceException, "className", "Ljava/lang/String;") => (
                exceptions::RESOURCE_CLASS,
                Value::Ref(self.runtime_string()),
                PRIVATE,
            ),
            (Builtin::MissingResourceException, "key", "Ljava/lang/String;") => (
                exceptions::RESOURCE_KEY,
                Value::Ref(self.runtime_string()),
                PRIVATE,
            ),
            (
                Builtin::Collections(collections::Class::ResourceBundle),
                "parent",
                "Ljava/util/ResourceBundle;",
            ) => (collections::BUNDLE_PARENT, Value::Ref(owner), PROTECTED),
            _ => return None,
        };
        Some((
            FieldSlot {
                owner,
                receiver: owner,
                index,
                kind,
                is_final: access & FINAL != 0,
            },
            access,
        ))
    }

    fn literal_field(
        &self,
        owner: u32,
        reference: &FieldRef,
    ) -> Option<&'static super::declarations::LiteralField> {
        let builtin = self.classes.builtin(owner)?;
        super::declarations::literal_fields(builtin, self.classes.target_release())
            .find(|field| reference.name == field.name && reference.descriptor == field.descriptor)
    }

    fn literal_constant(
        &mut self,
        owner: u32,
        field: &super::declarations::LiteralField,
    ) -> FieldSlot {
        let kind = match &field.value {
            Literal::Number(number) => Value::literal(*number).0,
            Literal::String(units) => self.string_literal(units).0,
            Literal::Class(_) => unreachable!("class tokens are not literal field values"),
        };
        let reference = FieldRef {
            class: self.classes.name(owner).into(),
            name: field.name.into(),
            descriptor: field.descriptor.into(),
        };
        let index = *self.fields.entry(reference).or_insert_with(|| {
            let index = self.globals.len() as u32;
            self.globals.push(kind);
            index
        });
        FieldSlot {
            owner,
            index,
            kind,
            receiver: owner,
            is_final: field.access & FINAL != 0,
        }
    }

    fn initialize_literals(&self, owner: u32) -> Vec<W<'static>> {
        let Some(builtin) = self.classes.builtin(owner) else {
            return Vec::new();
        };
        let mut code = Vec::new();
        for field in super::declarations::literal_fields(builtin, self.classes.target_release()) {
            let reference = FieldRef {
                class: self.classes.name(owner).into(),
                name: field.name.into(),
                descriptor: field.descriptor.into(),
            };
            let Some(&slot) = self.fields.get(&reference) else {
                continue;
            };
            let value = match &field.value {
                Literal::Number(number) => Value::literal(*number).1,
                Literal::String(units) => W::Call(self.indices[&Task::Literal(units.clone())]),
                Literal::Class(_) => unreachable!("class tokens are not literal field values"),
            };
            code.extend([value, W::GlobalSet(slot)]);
        }
        code
    }

    fn field_storage(
        &mut self,
        owner: u32,
        file: &crate::java::classfile::ClassFile,
        position: usize,
        reference: &FieldRef,
    ) -> Result<FieldSlot> {
        let field = &file.fields[position];
        let kind = field_type(&field.descriptor, |name| {
            self.classes.verification_type(name)
        })?;
        let index = if field.access & STATIC != 0 {
            if let Some(constant) = field.constant
                && let Literal::String(units) = file.literal(constant)?
            {
                self.string_literal(&units);
            }
            let mut field_ref = reference.clone();
            field_ref.class = file.name.clone();
            *self.fields.entry(field_ref).or_insert_with(|| {
                let index = self.globals.len() as u32;
                self.globals.push(kind);
                index
            })
        } else {
            let local = file.fields[..position]
                .iter()
                .filter(|field| field.access & STATIC == 0)
                .count();
            self.classes.field_index(owner, local)
        };
        Ok(FieldSlot {
            owner,
            index,
            kind,
            receiver: owner,
            is_final: field.access & FINAL != 0,
        })
    }

    fn system_stream(
        &mut self,
        class: u32,
        reference: &FieldRef,
        is_static: bool,
        write: bool,
    ) -> Result<Option<FieldSlot>> {
        if self.classes.builtin(class) != Some(Builtin::System) {
            return Ok(None);
        }
        let slot = match (reference.name.as_str(), reference.descriptor.as_str()) {
            ("out", "Ljava/io/PrintStream;") => self.system_stream_slot(class, 0),
            ("err", "Ljava/io/PrintStream;") => self.system_stream_slot(class, 1),
            ("in", "Ljava/io/InputStream;") => {
                let stream = self.classes.load_builtin(Builtin::InputStream);
                FieldSlot {
                    owner: class,
                    index: self.standard_input()?.index,
                    kind: Value::Ref(stream),
                    receiver: class,
                    is_final: true,
                }
            }
            _ => return Ok(None),
        };
        check_static_final_field("java/lang/System", &reference.name, is_static, write)?;
        Ok(Some(slot))
    }

    pub(super) fn standard_input(&mut self) -> Result<resource::buffered::InputField> {
        if let Some(input) = self.standard_input {
            return Ok(input);
        }
        let input = resource::buffered::InputField::new(self)?;
        self.standard_input = Some(input);
        Ok(input)
    }

    pub(super) fn standard_line_input(&mut self) -> u32 {
        if let Some(input) = self.standard_line_input {
            return input;
        }
        let kind = self.builtin_instance(Builtin::DecodedInput);
        let input = self.global(Value::Ref(kind));
        self.standard_line_input = Some(input);
        input
    }

    pub(super) fn standard_output(&mut self) -> (u32, u32) {
        let class = self.classes.load_builtin(Builtin::System);
        let stream = self.system_stream_slot(class, 0);
        (self.initialize(class), stream.index)
    }

    pub fn standard_error(&mut self) -> (u32, u32) {
        let class = self.classes.load_builtin(Builtin::System);
        let stream = self.system_stream_slot(class, 1);
        (self.initialize(class), stream.index)
    }

    fn system_stream_slot(&mut self, class: u32, slot: usize) -> FieldSlot {
        if self.streams_initialized.is_none() {
            self.streams_initialized = Some(self.global(Value::Int));
        }
        let stream = self.builtin_instance(Builtin::PrintStream);
        let kind = Value::Ref(stream);
        let index = *self.streams[slot].get_or_insert_with(|| {
            let index = self.globals.len() as u32;
            self.globals.push(kind);
            index
        });
        FieldSlot {
            owner: class,
            index,
            kind,
            receiver: class,
            is_final: true,
        }
    }

    fn object_constant_field(
        &mut self,
        owner: u32,
        reference: &FieldRef,
        is_static: bool,
        write: bool,
    ) -> Result<Option<FieldSlot>> {
        let Some(builtin) = self.classes.builtin(owner) else {
            return Ok(None);
        };
        if !object_constants(builtin, self.classes.target_release())
            .is_some_and(|names| names.contains(&reference.name.as_str()))
            || reference.descriptor
                != enums::descriptor(object_constant_declared_type(builtin, &reference.name))
        {
            return Ok(None);
        }
        check_static_final_field(builtin.name(), &reference.name, is_static, write)?;
        Ok(Some(self.object_constant(builtin, &reference.name)))
    }

    pub fn object_constant(&mut self, builtin: Builtin, name: &str) -> FieldSlot {
        let name = if builtin == Builtin::LocalTime && name == "MIDNIGHT" {
            "MIN"
        } else if builtin == super::desktop::color::CLASS {
            super::desktop::color::constant_name(name).unwrap_or(name)
        } else {
            name
        };
        let constant_type = object_constant_declared_type(builtin, name);
        let owner = if builtin == Builtin::Document(super::documents::Class::Value) {
            self.classes.load_builtin(builtin)
        } else {
            self.builtin_instance(builtin)
        };
        let reference = FieldRef {
            class: builtin.name().into(),
            name: name.into(),
            descriptor: enums::descriptor(constant_type),
        };
        let kind = Value::Ref(self.classes.load_builtin(constant_type));
        let index = *self.fields.entry(reference).or_insert_with(|| {
            let index = self.globals.len() as u32;
            self.globals.push(kind);
            index
        });
        FieldSlot {
            owner,
            index,
            kind,
            receiver: owner,
            is_final: true,
        }
    }

    pub(super) fn check_class_access(&self, from: u32, target: u32) -> Result<()> {
        let Some(target) = self.classes.array_element_class(target) else {
            return Ok(());
        };
        self.classes.check_type_access(
            self.classes.name(self.classes.defining_class(from)),
            target,
            true,
        )
    }

    fn member_access_allowed(
        &mut self,
        from: u32,
        owner: u32,
        flags: u16,
        same_package: Option<bool>,
    ) -> std::result::Result<bool, NestHostFailure> {
        if flags & PUBLIC != 0 || from == owner {
            return Ok(true);
        }
        if flags & PRIVATE != 0 {
            let caller = self.classes.resolve_nest_host(from)?;
            return Ok(caller == self.classes.resolve_nest_host(owner)?);
        }
        Ok(
            same_package.unwrap_or_else(|| self.same_package(from, owner))
                || flags & PROTECTED != 0 && self.classes.is_subclass(from, owner),
        )
    }

    fn check_member_access(&mut self, from: u32, owner: u32, flags: u16, name: &str) -> Result<()> {
        ensure!(
            self.member_access_allowed(from, owner, flags, None)
                .map_err(|failure| {
                    anyhow::Error::new(LinkageFailure::with_message(
                        Builtin::NoClassDefFoundError,
                        format_args!("{failure}"),
                    ))
                    .context(failure)
                })?,
            LinkageFailure::new(
                Builtin::IllegalAccessError,
                format_args!(
                    "{} cannot access {}.{name}",
                    self.classes.name(from),
                    self.classes.name(owner)
                ),
            )
        );
        Ok(())
    }

    fn protected_receiver(
        &self,
        from: u32,
        symbolic: u32,
        owner: u32,
        flags: u16,
        name: &str,
    ) -> Result<u32> {
        if flags & PROTECTED != 0 && !self.same_package(from, owner) {
            // The verifier requires a receiver compatible with both the symbolic
            // reference and the accessing subclass.
            if self.classes.is_subclass(symbolic, from) {
                Ok(symbolic)
            } else {
                ensure!(
                    self.classes.is_subclass(from, symbolic),
                    "incompatible protected receiver for {name}"
                );
                Ok(from)
            }
        } else {
            Ok(symbolic)
        }
    }

    fn same_package(&self, left: u32, right: u32) -> bool {
        package(self.classes.name(left)) == package(self.classes.name(right))
    }

    pub fn same_runtime_package(&self, left: u32, right: u32) -> bool {
        self.same_package(left, right)
            && self.caller_loader_scope(left) == self.caller_loader_scope(right)
    }

    fn allocated_receivers(&self) -> Vec<Vec<u32>> {
        let mut receivers = vec![Vec::new(); self.classes.count() as usize];
        // Allocated classes are ordered by layout id. Keep that order when
        // selecting targets, including when an interface is inherited twice.
        for &class in &self.allocated {
            for receiver in self.classes.ancestors(class) {
                if receiver == class || !self.classes.is_interface(receiver) {
                    receivers[receiver as usize].push(class);
                }
            }
            for &receiver in self.classes.superinterfaces(class) {
                if receiver != class && self.classes.is_interface(receiver) {
                    receivers[receiver as usize].push(class);
                }
            }
        }
        receivers
    }

    fn expand_virtual_calls(&mut self, deferred: &HashMap<u32, anyhow::Error>) -> Result<()> {
        let calls: Vec<_> = self
            .queue
            .iter()
            .enumerate()
            .filter(|(index, _)| !deferred.contains_key(&(*index as u32)))
            .filter_map(|(_, task)| match task {
                Task::Virtual(call) => Some(call.clone()),
                _ => None,
            })
            .collect();
        let mut allocated_receivers = Vec::new();
        let mut indexed_allocations = None;
        let mut array_candidates = HashMap::new();
        let mut candidate_state = None;
        for call in calls {
            // New dispatch targets can allocate exceptions while expanding these calls.
            let allocations = self.allocated.len();
            let interface = self.classes.is_interface(call.receiver);
            let array_receiver = call.receiver == OBJECT
                || self
                    .classes
                    .builtin(call.receiver)
                    .is_some_and(Builtin::is_marker);
            let assignable = if array_receiver || self.classes.component(call.receiver).is_some() {
                // Array covariance and the reference-array layout require the
                // complete array universe as well as explicitly allocated classes.
                let state = (
                    allocations,
                    self.classes.count(),
                    self.dynamic_arrays.map(|arrays| arrays.heap),
                );
                if candidate_state != Some(state) {
                    array_candidates.clear();
                    candidate_state = Some(state);
                }
                array_candidates
                    .entry(call.receiver)
                    .or_insert_with(|| {
                        let arrays = array_receiver.then_some(()).into_iter().flat_map(|_| {
                            self.classes
                                .java_types()
                                .filter(|&class| self.classes.component(class).is_some())
                                .chain(self.dynamic_arrays.map(|arrays| arrays.heap))
                        });
                        self.allocated
                            .iter()
                            .copied()
                            .chain(arrays)
                            .filter(|&class| self.classes.is_assignable(class, call.receiver))
                            .collect::<Vec<_>>()
                    })
                    .as_slice()
            } else {
                if indexed_allocations != Some(allocations) {
                    allocated_receivers = self.allocated_receivers();
                    indexed_allocations = Some(allocations);
                }
                allocated_receivers
                    .get(call.receiver as usize)
                    .map(Vec::as_slice)
                    .unwrap_or_default()
            };
            let implementations = self.implementations.get(&call);
            let candidates: Vec<_> = assignable
                .iter()
                .copied()
                .filter(|class| implementations.is_none_or(|targets| !targets.contains_key(class)))
                .collect();
            let owner = self.classes.load(&call.method.class)?;
            let overridable = self.find_method(owner, &call.method, true)?.access & PRIVATE == 0;
            for class in candidates {
                if overridable
                    && let Some((owner, method)) =
                        self.proxies
                            .method(class, &call.method.name, &call.method.descriptor, self)
                {
                    let target = DispatchTarget::Method(
                        self.request(Task::ProxyInvoke(class, owner, method)),
                    );
                    self.implementations
                        .entry(call.clone())
                        .or_default()
                        .insert(class, target);
                    continue;
                }
                if overridable
                    && let Some(method) = self
                        .annotation_instances
                        .proxy(class)
                        .and_then(|proxy| proxy.method(&call.method))
                {
                    let target =
                        DispatchTarget::Method(self.request(Task::AnnotationInvoke(class, method)));
                    self.implementations
                        .entry(call.clone())
                        .or_default()
                        .insert(class, target);
                    continue;
                }
                if overridable
                    && let Some(index) = self
                        .lambdas
                        .get(&class)
                        .and_then(|lambda| lambda.method(&call.method))
                {
                    let target =
                        DispatchTarget::Method(self.request(Task::LambdaInvoke(class, index)));
                    self.implementations
                        .entry(call.clone())
                        .or_default()
                        .insert(class, target);
                    continue;
                }
                let method = self.select_virtual(class, owner, &call.method)?;
                let target = match method {
                    Ok(method) if interface && method.access & (PUBLIC | PRIVATE) == 0 => {
                        DispatchTarget::Exception(self.exception(Builtin::IllegalAccessError))
                    }
                    Ok(method) if method.access & ABSTRACT != 0 => {
                        DispatchTarget::Exception(self.exception(Builtin::AbstractMethodError))
                    }
                    Ok(method) => DispatchTarget::Method(self.request(Task::Method(method.method))),
                    Err(error) => DispatchTarget::Exception(self.exception(error)),
                };
                self.implementations
                    .entry(call.clone())
                    .or_default()
                    .insert(class, target);
            }
        }
        Ok(())
    }

    fn select_virtual(
        &self,
        class: u32,
        base: u32,
        method: &MethodRef,
    ) -> Result<std::result::Result<MethodSlot, Builtin>> {
        let resolved = self.find_method(base, method, true)?;
        if resolved.access & PRIVATE != 0 {
            return Ok(Ok(resolved));
        }
        let interface = self.classes.is_interface(base);
        let path: Vec<_> = self
            .classes
            .ancestors(class)
            .take_while(|&owner| owner != base)
            .collect();
        let mut overrides = vec![resolved];
        for owner in path.into_iter().rev() {
            if let Some(candidate) = self.declared_method(owner, method)
                && candidate.access & (PRIVATE | STATIC) == 0
            {
                let mut can_override = false;
                for previous in &overrides {
                    if previous.access & (PUBLIC | PROTECTED) == 0
                        && !self.same_package(previous.owner, owner)
                    {
                        continue;
                    }
                    ensure!(
                        previous.access & FINAL == 0,
                        "{} overrides a final method",
                        candidate.method.class
                    );
                    can_override = true;
                }
                if can_override {
                    overrides.push(candidate);
                }
            }
        }
        if interface && overrides.len() == 1 {
            let candidates = self.inherited_interface_methods(class, method);
            Ok(self.default_method(&candidates).cloned())
        } else {
            Ok(Ok(overrides.pop().unwrap()))
        }
    }

    fn initialization(&mut self, class: u32) -> Result<Definition> {
        self.check_catch_dependencies(class);
        if self.verification_failures.contains_key(&class) {
            return Ok(Definition::Initializer {
                class,
                package: None,
                state: None,
                prerequisites: Vec::new(),
                body: None,
                failure: None,
            });
        }
        if self.classes.builtin(class) == Some(Builtin::System) {
            return Ok(Definition::System(
                self.classes.load_builtin(Builtin::PrintStream),
            ));
        }
        if let Some(builtin) = self.classes.builtin(class)
            && let Some(names) = object_constants(builtin, self.classes.target_release())
        {
            let initialized = self.object_constant(builtin, names[0]).index;
            let mut code = vec![
                W::GlobalGet(initialized),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ];
            for (ordinal, &name) in names.iter().enumerate().rev() {
                if builtin == super::desktop::color::CLASS
                    && super::desktop::color::constant_name(name) != Some(name)
                {
                    continue;
                }
                let field = self.object_constant(builtin, name).index;
                if builtin == Builtin::Collections(collections::Class::ImmutableCollections) {
                    collections::empty::emit_empty_list(name, self, &mut code)?;
                } else if let Builtin::Collections(class) = builtin
                    && let Some((_, implementation)) =
                        collections::empty::constant_types(class, name)
                {
                    let implementation =
                        self.builtin_instance(Builtin::Collections(implementation));
                    code.push(W::StructNewDefault(implementation));
                } else if builtin == super::language::comparator::order::REVERSE_NATURAL {
                    code.push(W::StructNewDefault(self.builtin_instance(builtin)));
                } else if builtin == Builtin::String {
                    let comparator =
                        self.builtin_instance(super::language::comparator::order::CASE_INSENSITIVE);
                    code.push(W::StructNewDefault(comparator));
                } else if builtin == Builtin::ZipReader(super::zip_reader::Class::AttributeName) {
                    super::zip_reader::manifest::attributes::emit_constant(
                        class, ordinal, self, &mut code,
                    );
                } else if builtin == Builtin::Wrapper(Primitive::Boolean) {
                    code.extend([
                        W::I32Const(i32::from(name == "TRUE")),
                        W::Call(self.wrapper_factory(Primitive::Boolean)),
                    ]);
                } else if builtin == Builtin::LocalDate(super::local_date::Class::Date) {
                    self.builtin_instance(builtin);
                    super::local_date::emit_constant(class, name, &mut code);
                } else if builtin == Builtin::LocalTime {
                    super::local_time::emit_constant(class, name, &mut code);
                } else if builtin == super::desktop::color::CLASS {
                    super::desktop::color::constant(name, class, &mut code);
                } else if builtin == Builtin::LocalDateTime {
                    super::local_date_time::emit_constant(class, name, self, &mut code);
                } else if builtin == Builtin::WeekFields {
                    super::chrono::week_fields::constant(class, name, self, &mut code)?;
                } else if builtin == Builtin::IsoFields {
                    super::chrono::week_unit::unit(name == "QUARTER_YEARS", self, &mut code);
                } else if builtin == Builtin::IsoDateUnit {
                    super::chrono::week_unit::constant(class, ordinal, self, &mut code);
                } else if matches!(builtin, Builtin::ChronoField | Builtin::ChronoUnit) {
                    super::chrono::emit_constant(builtin, ordinal, self, &mut code);
                } else if builtin == Builtin::Collections(collections::Class::Locale) {
                    collections::locale::emit_constant(class, name, self, &mut code);
                } else if builtin == Builtin::LoggingLevel {
                    super::logging::constant(class, ordinal, self, &mut code);
                } else if builtin == super::logging::jul::logger::LOGGER {
                    super::logging::jul::logger::global_constant(class, self, &mut code)?;
                } else if builtin == super::security_domain::Class::Policy.builtin() {
                    super::security_domain::policy::empty_value(self, &mut code);
                } else if builtin == Builtin::Instant {
                    super::instant::constant(name, class, &mut code);
                } else if matches!(
                    builtin,
                    Builtin::Period | Builtin::Http(super::http::Class::Duration)
                ) {
                    code.push(W::StructNewDefault(self.builtin_instance(builtin)));
                } else if builtin == Builtin::Nio(super::nio::Class::CoderResult) {
                    super::nio::coder_result::constant(name, self, &mut code);
                } else if super::filesystem::path::channel::socket::option::constant_type(builtin)
                    .is_some()
                {
                    super::filesystem::path::channel::socket::option::emit_constant(
                        builtin, ordinal, name, self, &mut code,
                    );
                } else if let Builtin::ZonedDateTime(kind) = builtin {
                    self.builtin_instance(builtin);
                    super::zoned_date_time::emit_constant(kind, class, name, self, &mut code)?;
                } else if builtin == Builtin::Http(super::http::Class::CookiePolicy) {
                    super::http::cookie_manager::constant(ordinal as i32, self, &mut code);
                } else if let Builtin::Http(
                    proxy @ (super::http::Class::Proxy | super::http::Class::ClientBuilder),
                ) = builtin
                {
                    super::http::proxy::constant(proxy, class, self, &mut code)?;
                } else if builtin == Builtin::Text(super::text::Class::MessageField) {
                    let field = self.builtin_instance(builtin);
                    code.extend([
                        W::Call(super::concat::word("message argument field", self)),
                        W::StructNew(field),
                    ]);
                } else if builtin == Builtin::Document(super::documents::Class::Value) {
                    super::documents::emit_json_constant(name, self, &mut code);
                } else if builtin == Builtin::Document(super::documents::Class::StandardCharsets) {
                    let (class, instructions) =
                        super::documents::streams::charset_constant(name, self);
                    code.extend(instructions);
                    code.push(W::StructNew(class));
                } else if builtin == Builtin::Crypto(super::crypto::Class::MathContext) {
                    super::crypto::math_context::constant(class, name, self, &mut code);
                } else if let Builtin::Crypto(
                    kind @ (super::crypto::Class::BigInteger | super::crypto::Class::BigDecimal),
                ) = builtin
                {
                    let value = match name {
                        "ONE" => 1,
                        "TWO" => 2,
                        "TEN" => 10,
                        _ => 0,
                    };
                    code.extend([
                        W::I64Const(value),
                        W::Call(
                            self.import(crate::wasm::archive_runtime::Import::BigIntegerFromLong),
                        ),
                    ]);
                    if kind == super::crypto::Class::BigDecimal {
                        code.push(W::I32Const(0));
                    }
                    code.push(W::StructNew(class));
                } else if builtin == Builtin::Crypto(super::crypto::Class::XmlSelectorPurpose) {
                    let text = name.to_ascii_lowercase().encode_utf16().collect::<Vec<_>>();
                    let literal = self.string_literal(&text).1;
                    code.extend([W::Call(literal), W::StructNew(class)]);
                } else if let Builtin::Crypto(
                    kind @ (super::crypto::Class::PssParameterSpec
                    | super::crypto::Class::MgfParameterSpec
                    | super::crypto::Class::NamedParameterSpec),
                ) = builtin
                {
                    super::crypto::emit_signature_constant(kind, name, self, &mut code);
                } else {
                    let name = self
                        .string_literal(&name.encode_utf16().collect::<Vec<_>>())
                        .1;
                    code.extend([W::Call(name), W::I32Const(ordinal as i32)]);
                    if builtin == Builtin::Concurrent(super::concurrent::Class::TimeUnit) {
                        code.push(W::I64Const(super::concurrent::time_unit::SCALES[ordinal]));
                    } else if builtin == Builtin::Compiler(super::compiler::Class::JavaFileKind) {
                        code.push(W::Call(super::concat::word(
                            super::compiler::file_extension(ordinal),
                            self,
                        )));
                    }
                    code.push(W::StructNew(class));
                }
                code.push(W::GlobalSet(field));
            }
            code.extend([W::End, W::End]);
            return Ok(Definition::Method(
                Signature {
                    params: Vec::new(),
                    result: None,
                },
                Body::new(
                    (matches!(
                        builtin,
                        Builtin::LoggingLevel | super::logging::jul::logger::LOGGER
                    ) || builtin == super::zoned_date_time::Class::ZoneId.builtin()
                        && self.classes.target_release() == 8)
                        .then_some(PAYLOAD),
                    code,
                ),
            ));
        }
        let file = self.classes.file(class);
        if file.is_none() && self.classes.defining_class(class) == class {
            return Ok(Definition::Initializer {
                class,
                package: None,
                state: None,
                prerequisites: Vec::new(),
                body: None,
                failure: None,
            });
        }
        let prerequisites = if self.classes.is_interface(class) {
            Vec::new()
        } else {
            let parent = self
                .classes
                .parent(class)
                .filter(|&parent| parent != OBJECT);
            parent
                .into_iter()
                .chain(self.default_interfaces(class))
                .map(|base| self.initialize(base))
                .collect::<Vec<_>>()
        };
        let initializer = file.as_ref().and_then(|file| {
            file.methods
                .iter()
                .find(|method| method.name == CLASS_INITIALIZER)
        });
        let body = if let Some(method) = initializer {
            let name = self.classes.name(class);
            ensure!(
                method.descriptor == "()V" && method.access & STATIC != 0,
                "invalid class initializer in {name}"
            );
            Some(self.request(Task::Method(MethodRef {
                class: name.into(),
                name: method.name.clone(),
                descriptor: method.descriptor.clone(),
            })))
        } else {
            None
        };
        let has_constants = file.as_ref().is_some_and(|file| {
            file.fields
                .iter()
                .any(|field| field.access & STATIC != 0 && field.constant.is_some())
        });
        let state = (!prerequisites.is_empty() || body.is_some() || has_constants).then(|| {
            let index = self.globals.len() as u32;
            self.globals.push(Value::Int);
            index
        });
        let failure = (!prerequisites.is_empty() || body.is_some()).then(|| {
            let saved_error = (self.classes.target_release() >= 17).then(|| {
                let throwable = self.classes.load_builtin(Builtin::Throwable);
                let global = self.globals.len() as u32;
                self.globals.push(Value::Ref(throwable));
                self.request(Task::SaveInitializationError);
                global
            });
            let message = format!(
                "Could not initialize class {}",
                self.classes.binary_name(class)
            );
            InitializationFailure {
                saved_error,
                error: self.classes.load_builtin(Builtin::Error),
                wrapper: self.exception(Builtin::ExceptionInInitializerError),
                erroneous: self.exception(Builtin::NoClassDefFoundError),
                message: concat::word(&message, self),
            }
        });
        Ok(Definition::Initializer {
            class,
            package: self.split_package_registration(class),
            state,
            prerequisites,
            body,
            failure,
        })
    }

    fn default_interfaces(&self, class: u32) -> Vec<u32> {
        let mut pending: Vec<_> = self
            .classes
            .interfaces(class)
            .iter()
            .rev()
            .map(|&interface| (interface, false))
            .collect();
        let mut seen = HashSet::new();
        let mut order = Vec::new();
        while let Some((interface, children_visited)) = pending.pop() {
            if children_visited {
                if self.classes.file(interface).is_some_and(|file| {
                    file.methods
                        .iter()
                        .any(|method| method.access & (ABSTRACT | STATIC) == 0)
                }) {
                    order.push(interface);
                }
            } else if seen.insert(interface) {
                pending.push((interface, true));
                pending.extend(
                    self.classes
                        .interfaces(interface)
                        .iter()
                        .rev()
                        .map(|&parent| (parent, false)),
                );
            }
        }
        order
    }

    fn initializer(
        &self,
        class: u32,
        state: Option<u32>,
        prerequisites: Vec<u32>,
        body: Option<u32>,
        failure: Option<InitializationFailure>,
    ) -> Result<Body> {
        const INITIALIZING: i32 = 1;
        const INITIALIZED: i32 = 2;
        const ERRONEOUS: i32 = 3;

        let mut code = Vec::new();
        if let Some(state) = state {
            let monitor =
                if failure.is_some() && self.thread_scheduling && self.command_status.is_some() {
                    use super::monitor::Operation::{Enter, Exit};
                    let key = i32::try_from(class).context("class initialization monitor index")?;
                    // Java objects use struct and array references. An i31 key keeps
                    // this monitor independent of the Java-visible Class object.
                    let call = |operation| {
                        [
                            W::I32Const(key),
                            W::RefI31,
                            W::Call(self.indices[&Task::Monitor(operation)]),
                        ]
                    };
                    Some((call(Enter), call(Exit)))
                } else {
                    None
                };
            if let Some((enter, exit)) = &monitor {
                code.extend([
                    W::GlobalGet(state),
                    W::I32Const(INITIALIZED),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::GlobalGet(state),
                    W::I32Const(INITIALIZING),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                // A recursive request acquires the monitor reentrantly.
                // Other threads resume here only after initialization finishes.
                code.extend(enter.iter().chain(exit).cloned());
                code.push(W::End);
            }
            if let Some(failure) = failure {
                code.extend([
                    W::GlobalGet(state),
                    W::I32Const(ERRONEOUS),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::new_throwable(
                    failure.erroneous,
                    failure
                        .saved_error
                        .map_or(W::RefNull(NULL_REF), W::GlobalGet),
                    W::Call(failure.message),
                    failure.saved_error.is_some(),
                ));
                code.extend([W::Throw(TAG), W::End]);
            }
            code.extend([W::GlobalGet(state), W::I32Eqz, W::If(BlockType::Empty)]);
            if let Some((enter, _)) = &monitor {
                code.extend(enter.iter().cloned());
            }
            code.extend([W::I32Const(INITIALIZING), W::GlobalSet(state)]);
            let file = self.classes.file(class);
            for (file, field) in file
                .iter()
                .flat_map(|file| file.fields.iter().map(move |field| (file, field)))
            {
                let (Some(constant), Some(index)) = (
                    field.constant,
                    self.fields.get(&FieldRef {
                        class: file.name.clone(),
                        name: field.name.clone(),
                        descriptor: field.descriptor.clone(),
                    }),
                ) else {
                    continue;
                };
                let (actual, constant) = match file.literal(constant)? {
                    Literal::Number(number) => Value::literal(number),
                    Literal::String(units) => {
                        let kind = self.globals[*index as usize];
                        ensure!(
                            field.descriptor == "Ljava/lang/String;",
                            "string constant requires a String field"
                        );
                        let function = self.indices[&Task::Literal(units)];
                        (kind, W::Call(function))
                    }
                    Literal::Class(_) => bail!("class literal cannot be stored in ConstantValue"),
                };
                ensure!(
                    actual == self.globals[*index as usize],
                    "invalid ConstantValue on {}.{}",
                    file.name,
                    field.name
                );
                code.push(constant);
                code.extend(narrow(&field.descriptor));
                code.push(W::GlobalSet(*index));
            }
            if failure.is_some() {
                exceptions::open_catch(&mut code);
            }
            code.extend(prerequisites.into_iter().chain(body).map(W::Call));
            code.extend([W::I32Const(INITIALIZED), W::GlobalSet(state)]);
            if let Some((_, exit)) = &monitor {
                code.extend(exit.iter().cloned());
            }
            if let Some(failure) = failure {
                code.push(W::Return);
                exceptions::close_catch(&mut code);
                code.push(W::LocalSet(0));
                if let Some(saved_error) = failure.saved_error {
                    code.extend([
                        W::LocalGet(0),
                        W::Call(self.indices[&Task::SaveInitializationError]),
                        W::GlobalSet(saved_error),
                    ]);
                }
                code.extend([W::I32Const(ERRONEOUS), W::GlobalSet(state)]);
                if let Some((_, exit)) = monitor {
                    code.extend(exit);
                }
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(failure.error)),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Throw(TAG),
                    W::End,
                ]);
                code.extend(exceptions::new_throwable(
                    failure.wrapper,
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    true,
                ));
                code.push(W::Throw(TAG));
            }
            code.push(W::End);
        }
        code.push(W::End);
        let locals = failure.into_iter().map(|_| PAYLOAD);
        Ok(Body::new(locals, code))
    }

    fn virtual_cases(&self, call: &VirtualCall) -> impl Iterator<Item = (u32, DispatchTarget)> {
        // Class indices are assigned parent-first, so a subtype case must
        // be tried before a match for any of its supertypes.
        self.implementations
            .get(call)
            .into_iter()
            .flat_map(move |targets| {
                targets.iter().rev().filter_map(move |(&class, &target)| {
                    let inherited = self.classes.component(class).is_none()
                        && self
                            .classes
                            .ancestors(class)
                            .skip(1)
                            .find_map(|ancestor| targets.get(&ancestor))
                            == Some(&target);
                    (!inherited).then_some((class, target))
                })
            })
    }

    fn virtual_body(
        &self,
        signature: &Signature,
        call: &VirtualCall,
        null_pointer: u32,
        incompatible: Option<u32>,
    ) -> Body {
        let mut code = Vec::new();
        for instruction in [W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]
            .into_iter()
            .chain(exceptions::throw_new(null_pointer))
            .chain([W::End])
        {
            code.push(instruction);
        }
        for (class, target) in self.virtual_cases(call) {
            code.push(W::LocalGet(0));
            code.push(W::RefTestNonNull(HeapType::Concrete(class)));
            code.push(W::If(BlockType::Empty));
            match target {
                DispatchTarget::Method(index) => {
                    for parameter in 0..signature.params.len() as u32 {
                        code.push(W::LocalGet(parameter));
                    }
                    code.push(W::Call(index));
                    code.push(W::Return);
                }
                DispatchTarget::Exception(class) => {
                    for instruction in exceptions::throw_new(class) {
                        code.push(instruction);
                    }
                }
            }
            code.push(W::End);
        }
        if let Some(class) = incompatible {
            for instruction in exceptions::throw_new(class) {
                code.push(instruction);
            }
        } else {
            code.push(W::Unreachable);
        }
        code.push(W::End);
        Body::new([], code)
    }
}

#[derive(Clone, Copy)]
struct InitializationFailure {
    saved_error: Option<u32>,
    error: u32,
    wrapper: u32,
    erroneous: u32,
    message: u32,
}

#[derive(Clone, Copy)]
struct VerificationFailure {
    exception: u32,
    message: u32,
    cause: u32,
}

fn missing_catch_class(error: &anyhow::Error) -> Option<&str> {
    let failure = error.downcast_ref::<LinkageFailure>()?;
    if failure.class == Builtin::NoClassDefFoundError {
        failure.message.as_deref()
    } else {
        None
    }
}

impl VerificationFailure {
    fn throw(self) -> impl Iterator<Item = W<'static>> {
        exceptions::new_throwable(
            self.exception,
            W::Call(self.cause),
            W::Call(self.message),
            true,
        )
        .into_iter()
        .chain([W::Throw(TAG)])
    }

    fn body(self) -> Body {
        Body::new([], self.throw().chain([W::End]).collect())
    }
}

enum Definition {
    VarHandleNestmates,
    Method(Signature, Body),
    RegisterFinalizable(super::finalization::Registration),
    StringLiteral {
        chars: u32,
        string: u32,
        global: u32,
        data: TextData,
    },
    Services(services::Helper),
    ServiceAccess(u32),
    EnumCompare(Signature, Vec<W<'static>>, u32, u32, u32),
    EnumLookup(Signature, enums::Query),
    ServletStart,
    ServletStop,
    ServletAllow(servlet::methods::Allow),
    StackCapture(stack_trace::Capture, u32),
    MonitorAcquisitionDepth,
    LinkedClassCount,
    CopyConstantFailure {
        throwable: u32,
        string: u32,
        function: u32,
    },
    ObjectClass(Signature, Vec<W<'static>>),
    ObjectClone {
        signature: Signature,
        code: Vec<W<'static>>,
        cloneable: u32,
        array_clone: u32,
        failure: Vec<W<'static>>,
    },
    ResolveClass(Signature, u32, u32, u32, u32, u32),
    Start {
        main: u32,
        status: u32,
        exit: u32,
    },
    GuestExit {
        globals: shutdown::Globals,
        current: u32,
        host_exit: u32,
    },
    BeginShutdown,
    MonitorContention(u32),
    ArrayClass(resource::lookup::ArrayClass),
    InitializeMirror(Signature),
    SerializationLookup(resource::serialization::Lookup),
    SerializationHook(
        resource::serialization::hooks::Kind,
        resource::serialization::hooks::Dispatch,
    ),
    ObjectGraphAllocate(object_graph::allocation::Dispatch),
    ObjectGraphApply(object_graph::fields::apply::Dispatch),
    ObjectGraphLinkedClasses(object_graph::array_values::LinkedClasses),
    ObjectGraphRecordDispatch(object_graph::record::Dispatch),
    ObjectInputCallbackDispatch(object_graph::callback::Dispatch),
    ObjectOutputDispatch(output_graph::Dispatch),
    ObjectOutputDefaultDispatch(output_graph::callback::Dispatch),
    ObjectOutputDescriptorDispatch(output_graph::class_values::Descriptors),
    ClassAssignable,
    SealedSubtypeAllowed(Signature, Vec<W<'static>>, u32),
    AnnotationMetadata(Signature),
    RepeatableAnnotations(Signature),
    DeclarationAnnotations(Signature, annotation_declarations::Source),
    ClassPackage(Signature),
    Package {
        class: u32,
        global: u32,
        loader: u8,
        fields: Vec<W<'static>>,
        validation: Vec<W<'static>>,
    },
    GenericQuery(Signature, generic::Query),
    EnclosingExecutable(reflection::enclosing::Linked),
    DefinedEnclosingExecutable(reflection::enclosing::Runtime),
    LoaderParallelStatus,
    Reflection(Signature, Operation, Vec<W<'static>>),
    VerifyReflectClass,
    Proxy(Signature, proxy::Method, proxy::Layout, Vec<W<'static>>),
    ProxyMethodCache(reflection::proxy_methods::Cache),
    ReflectInvoke(Signature, u32, Call, [u32; 2], u32),
    FieldUpdaterAccess(Signature, u32),
    ReflectRoute(Signature, Call),
    ReflectOverride(Signature, u32, bool, u32, u32, u32),
    ReflectAdapter(reflection::Adapter),
    Import(Import),
    System(u32),
    Initializer {
        class: u32,
        package: Option<u32>,
        state: Option<u32>,
        prerequisites: Vec<u32>,
        body: Option<u32>,
        failure: Option<InitializationFailure>,
    },
    Virtual(Signature, VirtualCall, u32, Option<u32>),
    Array(ArrayHelper, Option<u32>),
    ArrayCopy(ArrayCopy),
}

/// Compiles an archive's public static entry and its reachable bytecode.
/// The entry uses a JVM descriptor, for example `demo.Math.sum(I)J`.
pub fn compile_binary_archive<R: Read + Seek>(
    input: R,
    target: JavaVersion,
    preview: bool,
    entry: &str,
) -> Result<Vec<u8>> {
    compile_binary_archive_with_namespace(input, target, preview, entry, true)
}

pub fn compile_binary_archive_with_namespace<R: Read + Seek>(
    input: R,
    target: JavaVersion,
    preview: bool,
    entry: &str,
    remap: bool,
) -> Result<Vec<u8>> {
    compile_binary_entry(
        BinaryArchive::open(input, target, false)?,
        target,
        preview,
        entry,
        remap,
    )
}

pub fn compile_binary_entry<R: Read + Seek>(
    archive: BinaryArchive<R>,
    target: JavaVersion,
    preview: bool,
    entry: &str,
    remap: bool,
) -> Result<Vec<u8>> {
    let (export, descriptor) = entry
        .split_once('(')
        .context("expected an entry with a JVM descriptor, such as demo.Math.sum(I)J")?;
    let (class, name) = export
        .rsplit_once('.')
        .context("expected an entry with a class and method name")?;
    ensure!(
        !class.is_empty() && !name.is_empty() && !name.starts_with('<'),
        "invalid bytecode entry point"
    );
    ensure!(
        archive.contains_classes(),
        "archive contains no compiled Java classes"
    );
    let mut linker = Linker::new(archive, target, preview);
    linker.classes.remap_servlet_namespace(remap);
    let reference = MethodRef {
        class: class.replace('.', "/"),
        name: name.into(),
        descriptor: format!("({descriptor}"),
    };
    let class = linker.classes.load(&reference.class)?;
    let entry = linker.find_method(class, &reference, false)?;
    ensure!(
        linker.classes.access(class) & PUBLIC != 0
            && entry.access & (PUBLIC | STATIC) == (PUBLIC | STATIC),
        "entry must be a public static method on a public class"
    );
    let entry_type = linker.signature(&reference.descriptor)?;
    ensure!(
        !entry_type
            .params
            .iter()
            .chain(entry_type.result.iter())
            .any(|value| value.is_reference()),
        "CLI entry points require primitive parameters and result"
    );
    let root = linker.request(Task::Method(entry.method));
    emit_archive(linker, &[(export, root)], &[])
}

pub(in crate::wasm) fn compile_defined_class<'a, R: Read + Seek>(
    archive: BinaryArchive<R>,
    target: JavaVersion,
    preview: bool,
    remap: bool,
    name: &str,
    methods: impl Iterator<Item = (&'a str, &'a str)>,
) -> Result<Vec<u8>> {
    let mut linker = Linker::new(archive, target, preview);
    linker.classes.remap_servlet_namespace(remap);
    let class = linker.classes.load(name)?;
    let mut exports = vec![
        (
            crate::wasm::dynamic_class::INITIALIZER.into(),
            linker.initialize(class),
        ),
        (
            crate::wasm::dynamic_class::THROWABLE_NAME.into(),
            linker.object_class_function(),
        ),
    ];
    for (method, descriptor) in methods {
        exports.push((
            format!("{method}{descriptor}"),
            linker.request(Task::Method(MethodRef {
                class: name.into(),
                name: method.into(),
                descriptor: descriptor.into(),
            })),
        ));
    }
    let exports: Vec<_> = exports
        .iter()
        .map(|(name, index)| (name.as_str(), *index))
        .collect();
    emit_archive(linker, &exports, &[])
}

/// Compiles the application selected by the archive's manifest as a core Wasm command.
pub fn compile_binary_command<R: Read + Seek>(
    archive: BinaryArchive<R>,
    target: JavaVersion,
    preview: bool,
) -> Result<Vec<u8>> {
    compile_binary_command_with_namespace(archive, target, preview, true)
}

pub fn compile_binary_command_with_namespace<R: Read + Seek>(
    archive: BinaryArchive<R>,
    target: JavaVersion,
    preview: bool,
    remap: bool,
) -> Result<Vec<u8>> {
    ensure!(
        archive.contains_classes(),
        "archive contains no compiled Java classes"
    );
    let class = match archive.kind() {
        Kind::SpringBootJar | Kind::SpringBootWar => archive
            .start_class()
            .context("Spring Boot archive has no Start-Class"),
        _ => archive.main_class().context("archive has no Main-Class"),
    }?
    .replace('.', "/");
    let mut linker = Linker::new(archive, target, preview);
    linker.classes.remap_servlet_namespace(remap);
    let initial = linker.classes.load(&class)?;
    ensure!(
        linker.classes.archive_modules().is_empty()
            || linker.classes.archive_module(initial) == Some(0),
        "main class {class} is outside the root module"
    );
    let modern = target == JavaVersion::Java25;
    let entry = [command::MAIN_DESCRIPTOR, "()V"]
        .into_iter()
        .take(if modern { 2 } else { 1 })
        .find_map(|descriptor| {
            let method = MethodRef {
                class: class.clone(),
                name: "main".into(),
                descriptor: descriptor.into(),
            };
            linker
                .find_method(initial, &method, false)
                .ok()
                .filter(|slot| {
                    if modern {
                        slot.access & (PRIVATE | ABSTRACT) == 0
                    } else {
                        slot.access & (PUBLIC | STATIC) == (PUBLIC | STATIC)
                    }
                })
        })
        .with_context(|| format!("no launchable main method in {class}"))?;
    let receiver = if entry.access & STATIC == 0 {
        linker.classes.allocate(initial)?;
        linker.allocated.insert(initial);
        let constructor = MethodRef {
            class: class.clone(),
            name: CONSTRUCTOR.into(),
            descriptor: "()V".into(),
        };
        let constructor = linker
            .find_method(initial, &constructor, true)
            .with_context(|| {
                format!("instance main requires a no-argument constructor in {class}")
            })?;
        ensure!(
            constructor.access & PRIVATE == 0,
            "instance main requires an accessible constructor in {class}"
        );
        Some((initial, linker.request(Task::Method(constructor.method))))
    } else {
        None
    };
    let launch = Launch {
        args: entry.method.descriptor == command::MAIN_DESCRIPTOR,
        main: linker.request(Task::Method(entry.method)),
        initialize: linker.initialize(initial),
        receiver,
    };
    let root = linker.request(Task::Start(launch));
    emit_archive(
        linker,
        &[("_start", root)],
        &[(archive_runtime::COMMAND_SECTION, &[])],
    )
}

/// Compiles archive servlets and their deployment metadata for the embedded runtime.
pub fn compile_binary_servlet<R: Read + Seek>(
    archive: BinaryArchive<R>,
    target: JavaVersion,
    preview: bool,
    servlet: &str,
    remap: bool,
) -> Result<Vec<u8>> {
    compile_binary_web_archive(archive, target, preview, Some(servlet), remap)
}

/// Compiles a web deployment whose registrations come from its archive.
pub fn compile_binary_web_archive<R: Read + Seek>(
    mut archive: BinaryArchive<R>,
    target: JavaVersion,
    preview: bool,
    servlet: Option<&str>,
    remap: bool,
) -> Result<Vec<u8>> {
    use archive_runtime::{
        SERVLET_ASYNC_DISPATCH, SERVLET_ASYNC_ERROR, SERVLET_ASYNC_ERROR_CAUSE, SERVLET_ASYNC_FINISH, SERVLET_ASYNC_NOTIFY,
        SERVLET_ASYNC_READ, SERVLET_ASYNC_RUN, SERVLET_ASYNC_WRITE, SERVLET_HANDLE,
        SERVLET_SECTION, SERVLET_START, SERVLET_STOP, SERVLET_UPGRADE_DESTROY,
        SERVLET_UPGRADE_INIT,
    };
    use deployment::Phase;
    ensure!(
        archive.contains_classes()
            || !archive
                .units()
                .iter()
                .flat_map(|unit| &unit.entries)
                .any(|entry| entry.name.ends_with(".java")),
        "archive contains no compiled Java classes"
    );
    let mut registrations =
        deployment::registrations(&mut archive, servlet, remap, target.release())?;
    let asynchronous = registrations.may_dispatch_async();
    let mut linker = Linker::new(archive, target, preview);
    linker.classes.remap_servlet_namespace(remap);
    deployment::collect_security(&mut registrations, &mut linker)?;
    let mappings = registrations.mappings.encode()?;
    let web_data = std::mem::take(&mut registrations.web);
    let (web, payload) = web_data.encode(linker.data.len())?;
    linker.web_payload = Some(linker.passive_data(payload));
    linker.servlet = Some(deployment::Plan::new(registrations, &mut linker)?);
    let mut exports = [
        (SERVLET_START, Phase::Start),
        (SERVLET_HANDLE, Phase::Handle),
        (SERVLET_STOP, Phase::Stop),
        (SERVLET_ASYNC_READ, Phase::AsyncRead),
        (SERVLET_ASYNC_WRITE, Phase::AsyncWrite),
        (SERVLET_UPGRADE_INIT, Phase::UpgradeInit),
        (SERVLET_UPGRADE_DESTROY, Phase::UpgradeDestroy),
    ]
    .map(|(name, phase)| (name, linker.servlet_phase(phase)))
    .to_vec();
    if asynchronous {
        for (name, phase) in [
            (SERVLET_ASYNC_RUN, Phase::AsyncRun),
            (SERVLET_ASYNC_DISPATCH, Phase::AsyncDispatch),
            (SERVLET_ASYNC_FINISH, Phase::AsyncFinish),
            (SERVLET_ASYNC_NOTIFY, Phase::AsyncNotify),
            (SERVLET_ASYNC_ERROR, Phase::AsyncError),
        ] {
            exports.push((name, linker.servlet_phase(phase)));
        }
        if linker.has_servlet_error_pages() {
            exports.push((
                SERVLET_ASYNC_ERROR_CAUSE,
                linker.servlet_phase(Phase::AsyncErrorCause),
            ));
        }
    }
    emit_archive(
        linker,
        &exports,
        &[
            (SERVLET_SECTION, &mappings),
            (archive_runtime::web::SECTION, &web),
        ],
    )
}

#[derive(Default)]
struct LinkDependencies {
    direct: Vec<u32>,
    virtual_dispatch: Vec<(u32, u32)>,
    allocations: Vec<u32>,
}

fn required_linkage(
    entry_points: &[(&str, u32)],
    functions: &[LinkDependencies],
    mut deferred: HashMap<u32, anyhow::Error>,
) -> Result<()> {
    let mut pending: Vec<_> = entry_points.iter().map(|&(_, root)| root).collect();
    let mut seen = HashSet::new();
    // A virtual target reached only through objects created by an optional
    // initializer must not make that initializer required at link time.
    let allocated_in_guest: HashSet<_> = functions
        .iter()
        .flat_map(|function| function.allocations.iter().copied())
        .collect();
    let mut allocated = HashSet::new();
    let mut waiting: HashMap<u32, Vec<u32>> = HashMap::new();
    while let Some(function) = pending.pop() {
        if !seen.insert(function) {
            continue;
        }
        if let Some(error) = deferred.remove(&function) {
            return Err(error);
        }
        let dependencies = &functions[function as usize];
        pending.extend(dependencies.direct.iter().copied());
        for &class in &dependencies.allocations {
            if allocated.insert(class)
                && let Some(targets) = waiting.remove(&class)
            {
                pending.extend(targets);
            }
        }
        for &(class, target) in &dependencies.virtual_dispatch {
            if allocated.contains(&class) || !allocated_in_guest.contains(&class) {
                pending.push(target);
            } else {
                waiting.entry(class).or_default().push(target);
            }
        }
    }
    Ok(())
}

fn defer_code<R: Read + Seek>(
    signature: Signature,
    failure: anyhow::Error,
    default: Builtin,
    deferred: &mut HashMap<u32, anyhow::Error>,
    index: u32,
    linker: &mut Linker<R>,
) -> Definition {
    let (exception, message) =
        failure
            .downcast_ref::<LinkageFailure>()
            .map_or((default, failure.to_string()), |error| {
                (
                    error.class,
                    error.message.clone().unwrap_or_else(|| failure.to_string()),
                )
            });
    let text = concat::word(&message, linker);
    let mut code = Vec::new();
    exceptions::throw_new_with_message(linker.exception(exception), W::Call(text), &mut code);
    code.push(W::End);
    deferred.insert(index, failure);
    Definition::Method(signature, Body::new([], code))
}

fn emit_archive<R: Read + Seek>(
    mut linker: Linker<R>,
    entry_points: &[(&str, u32)],
    sections: &[(&str, &[u8])],
) -> Result<Vec<u8>> {
    use deployment::Phase;
    let mut definitions = Vec::new();
    let mut deferred = HashMap::new();
    loop {
        while let Some(task) = linker.queue.get(definitions.len()).cloned() {
            let mut definition = match task {
                Task::Initialize(class) => linker.initialization(class)?,
                Task::FormatLocale => {
                    let class =
                        linker.builtin_instance(Builtin::Collections(collections::Class::Locale));
                    let slot = linker.format_locale_slot();
                    let mut code = Vec::new();
                    collections::locale::emit_default(class, slot, 2, &mut linker, &mut code)?;
                    code.push(W::End);
                    Definition::Method(
                        Signature {
                            params: Vec::new(),
                            result: Some(Value::Ref(class)),
                        },
                        Body::new([PAYLOAD], code),
                    )
                }
                Task::CharBuffer(operation) => {
                    let (signature, body) = operation.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::FillInputBuffer => {
                    let (signature, body) = resource::buffered::fill(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::VarHandleAccess(reference) => {
                    let (signature, body) =
                        super::language::var_handle::access(&reference, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::VarHandleFind(static_field, search) => {
                    let lookup = linker
                        .classes
                        .load_builtin(super::language::lookup::BUILTIN);
                    let class = linker.classes.load_builtin(Builtin::Class);
                    let string = linker.runtime_string();
                    let result = linker
                        .classes
                        .load_builtin(super::language::var_handle::HANDLE);
                    let mut code = Vec::new();
                    let locals = super::language::var_handle::fields::create(
                        static_field,
                        lookup,
                        search,
                        &mut linker,
                        &mut code,
                    )?;
                    code.push(W::End);
                    Definition::Method(
                        Signature {
                            params: vec![
                                Value::Ref(lookup),
                                Value::Ref(class),
                                Value::Ref(string),
                                Value::Ref(class),
                            ],
                            result: Some(Value::Ref(result)),
                        },
                        Body::new(locals, code),
                    )
                }
                Task::VarHandleFieldSearch(enumerator) => {
                    let recurse = linker.request(Task::VarHandleFieldSearch(enumerator));
                    let (signature, body) = super::language::var_handle::fields::search(
                        recurse,
                        enumerator,
                        &mut linker,
                    )?;
                    Definition::Method(signature, body)
                }
                Task::VarHandleNestmates => {
                    linker.classes.load("[I")?;
                    Definition::VarHandleNestmates
                }
                Task::Virtual(call) => {
                    let mut signature = linker.signature(&call.method.descriptor)?;
                    signature.params.insert(0, Value::Ref(call.receiver));
                    let declaration = linker
                        .classes
                        .load(&call.method.class)
                        .and_then(|owner| linker.find_method(owner, &call.method, true));
                    match declaration {
                        Ok(_) => {
                            let incompatible = linker
                                .classes
                                .is_interface(call.receiver)
                                .then(|| linker.exception(Builtin::IncompatibleClassChangeError));
                            Definition::Virtual(
                                signature,
                                call,
                                linker.exception(Builtin::NullPointerException),
                                incompatible,
                            )
                        }
                        Err(error)
                            if linker.indices.contains_key(&Task::InitializeMirror)
                                || !linker.reflection.invokes.is_empty() =>
                        {
                            defer_code(
                                signature,
                                error,
                                Builtin::NoSuchMethodError,
                                &mut deferred,
                                definitions.len() as u32,
                                &mut linker,
                            )
                        }
                        Err(error) => return Err(error),
                    }
                }
                Task::Array(ArrayHelper::MultiByClass) => Definition::Method(
                    ArrayHelper::MultiByClass.signature(),
                    super::arrays::reflect::allocate_dimensions(&mut linker)?,
                ),
                Task::Array(operation) => {
                    let exception = match operation {
                        ArrayHelper::Test(_) | ArrayHelper::StoreFits | ArrayHelper::NewByClass => {
                            None
                        }
                        ArrayHelper::Multi { .. } => {
                            Some(linker.exception(Builtin::NegativeArraySizeException))
                        }
                        ArrayHelper::Store => Some(linker.exception(Builtin::ArrayStoreException)),
                        ArrayHelper::Clone | ArrayHelper::NewLike => {
                            Some(linker.exception(Builtin::NullPointerException))
                        }
                        ArrayHelper::MultiByClass => unreachable!("handled above"),
                    };
                    Definition::Array(operation, exception)
                }
                Task::ArrayCopy => Definition::ArrayCopy(ArrayCopy {
                    null_pointer: linker.exception(Builtin::NullPointerException),
                    bounds: linker.exception(Builtin::ArrayIndexOutOfBoundsException),
                    incompatible: linker.exception(Builtin::ArrayStoreException),
                    store_check: linker.array_helper(ArrayHelper::Store),
                }),
                Task::Import(import) => Definition::Import(import),
                Task::RegisterFinalizable => Definition::RegisterFinalizable(
                    super::finalization::Registration::prepare(&mut linker),
                ),
                Task::FutureRefresh => {
                    let (signature, body) = concurrent::refresh(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::FutureSupport(support) => {
                    let (signature, body) = support.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::HttpUpload(support) => {
                    let (signature, body) = support.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::DomNode => {
                    let (signature, body) = super::documents::dom::node_wrapper(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::Start(launch) => Definition::Start {
                    main: linker.request(Task::Main(launch)),
                    status: linker.command_status(),
                    exit: linker.import(Import::Exit),
                },
                Task::Main(launch) => {
                    let status = linker.command_status();
                    Definition::Method(
                        command::signature(),
                        command::emit(launch, status, &mut linker)?,
                    )
                }
                Task::ScheduleMain(main) => {
                    let mut code = vec![W::Call(linker.request(Task::MainThread)), W::LocalSet(0)];
                    scheduler::spawn(0, main, &mut linker, &mut code);
                    code.extend([
                        W::Call(linker.thread_op(scheduler::Operation::Drive)),
                        W::End,
                    ]);
                    Definition::Method(command::signature(), Body::new([PAYLOAD], code))
                }

                Task::Servlet(Phase::Start) => Definition::ServletStart,
                Task::Servlet(Phase::Stop) => Definition::ServletStop,
                Task::Servlet(Phase::SessionExpire) => {
                    let (signature, body) = servlet::session_expiry(&mut linker);
                    Definition::Method(signature, body)
                }
                Task::Servlet(Phase::SessionConsume) => {
                    let (signature, body) = servlet::session_consume(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::Servlet(Phase::SessionBinding { bound }) => {
                    let (signature, body) = servlet::session_binding(bound, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::Servlet(phase) => {
                    let (signature, body) = linker.servlet.as_ref().unwrap().emit(phase);
                    Definition::Method(signature, body)
                }
                Task::ServletTrailerSupplier => {
                    let (signature, body) = servlet::response_trailers::supplier(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ServletAllow => {
                    Definition::ServletAllow(servlet::methods::Allow::new(&mut linker))
                }
                Task::Literal(literal) => {
                    let chars = linker.classes.load("[C")?;
                    let string = linker.classes.load_builtin(Builtin::String);
                    let global = linker.globals.len() as u32;
                    linker.globals.push(Value::Ref(string));
                    let data = linker.passive_utf16(&literal)?;
                    Definition::StringLiteral {
                        chars,
                        string,
                        global,
                        data,
                    }
                }
                Task::ResourceSearch => {
                    let table = linker.resource_table()?;
                    Definition::Method(
                        table.signature(Value::Int),
                        table.search_body(linker.exception(Builtin::NullPointerException)),
                    )
                }
                Task::ResourceUrlByAddress => {
                    let (signature, body) = linker.resource_table()?.url_by_address(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::NativeUrlConstructor => {
                    let (signature, body) = resource::UrlMethod::native_constructor(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::UrlHandlerLookup => {
                    let (signature, body) = resource::UrlMethod::factory_lookup(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ModuleResourceEntry => {
                    let search = linker.request(Task::ResourceSearch);
                    let (signature, body) = linker.resource_table()?.module_entry(search);
                    Definition::Method(signature, body)
                }
                Task::ModuleResourceAllowed => {
                    let (signature, body) = linker.resource_table()?.module_resource_allowed();
                    Definition::Method(signature, body)
                }
                Task::ScopedResource(access, caller) => Definition::Method(
                    access.signature(&mut linker),
                    access.emit(caller, &mut linker, Vec::new())?,
                ),
                Task::ModuleResourceNames => {
                    let (signature, body) = linker.resource_table()?.module_names(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::Resources(lookup) => {
                    let search = linker.request(Task::ResourceSearch);
                    let table = linker.resource_table()?;
                    let result = linker.classes.load_builtin(lookup.result());
                    Definition::Method(
                        table.signature(Value::Ref(result)),
                        table.lookup(lookup, search, &mut linker)?,
                    )
                }
                Task::Mirror(class) => linker.mirror_definition(class)?,
                Task::SerializationLookup => Definition::SerializationLookup(
                    resource::serialization::Lookup::new(&mut linker)?,
                ),
                Task::SerializationFactory(target) => {
                    let (signature, body) = resource::serialization::factory(target, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::NormalizeSerialPersistentFields => {
                    let (signature, body) =
                        resource::serialization::persistent::normalize(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::SerializationHook(kind) => Definition::SerializationHook(
                    kind,
                    resource::serialization::hooks::Dispatch::new(&mut linker),
                ),
                Task::SerializationHookTarget(kind, target) => {
                    let method = kind
                        .method(target, &linker)
                        .expect("linked serialization hook");
                    let function = linker.request(Task::Method(method));
                    Definition::Method(
                        resource::serialization::hooks::signature(),
                        Body::new([], vec![W::LocalGet(0), W::Call(function), W::End]),
                    )
                }
                Task::ObjectGraph(object_graph::Helper::Allocate) => {
                    Definition::ObjectGraphAllocate(object_graph::allocation::Dispatch::new(
                        &mut linker,
                    ))
                }
                Task::ObjectGraph(object_graph::Helper::Apply) => Definition::ObjectGraphApply(
                    object_graph::fields::apply::Dispatch::new(&mut linker),
                ),
                Task::ObjectGraph(object_graph::Helper::LinkedClass) => {
                    Definition::ObjectGraphLinkedClasses(
                        object_graph::array_values::LinkedClasses::new(&mut linker),
                    )
                }
                Task::ObjectGraph(object_graph::Helper::ConstructRecord) => {
                    Definition::ObjectGraphRecordDispatch(object_graph::record::Dispatch::new(
                        &mut linker,
                    ))
                }
                Task::ObjectGraph(object_graph::Helper::ReadCallback) => {
                    Definition::ObjectInputCallbackDispatch(object_graph::callback::Dispatch::new(
                        &mut linker,
                    ))
                }
                Task::ObjectGraph(helper) => {
                    let (signature, body) = helper.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ObjectGraphFactory(target, _) => {
                    let (signature, body) = object_graph::allocation::factory(target, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ObjectGraphField(target, _) => {
                    let (signature, body) =
                        object_graph::fields::apply::factory(target, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ObjectGraphRecord(target) => {
                    let (signature, body) = object_graph::record::factory(target, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ObjectInputCallback(target) => {
                    let stream = linker.classes.load_builtin(Builtin::ObjectInputStream);
                    let function = linker
                        .serialization_callback(
                            resource::serialization::hooks::Callback::Read,
                            target,
                        )
                        .expect("linked readObject callback");
                    let signature = Signature {
                        params: vec![Value::Ref(target), Value::Ref(stream)],
                        result: None,
                    };
                    Definition::Method(
                        signature,
                        Body::new(
                            [],
                            vec![W::LocalGet(0), W::LocalGet(1), W::Call(function), W::End],
                        ),
                    )
                }
                Task::ObjectOutputGraph(output_graph::Helper::Object) => {
                    Definition::ObjectOutputDispatch(output_graph::Dispatch::new(&mut linker)?)
                }
                Task::ObjectOutputGraph(output_graph::Helper::Descriptor) => {
                    Definition::ObjectOutputDescriptorDispatch(
                        output_graph::class_values::Descriptors::new(&mut linker),
                    )
                }
                Task::ObjectOutputGraph(output_graph::Helper::DefaultFields) => {
                    Definition::ObjectOutputDefaultDispatch(output_graph::callback::Dispatch::new(
                        &mut linker,
                    ))
                }
                Task::ObjectOutputGraph(helper) => {
                    let (signature, body) = helper.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ObjectOutputFactory(target) => {
                    let (signature, body) = output_graph::factory(target, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ObjectOutputDescriptor(target) => {
                    let (signature, body) = output_graph::descriptor(target, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ObjectOutputFields(target) => {
                    let (signature, body) = output_graph::fields(target, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ObjectOutputDefaultFields(target) => {
                    let (signature, body) = output_graph::default_fields(target, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ClassPackage => Definition::ClassPackage(Signature {
                    params: vec![Value::Ref(linker.classes.load_builtin(Builtin::Class))],
                    result: Some(Value::Ref(linker.builtin_instance(Builtin::Language(
                        super::language::Class::Package,
                    )))),
                }),
                Task::Package(key, origin) => linker.package_definition(key, origin),
                Task::LoaderPackageMap => {
                    let (signature, body) = resource::packages::map(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::RegisterLoaderPackage => {
                    let (signature, body) = resource::packages::register(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::DefinedClassPackage => {
                    let (signature, body) = resource::packages::of_defined_class(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::CallerPackageQuery(query, scope) => {
                    let (signature, body) = query.for_caller(scope, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::BootstrapPackageQuery(query) => {
                    let (signature, body) = query.bootstrap(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ProtectionDomain(scope, location, signers) => {
                    let signers =
                        signers.map(|chains| linker.request(Task::ArchiveCodeSigners(chains)));
                    let fields = super::security_domain::domain_fields(
                        scope,
                        location.as_deref(),
                        signers,
                        &mut linker,
                    );
                    linker.singleton(
                        super::security_domain::Class::ProtectionDomain.builtin(),
                        fields,
                    )
                }
                Task::ArchiveCodeSigners(chains) => {
                    let (signature, body) =
                        super::security_domain::archive_code_signers(&chains, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::PrimitiveMirror(primitive) => {
                    let name: Vec<_> = primitive.name().encode_utf16().collect();
                    let name = linker.string_literal(&name).1;
                    let module = linker.module_for_mirror(0, Some(NamedModule::BASE));
                    let domain = linker.request(Task::ProtectionDomain(0, None, None));
                    let package_name = concat::word("java.lang", &mut linker);
                    linker.singleton(
                        Builtin::Class,
                        [
                            W::I32Const(0),
                            W::RefNull(NULL_REF),
                            W::Call(name),
                            W::I32Const(primitive.mirror_id()),
                        ]
                        .into_iter()
                        .chain(module)
                        .chain([
                            W::I32Const(0),
                            W::I32Const(0),
                            W::Call(domain),
                            W::RefNull(NULL_REF),
                            W::RefNull(NULL_REF),
                            W::I32Const(0),
                            W::RefNull(NULL_REF),
                            W::RefNull(NULL_REF),
                            W::Call(name),
                            W::Call(package_name),
                            W::RefNull(NULL_REF),
                            W::RefNull(NULL_REF),
                            W::I32Const(i32::from(resource::class_type::PRIMITIVE_MODIFIERS)),
                            W::RefNull(NULL_REF),
                        ]),
                    )
                }
                Task::Loader(scope) => {
                    let (parent, name) = match scope {
                        resource::APPLICATION => (
                            W::Call(linker.loader(resource::SYSTEM)),
                            W::RefNull(NULL_REF),
                        ),
                        resource::SYSTEM => (
                            W::Call(linker.loader(resource::PLATFORM)),
                            W::Call(concat::word("app", &mut linker)),
                        ),
                        resource::PLATFORM => (
                            W::RefNull(NULL_REF),
                            W::Call(concat::word("platform", &mut linker)),
                        ),
                        _ => unreachable!("archive class-loader scope"),
                    };
                    linker.singleton(
                        Builtin::ArchiveClassLoader,
                        [
                            W::I32Const(i32::from(scope)),
                            W::RefNull(NULL_REF),
                            parent,
                            name,
                            W::RefNull(wasm_encoder::RefType::EXTERNREF.heap_type),
                            W::I32Const(1),
                            W::RefNull(NULL_REF),
                            W::RefNull(NULL_REF),
                            W::RefNull(NULL_REF),
                            W::RefNull(NULL_REF),
                        ],
                    )
                }
                Task::LoaderParallelStatus => Definition::LoaderParallelStatus,
                Task::LoaderRegisterParallel(caller) => Definition::Method(
                    Signature {
                        params: Vec::new(),
                        result: Some(Value::Int),
                    },
                    resource::parallel::register(caller, &mut linker),
                ),
                Task::LoaderRecordInitiation => Definition::Method(
                    Signature {
                        params: vec![Value::Ref(OBJECT); 3],
                        result: None,
                    },
                    resource::record_class_initiation(&mut linker)?,
                ),
                Task::NamedModule(module) => {
                    let id = linker.classes.module_id(module.name);
                    let name = concat::word(module.name, &mut linker);
                    let loader = if module.loader == 0 {
                        W::RefNull(NULL_REF)
                    } else {
                        W::Call(linker.loader(module.loader))
                    };
                    linker.singleton(
                        Builtin::Language(super::language::Class::Module),
                        [W::Call(name), loader, W::I32Const(id)],
                    )
                }
                Task::ArchiveModule(unit) => {
                    let name = linker.classes.archive_modules()[&unit].name.clone();
                    let id = linker.classes.module_id(&name);
                    let name = concat::word(&name, &mut linker);
                    let loader = linker.loader(linker.application_loader());
                    linker.singleton(
                        Builtin::Language(super::language::Class::Module),
                        [W::Call(name), W::Call(loader), W::I32Const(id)],
                    )
                }
                Task::ModuleGraph(view, boot) => linker.singleton(
                    Builtin::Language(view.class()),
                    [
                        W::I32Const(i32::from(boot)),
                        W::RefNull(NULL_REF),
                        W::RefNull(NULL_REF),
                    ],
                ),
                Task::ModuleGraphLookup(view) => {
                    let (signature, body) = super::language::layer::lookup(view, &mut linker);
                    Definition::Method(signature, body)
                }
                Task::ResolvedModule(module) => {
                    use super::language::layer::View;
                    let name = concat::word(&module, &mut linker);
                    let configuration = linker.module_graph(View::Configuration, true);
                    let id = linker.classes.module_id(&module);
                    linker.singleton(
                        Builtin::Language(super::language::Class::ResolvedModule),
                        [
                            W::Call(name),
                            W::Call(configuration),
                            W::I32Const(id),
                            W::RefNull(NULL_REF),
                        ],
                    )
                }
                Task::ModuleMetadataLookup(kind) => {
                    let (signature, body) =
                        super::language::module_metadata::lookup(kind, &mut linker);
                    Definition::Method(signature, body)
                }
                Task::ModuleMetadata(kind, name) => {
                    let fields = kind.fields(&name, &mut linker)?;
                    linker.singleton(kind.implementation(), fields)
                }
                Task::ServiceLoad(caller, choice) => {
                    let (signature, body) = services::caller_load(caller, choice, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::JdbcDriverManager(scope, operation) => {
                    let (signature, body) = operation.caller_body(scope, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ServiceAccess(caller) => Definition::ServiceAccess(caller),
                Task::MainThread => {
                    let loader = linker.loader(linker.application_loader());
                    let name = concat::word("main", &mut linker);
                    let group = linker.main_thread_group();
                    linker.singleton(Builtin::Thread, threads::main_fields(loader, name, group))
                }
                Task::ThreadGroupRoot(system) => {
                    let name = concat::word(if system { "system" } else { "main" }, &mut linker);
                    let parent = if system {
                        W::RefNull(NULL_REF)
                    } else {
                        W::Call(linker.request(Task::ThreadGroupRoot(true)))
                    };
                    linker.singleton(
                        Builtin::ThreadGroup,
                        threads::group::root_fields(name, parent),
                    )
                }
                Task::VirtualThreadGroup => {
                    let name = concat::word("VirtualThreads", &mut linker);
                    let parent = W::Call(linker.system_thread_group());
                    linker.singleton(
                        Builtin::ThreadGroup,
                        threads::group::root_fields(name, parent),
                    )
                }
                Task::CurrentThread => {
                    let globals = linker.thread_globals();
                    let main = linker.request(Task::MainThread);
                    let class = linker.builtin_instance(Builtin::Thread);
                    let signature = Signature {
                        params: vec![],
                        result: Some(Value::Ref(class)),
                    };
                    Definition::Method(
                        signature,
                        Body::new(
                            [PAYLOAD],
                            vec![
                                W::GlobalGet(globals.current),
                                W::LocalTee(0),
                                W::RefIsNull,
                                W::If(BlockType::Result(PAYLOAD)),
                                W::Call(main),
                                W::Else,
                                W::LocalGet(0),
                                W::End,
                                W::End,
                            ],
                        ),
                    )
                }
                Task::RuntimeInstance => linker.singleton(shutdown::RUNTIME, []),
                Task::GuestExit => Definition::GuestExit {
                    globals: linker.shutdown_globals(),
                    current: linker.thread_globals().current,
                    host_exit: linker.import(Import::Exit),
                },
                Task::RuntimeVersion => {
                    let release = linker.classes.target_release();
                    let display = linker
                        .string_literal(&release.to_string().encode_utf16().collect::<Vec<_>>())
                        .1;
                    let numbers = linker.classes.load("[I")?;
                    linker.singleton(
                        Builtin::Language(super::language::Class::RuntimeVersion),
                        [
                            W::Call(display),
                            W::I32Const(i32::from(release)),
                            W::I32Const(0),
                            W::I32Const(0),
                            W::I32Const(0),
                            W::ArrayNewFixed {
                                array_type_index: numbers,
                                array_size: 4,
                            },
                        ],
                    )
                }
                Task::ForName(scope) => {
                    let (signature, body) = resource::lookup::for_name(scope, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ForNameWithoutInitialization => {
                    let signature = linker.signature(resource::lookup::LOADER_DESCRIPTOR)?;
                    Definition::Method(
                        signature,
                        resource::lookup::without_initialization(&mut linker)?,
                    )
                }
                Task::ForNameLiteral(scope, class) => {
                    let initialize = linker.initialize(class);
                    linker.mirror_initializers.insert(class, initialize);
                    let (signature, body) =
                        resource::lookup::for_name_literal(scope, class, &mut linker);
                    Definition::Method(signature, body)
                }
                Task::ForNameAbsent(scope) => {
                    let (signature, body) = resource::lookup::for_name_absent(scope, &mut linker);
                    Definition::Method(signature, body)
                }
                Task::ForNameSet(scope, classes) => {
                    let targets: Vec<_> = classes
                        .into_iter()
                        .map(|class| {
                            let name =
                                concat::word(&linker.classes.binary_name(class), &mut linker);
                            let target = linker.request(Task::ForNameLiteral(scope, class));
                            (name, target)
                        })
                        .collect();
                    let (signature, body) = resource::lookup::for_name_set(targets, &mut linker);
                    Definition::Method(signature, body)
                }
                Task::ArrayClass => {
                    Definition::ArrayClass(resource::lookup::ArrayClass::new(&mut linker))
                }
                Task::InitializeMirror => {
                    let class = linker.classes.load_builtin(Builtin::Class);
                    Definition::InitializeMirror(Signature {
                        params: vec![Value::Ref(class)],
                        result: None,
                    })
                }
                Task::ResolveClass => {
                    let string = linker.runtime_string();
                    let class = linker.builtin_instance(Builtin::Class);
                    let equals = linker.string_equals();
                    let hash = super::documents::virtual_call(
                        Builtin::String,
                        "hashCode",
                        "()I",
                        &mut linker,
                    )?;
                    Definition::ResolveClass(
                        Signature {
                            params: vec![Value::Ref(string), Value::Int],
                            result: Some(Value::Ref(class)),
                        },
                        equals,
                        hash,
                        linker.exception(Builtin::NullPointerException),
                        linker.exception(Builtin::ClassNotFoundException),
                        linker.exception(Builtin::NoClassDefFoundError),
                    )
                }
                Task::ClassAssignable => {
                    linker.classes.load("[I")?;
                    Definition::ClassAssignable
                }
                Task::DefinedClassAssignable => {
                    let (signature, body) =
                        resource::class_type::defined_assignability(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::SealedSubtypeAllowed => {
                    let (signature, code, equals) = resource::sealed::subtype_check(&mut linker)?;
                    Definition::SealedSubtypeAllowed(signature, code, equals)
                }
                Task::DefinedPermittedSubclasses => {
                    let (signature, body) =
                        resource::sealed::defined_permitted_subclasses(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::AnnotationMetadata => {
                    let class = linker.classes.load_builtin(Builtin::Class);
                    Definition::AnnotationMetadata(super::annotation::presence::signature(class))
                }
                Task::DynamicAnnotationMetadata => {
                    let (signature, body) = super::annotation::presence::dynamic(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ClassNewInstance(caller) => {
                    let class = linker.builtin_instance(Builtin::Class);
                    let lookup = linker.request(Task::Method(MethodRef {
                        class: Builtin::Class.name().into(),
                        name: "getDeclaredConstructor".into(),
                        descriptor: "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;".into(),
                    }));
                    let construct = linker.reflect_call(caller, Call::Construct)?;
                    let body =
                        resource::class_type::new_instance(class, lookup, construct, &mut linker)?;
                    Definition::Method(
                        Signature {
                            params: vec![Value::Ref(class)],
                            result: Some(Value::Ref(OBJECT)),
                        },
                        body,
                    )
                }
                Task::MethodType(signature) => {
                    let (signature, body) = signature.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::MethodHandlesLookup(caller) => {
                    let mut code = Vec::new();
                    super::language::lookup::original(caller, &mut linker, &mut code);
                    code.push(W::End);
                    let lookup = linker
                        .classes
                        .load_builtin(super::language::lookup::BUILTIN);
                    Definition::Method(
                        Signature {
                            params: Vec::new(),
                            result: Some(Value::Ref(lookup)),
                        },
                        Body::new([], code),
                    )
                }
                Task::InternMethodType => {
                    let (signature, body) =
                        super::language::method_type::factory::intern(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::CreateMethodType => {
                    let (signature, body) =
                        super::language::method_type::factory::create(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::RenderMethodType(descriptor) => {
                    let (signature, body) =
                        super::language::method_type::render::emit(descriptor, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::DynamicConstant(owner, index) => {
                    let (signature, body) =
                        super::constant_dynamic::compile(owner, index, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::CopyConstantFailure => Definition::CopyConstantFailure {
                    throwable: linker.classes.load_builtin(Builtin::Throwable),
                    string: linker.runtime_string(),
                    function: definitions.len() as u32,
                },
                Task::Dynamic(owner, index) => {
                    let file = linker
                        .classes
                        .file(owner)
                        .context("missing invokedynamic caller")?;
                    let site = file.dynamic_call(index)?;
                    let compiled = if lambda::is_bootstrap(&site) {
                        lambda::compile(owner, &file, &site, &mut linker)
                    } else if record::is_bootstrap(&site) {
                        record::compile(owner, &file, &site, &mut linker)
                    } else if super::switch::is_bootstrap(&site) {
                        super::switch::compile(owner, &file, &site, &mut linker)
                    } else {
                        concat::compile(&file, &site, &mut linker)
                    };
                    match compiled {
                        Ok((signature, body)) => Definition::Method(signature, body),
                        Err(error)
                            if linker.indices.contains_key(&Task::InitializeMirror)
                                || !linker.reflection.invokes.is_empty() =>
                        {
                            defer_code(
                                Signature::parse(&site.descriptor, |_| Ok(OBJECT))?,
                                error,
                                Builtin::BootstrapMethodError,
                                &mut deferred,
                                definitions.len() as u32,
                                &mut linker,
                            )
                        }
                        Err(error) => return Err(error),
                    }
                }
                Task::LambdaInvoke(class, index) => {
                    let lambda = linker.lambdas[&class].clone();
                    let (signature, body) = lambda.emit(class, index, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::AnnotationInvoke(class, method) => {
                    let proxy = linker.annotation_instances.proxy(class).unwrap().clone();
                    let (signature, body) = proxy.emit(method, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ProxyInvoke(class, owner, method) => {
                    let (signature, body) = proxy::forward(class, owner, method, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ProxyMethodObject => Definition::ProxyMethodCache(
                    reflection::proxy_methods::Cache::new(&mut linker)?,
                ),
                Task::ProxyConstructor(class) => {
                    let handler = linker.classes.load_builtin(proxy::HANDLER);
                    let signature = Signature {
                        params: vec![Value::Ref(class), Value::Ref(handler)],
                        result: None,
                    };
                    Definition::Method(
                        signature,
                        proxy::constructor(class, &mut linker, Vec::new()),
                    )
                }
                Task::EmptyAnnotations => {
                    let array = linker.classes.load("[Ljava/lang/annotation/Annotation;")?;
                    let global = linker.global(Value::Ref(array));
                    Definition::Method(
                        Signature {
                            params: vec![],
                            result: Some(Value::Ref(array)),
                        },
                        Body::new(
                            [],
                            vec![
                                W::GlobalGet(global),
                                W::RefIsNull,
                                W::If(BlockType::Empty),
                                W::ArrayNewFixed {
                                    array_type_index: array,
                                    array_size: 0,
                                },
                                W::GlobalSet(global),
                                W::End,
                                W::GlobalGet(global),
                                W::End,
                            ],
                        ),
                    )
                }
                Task::RepeatableAnnotations => {
                    let mirror = linker.builtin_instance(Builtin::Class);
                    let row = linker.classes.load("[Ljava/lang/annotation/Annotation;")?;
                    Definition::RepeatableAnnotations(Signature {
                        params: vec![Value::Ref(mirror), Value::Ref(OBJECT)],
                        result: Some(Value::Ref(row)),
                    })
                }
                Task::DeclarationAnnotations(source) => {
                    let row = linker.classes.load("[Ljava/lang/annotation/Annotation;")?;
                    if linker.declaration_annotations.is_none() {
                        linker.declaration_annotations =
                            Some(annotation_declarations::Declarations::new(row, &mut linker));
                    }
                    linker
                        .declaration_annotations
                        .as_mut()
                        .unwrap()
                        .enable(source);
                    if source == annotation_declarations::Source::InheritedClass {
                        linker.declaration_annotations(annotation_declarations::Source::Class);
                    }
                    Definition::DeclarationAnnotations(
                        Signature {
                            params: vec![
                                Value::Int;
                                if source == annotation_declarations::Source::RecordComponent {
                                    2
                                } else {
                                    1
                                }
                            ],
                            result: Some(Value::Ref(
                                if source == annotation_declarations::Source::DefaultValue {
                                    OBJECT
                                } else {
                                    row
                                },
                            )),
                        },
                        source,
                    )
                }
                Task::QueryAnnotation(query) => {
                    let (signature, body) = query.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::GenericQuery(query) => {
                    let result = query.result(&mut linker)?;
                    let mut plan = std::mem::take(&mut linker.generic_queries);
                    plan.enable(query, result, &mut linker)?;
                    linker.generic_queries = plan;
                    Definition::GenericQuery(
                        Signature {
                            params: vec![Value::Int; if query.indexed() { 2 } else { 1 }],
                            result: Some(result),
                        },
                        query,
                    )
                }
                Task::GenericQueryPage(..)
                | Task::ParameterPage(_)
                | Task::ParameterAnnotationPage(_)
                | Task::ReflectRoutePage(..)
                | Task::ResolveClassPage(_)
                | Task::SerializationLookupPage(_) => {
                    unreachable!("reflection pages are added after reachability")
                }
                Task::EnclosingExecutable(kind) => {
                    linker.enable_reflection()?;
                    linker.generic_queries.enable_enclosure();
                    Definition::EnclosingExecutable(reflection::enclosing::Linked::new(
                        kind,
                        &mut linker,
                    )?)
                }
                Task::DefinedEnclosingExecutable(kind) => {
                    linker.reflection.query(kind, None, None);
                    Definition::DefinedEnclosingExecutable(reflection::enclosing::Runtime::new(
                        kind,
                        &mut linker,
                    )?)
                }
                Task::LinkedFinalMethods => Definition::Method(
                    Signature {
                        params: Vec::new(),
                        result: Some(Value::Ref(linker.classes.load("[B")?)),
                    },
                    Body::new([], vec![W::Unreachable, W::End]),
                ),
                Task::StackPrint(sink) => {
                    let (signature, body) = stack_trace::emit_print(sink, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::StackCapture(capture) => Definition::StackCapture(
                    capture,
                    linker.classes.load_builtin(Builtin::Throwable),
                ),
                Task::SaveInitializationError => {
                    let (signature, body) = exceptions::initialization_error(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::BitSetHelper(helper) => {
                    let (signature, body) = helper.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ListHelper(helper) => {
                    let (signature, body) = helper.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::TreeSetHelper(helper, map) => {
                    let (signature, body) = helper.emit(map, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::DequeHelper(helper) => {
                    let (signature, body) = helper.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::StreamHelper(helper) => {
                    let (signature, body) = helper.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::MapHelper(helper) => {
                    let (signature, body) = helper.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::EnumMapNull => linker.singleton(Builtin::Object, []),
                Task::BundleRequest(scope, request) => {
                    let (signature, body) = request.emit(scope, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::BundleCandidate(scope) => {
                    let (signature, body) = bundles::candidate(scope, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::BundlePath(scope) => {
                    let (signature, body) = bundles::path(scope, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::BundleFactory(source, cache) => {
                    let (signature, body) = bundles::factory(source, cache, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::Services(helper) => {
                    if linker.service_catalogue.is_none() {
                        linker.service_catalogue = Some(services::Catalogue::read(&mut linker)?);
                    }
                    Definition::Services(helper)
                }
                Task::ConcatStrings(count) => {
                    let (signature, body) = concat::strings(count, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::IntegralChars => {
                    let chars = linker.classes.load("[C")?;
                    Definition::Method(
                        Signature {
                            params: vec![Value::Long],
                            result: Some(Value::Ref(chars)),
                        },
                        concat::integral_chars(chars),
                    )
                }
                Task::LookupDefinedMethod(public) => {
                    let (signature, body) = reflection::defined::lookup(public, &mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ReflectMissingExecutable => {
                    let (signature, body) =
                        reflection::method_text::missing_executable(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ReadDefinedParameters => {
                    let (signature, body) = reflection::defined::parameters(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::ScopedReflectLookup(requested) => {
                    compile_method(&mut linker, &requested, false, true)?
                }
                Task::VerifyReflectClass => Definition::VerifyReflectClass,
                Task::InvokeDefinedMethod => {
                    let (signature, body) = reflection::defined::invoke(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::InitializeDefinedClass => {
                    let (signature, body) = reflection::defined::initialize(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::UnboxDefinedArgument => {
                    let (signature, body) = reflection::defined::unbox(&mut linker);
                    Definition::Method(signature, body)
                }
                Task::ReflectInvoke(caller, call) => {
                    if !linker.reflection_permissions.contains_key(&caller) {
                        let bytes = linker.classes.load("[B")?;
                        let global = linker.global(Value::Ref(bytes));
                        linker.reflection_permissions.insert(caller, global);
                    }
                    Definition::ReflectInvoke(
                        call.signature(true, &mut linker)?,
                        caller,
                        call,
                        [
                            linker.exception(Builtin::NullPointerException),
                            linker.exception(Builtin::IllegalAccessException),
                        ],
                        linker.request(Task::ReflectRoute(call)),
                    )
                }
                Task::FieldUpdaterAccess(caller) => {
                    if !linker.reflection_permissions.contains_key(&caller) {
                        let bytes = linker.classes.load("[B")?;
                        let global = linker.global(Value::Ref(bytes));
                        linker.reflection_permissions.insert(caller, global);
                    }
                    let field = linker.classes.load_builtin(Builtin::Field);
                    Definition::FieldUpdaterAccess(
                        Signature {
                            params: vec![Value::Ref(field)],
                            result: Some(Value::Int),
                        },
                        caller,
                    )
                }
                Task::FieldUpdaterFactory(kind, caller, lookup, policy) => {
                    let class = linker.classes.load_builtin(Builtin::Class);
                    let string = linker.runtime_string();
                    let updater = linker.classes.load_builtin(kind.base());
                    let mut code = Vec::new();
                    let locals = concurrent::field_updater::factory(
                        kind,
                        caller,
                        lookup,
                        policy,
                        &mut linker,
                        &mut code,
                    )?;
                    code.push(W::End);
                    Definition::Method(
                        Signature {
                            params: vec![Value::Ref(class), Value::Ref(string)],
                            result: Some(Value::Ref(updater)),
                        },
                        Body::new(locals, code),
                    )
                }
                Task::ReflectRoute(call) => {
                    let mut signature = call.signature(true, &mut linker)?;
                    signature.params[0] = Value::Int;
                    if call == Call::CanAccess {
                        signature.result = None;
                    }
                    Definition::ReflectRoute(signature, call)
                }
                Task::ReflectOverride(caller, trying) => {
                    let mut params = vec![Value::Ref(OBJECT)];
                    if !trying {
                        params.push(Value::Int);
                    }
                    let signature = Signature {
                        params,
                        result: trying.then_some(Value::Int),
                    };
                    let inaccessible = if linker.classes.target_release() >= 9 {
                        Builtin::InaccessibleObjectException
                    } else {
                        Builtin::SecurityException
                    };
                    Definition::ReflectOverride(
                        signature,
                        caller,
                        trying,
                        linker.exception(Builtin::NullPointerException),
                        linker.exception(inaccessible),
                        concat::word("Unable to make member accessible", &mut linker),
                    )
                }
                Task::NestHostFailure(failure) => linker.emit_nest_host_failure(failure),
                Task::MissingClassCause {
                    legacy_symbol,
                    missing,
                } => linker.emit_missing_class_cause(legacy_symbol.is_some(), &missing),
                Task::ReflectHelper(helper) => {
                    let (signature, body) = helper.emit(&mut linker);
                    Definition::Method(signature, body)
                }
                Task::ReflectAdapter(id, call) => {
                    let member = linker.reflection.members[id as usize].clone();
                    Definition::ReflectAdapter(reflection::Adapter::new(
                        &member,
                        call,
                        None,
                        &mut linker,
                    )?)
                }
                Task::ReflectCallerAdapter(id, caller) => {
                    let member = linker.reflection.members[id as usize].clone();
                    let target = if resource::lookup::is_caller_for_name(&member.reference) {
                        linker.for_name(caller)
                    } else if super::language::lookup::is_original(&member.reference) {
                        let caller = linker.classes.defining_class(caller);
                        linker.request(Task::MethodHandlesLookup(caller))
                    } else if let Some(query) =
                        super::language::package::caller_query(&member.reference)
                    {
                        linker.caller_package_query(caller, query)
                    } else if let Some(access) = member.scoped_resource {
                        linker.scoped_resource(access, caller)
                    } else if member.reference.class == Builtin::ClassLoader.name()
                        && resource::parallel::is_registration(&member.reference)
                    {
                        linker.loader_register_parallel(caller)
                    } else if let Some(trying) = member.access_override() {
                        linker.request(Task::ReflectOverride(caller, trying))
                    } else if let Some(kind) =
                        concurrent::field_updater::Kind::factory(&member.reference)
                    {
                        let caller = linker.classes.defining_class(caller);
                        linker.field_updater_factory(kind, caller, None, None)?
                    } else {
                        linker.class_new_instance(caller)
                    };
                    Definition::ReflectAdapter(reflection::Adapter::new(
                        &member,
                        Call::Invoke,
                        Some(target),
                        &mut linker,
                    )?)
                }
                Task::MonitorContention => Definition::MonitorContention(
                    linker.exception(Builtin::IllegalMonitorStateException),
                ),
                Task::LockQueue(operation) => {
                    let (signature, body) = operation.emit(&mut linker);
                    Definition::Method(signature, body)
                }
                Task::Thread(scheduler::Operation::BeginShutdown) => Definition::BeginShutdown,
                Task::Thread(operation) => {
                    let (signature, body) = operation.emit(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::Monitor(operation) => {
                    let (signature, body) = operation.emit(&mut linker);
                    Definition::Method(signature, body)
                }
                Task::MonitorAcquisitionDepth => Definition::MonitorAcquisitionDepth,
                Task::ManagementThreadSnapshot => {
                    let (signature, body) =
                        super::language::management::thread_info::snapshot(&mut linker)?;
                    Definition::Method(signature, body)
                }
                Task::LinkedClassCount => Definition::LinkedClassCount,
                Task::ThreadContention(action) => {
                    let (signature, body) = action.emit(&mut linker);
                    Definition::Method(signature, body)
                }
                Task::Reference(helper) => {
                    let (signature, body) = helper.emit(&mut linker);
                    Definition::Method(signature, body)
                }
                task @ (Task::Method(_) | Task::MonitorBody(_)) => {
                    let (requested, wrap) = match task {
                        Task::Method(requested) => (requested, true),
                        Task::MonitorBody(requested) => (requested, false),
                        _ => unreachable!(),
                    };
                    match compile_method(&mut linker, &requested, wrap, false) {
                        Ok(definition) => definition,
                        Err(error)
                            if linker.reflection.invokes.is_empty()
                                && !linker.indices.contains_key(&Task::InitializeMirror) =>
                        {
                            return Err(error);
                        }
                        Err(error) => {
                            let owner = linker.classes.load(&requested.class)?;
                            let Some(method) = linker.declared_method(owner, &requested) else {
                                return Err(error);
                            };
                            let mut signature =
                                Signature::parse(&requested.descriptor, |_| Ok(OBJECT))?;
                            if method.access & STATIC == 0 {
                                signature.params.insert(0, Value::Ref(owner));
                            }
                            deferred.insert(definitions.len() as u32, error);
                            let exception =
                                linker.exception(Builtin::UnsupportedOperationException);
                            let mut code = Vec::from(exceptions::throw_new(exception));
                            code.push(W::End);
                            Definition::Method(signature, Body::new([], code))
                        }
                    }
                }
            };
            // Initializers and mirrors can receive prefixes after linking.
            if !matches!(
                linker.queue[definitions.len()],
                Task::Initialize(_) | Task::Mirror(_)
            ) {
                match &mut definition {
                    Definition::Method(_, body) => body.compact(),
                    Definition::ReflectAdapter(adapter) => adapter.body.compact(),
                    _ => {}
                }
            }
            definitions.push(definition);
        }
        if linker.command_status.is_some()
            && linker.indices.contains_key(&Task::RegisterFinalizable)
            && !linker
                .indices
                .contains_key(&Task::Thread(scheduler::Operation::StartFinalizer))
            && super::finalization::needs_worker(&linker.classes)
        {
            linker.thread_op(scheduler::Operation::StartFinalizer);
        }
        if linker.thread_scheduling {
            let mains: Vec<_> = definitions
                .iter()
                .filter_map(|definition| match definition {
                    Definition::Start { main, .. } => Some(*main),
                    _ => None,
                })
                .collect();
            for main in mains {
                linker.request(Task::ScheduleMain(main));
            }
            if linker.command_status.is_some()
                && definitions.iter().any(|definition| {
                    matches!(
                        definition,
                        Definition::Initializer {
                            failure: Some(_),
                            ..
                        }
                    )
                })
            {
                linker.monitor(super::monitor::Operation::Enter);
                linker.monitor(super::monitor::Operation::Exit);
            }
            if linker.indices.contains_key(&Task::MonitorContention) {
                linker.thread_op(scheduler::Operation::BlockOnMonitor);
            }
            linker.thread_op(scheduler::Operation::Tick);
        }
        let allocated = linker.allocated.len();
        linker.expand_virtual_calls(&deferred)?;
        linker.expand_mirrors();
        linker.expand_serialization();
        linker.expand_object_graph();
        linker.expand_object_output();
        linker.expand_packages();
        linker.expand_class_names()?;
        linker.expand_proxies()?;
        linker.expand_sealed_subtype_names();
        linker.expand_enum_lookup()?;
        let mut reflection = std::mem::take(&mut linker.reflection);
        let mut generic_queries = std::mem::take(&mut linker.generic_queries);
        generic_queries.prepare_scopes(&mut reflection, &mut linker)?;
        reflection.expand(&mut linker)?;
        if let Some(mut annotations) = linker.declaration_annotations.take() {
            annotations.scan(&reflection.members, &mut linker);
            linker.declaration_annotations = Some(annotations);
        }
        generic_queries.scan(&reflection.members, &mut linker)?;
        linker.generic_queries = generic_queries;
        linker.reflection = reflection;
        if let Some(mut catalogue) = linker.service_catalogue.take() {
            if linker
                .indices
                .contains_key(&Task::Services(services::Helper::Describe))
            {
                catalogue.register_types(&mut linker);
            }
            linker.service_catalogue = Some(catalogue);
        }
        if linker.runtime_class_definition {
            for kind in [MemberKind::Method, MemberKind::Constructor] {
                if linker
                    .indices
                    .contains_key(&Task::EnclosingExecutable(kind))
                {
                    linker.request(Task::DefinedEnclosingExecutable(kind));
                }
            }
            for definition in &definitions {
                match definition {
                    Definition::Reflection(
                        _,
                        Operation::Lookup {
                            kind: MemberKind::Method,
                            public,
                        },
                        _,
                    ) => {
                        linker.request(Task::LookupDefinedMethod(*public));
                        linker.array_helper(ArrayHelper::Clone);
                    }
                    Definition::Reflection(_, Operation::PermittedSubclasses, _) => {
                        linker.request(Task::DefinedPermittedSubclasses);
                    }
                    Definition::Reflection(_, Operation::Parameters, _) => {
                        linker.request(Task::ReadDefinedParameters);
                    }
                    Definition::ReflectInvoke(_, _, Call::Invoke, _, _) => {
                        linker.request(Task::InvokeDefinedMethod);
                        linker.request(Task::UnboxDefinedArgument);
                    }
                    Definition::InitializeMirror(_) => {
                        linker.request(Task::InitializeDefinedClass);
                    }
                    Definition::AnnotationMetadata(_) => {
                        linker.request(Task::DynamicAnnotationMetadata);
                    }
                    Definition::ClassAssignable => {
                        linker.request(Task::DefinedClassAssignable);
                    }
                    _ => {}
                }
            }
        }
        if definitions.len() == linker.queue.len() && allocated == linker.allocated.len() {
            break;
        }
    }

    if let Some(&driver) = linker
        .indices
        .get(&Task::Thread(scheduler::Operation::Drive))
        && linker.thread_cpu_schedule().is_some()
    {
        // A reflected CPU query may become reachable after the first scheduler body.
        let (signature, mut body) = scheduler::Operation::Drive.emit(&mut linker)?;
        debug_assert_eq!(definitions.len(), linker.queue.len());
        body.compact();
        definitions[driver as usize] = Definition::Method(signature, body);
    }

    class_names::finalize(&mut linker, &mut definitions);
    final_methods::finalize(&mut linker, &mut definitions)?;

    if let Some(&function) = linker.indices.get(&Task::SerializationLookup) {
        let Definition::SerializationLookup(lookup) = definitions[function as usize] else {
            unreachable!("serialization lookup definition");
        };
        let mut factories: Vec<_> = linker
            .indices
            .iter()
            .filter_map(|(task, &function)| {
                let Task::SerializationFactory(target) = task else {
                    return None;
                };
                Some((target.id(), function))
            })
            .collect();
        factories.sort_unstable_by_key(|&(id, _)| id);
        let (signature, body) = lookup.emit(&factories, |first, signature, mut body| {
            let page = linker.request(Task::SerializationLookupPage(first));
            debug_assert_eq!(page as usize, definitions.len());
            body.compact();
            definitions.push(Definition::Method(signature, body));
            page
        });
        definitions[function as usize] = Definition::Method(signature, body);
    }

    let mut generic_queries = std::mem::take(&mut linker.generic_queries);
    generic_queries.finalize_pages(|query, first, mut body| {
        let query_id = linker.indices[&Task::GenericQuery(query)];
        let Definition::GenericQuery(signature, _) = &definitions[query_id as usize] else {
            unreachable!("generic query definition");
        };
        let signature = signature.clone();
        let page = linker.request(Task::GenericQueryPage(query, first));
        debug_assert_eq!(page as usize, definitions.len());
        body.compact();
        definitions.push(Definition::Method(signature, body));
        page
    });
    linker.generic_queries = generic_queries;

    let routes: Vec<_> = definitions
        .iter()
        .filter_map(|definition| {
            if let Definition::ReflectRoute(signature, call) = definition {
                Some((*call, signature.clone()))
            } else {
                None
            }
        })
        .collect();
    let mut reflection_routes = BTreeMap::new();
    let mut reflection = std::mem::take(&mut linker.reflection);
    let mut register_page = |task, signature, mut body: Body| {
        let page = linker.request(task);
        debug_assert_eq!(page as usize, definitions.len());
        body.compact();
        definitions.push(Definition::Method(signature, body));
        page
    };
    if let Some(parameters) = &mut reflection.parameters {
        parameters.finalize_pages(&reflection.members, |first, signature, body| {
            register_page(Task::ParameterPage(first), signature, body)
        });
    }
    if let Some(annotations) = &mut reflection.parameter_annotations {
        annotations.finalize_pages(|first, signature, body| {
            register_page(Task::ParameterAnnotationPage(first), signature, body)
        });
    }
    for (call, signature) in routes {
        let body = reflection::route(call, &reflection, |first, body| {
            register_page(Task::ReflectRoutePage(call, first), signature.clone(), body)
        });
        reflection_routes.insert(call, body);
    }
    linker.reflection = reflection;

    // Reachable session methods register host callbacks while compiling servlet bytecode.
    let mut entry_points = entry_points.to_vec();
    if let Some(&function) = linker.indices.get(&Task::UnboxDefinedArgument) {
        entry_points.push((dynamic_class::UNBOX_ARGUMENT, function));
    }
    for (phase, name) in [
        (
            Phase::SessionExpire,
            archive_runtime::SERVLET_EXPIRE_SESSION,
        ),
        (
            Phase::SessionConsume,
            archive_runtime::SERVLET_CONSUME_SESSION,
        ),
    ] {
        if let Some(&callback) = linker.indices.get(&Task::Servlet(phase)) {
            entry_points.push((name, callback));
        }
    }
    if let Some(&poll) = linker.indices.get(&Task::FutureRefresh) {
        entry_points.push((archive_runtime::FUTURE_POLL, poll));
    }
    for &(support, name) in concurrent::stages::Support::EXPORTS {
        if let Some(&function) = linker.indices.get(&Task::FutureSupport(support)) {
            entry_points.push((name, function));
        }
    }
    if let Some(&function) = linker.indices.get(&Task::FutureSupport(
        concurrent::stages::Support::WebSocketEvent,
    )) {
        entry_points.push((archive_runtime::WEB_SOCKET_EVENT, function));
    }
    for &(support, name) in super::http::upload::Support::EXPORTS {
        if let Some(&function) = linker.indices.get(&Task::HttpUpload(support)) {
            entry_points.push((name, function));
        }
    }
    let future_tick = linker
        .indices
        .get(&Task::FutureSupport(concurrent::stages::Support::Tick))
        .copied();
    let close_sessions = linker
        .indices
        .get(&Task::Import(Import::ServletCloseSessions))
        .copied();
    let intern_string = linker
        .indices
        .get(&Task::Method(MethodRef {
            class: Builtin::String.name().into(),
            name: "intern".into(),
            descriptor: "()Ljava/lang/String;".into(),
        }))
        .copied();
    let mut reflection_permissions = BTreeMap::new();
    if !linker.reflection_permissions.is_empty() {
        let flags = reflection::dispatch_flags(&linker.reflection, &linker.classes);
        let array = linker
            .classes
            .loaded("[B")
            .expect("reflection permission array");
        for (&caller, &global) in &linker.reflection_permissions {
            let permissions = reflection::Permissions::prepare(
                &linker.reflection,
                &flags,
                caller,
                array,
                global,
                &mut linker.data,
            )?;
            reflection_permissions.insert(caller, permissions);
        }
    }
    let mut class_lookup_tables = HashMap::new();
    let mut enclosing_tables = HashMap::new();
    let mut assignability_table = None;
    for definition in &definitions {
        if let Definition::Reflection(_, operation, _) = definition
            && let Some(query) = reflection::class_lookup::Query::for_operation(*operation)
            && let std::collections::hash_map::Entry::Vacant(entry) =
                class_lookup_tables.entry(query)
        {
            let words = reflection::class_lookup::pack(query, &linker.reflection, &linker.classes);
            entry.insert(reflection::class_lookup::Table::prepare(
                words,
                &mut linker,
            )?);
        } else if let Definition::DefinedEnclosingExecutable(enclosing) = definition {
            let words = enclosing.pack(&linker.reflection, linker.classes.count());
            let table = reflection::class_lookup::Table::prepare(words, &mut linker)?;
            enclosing_tables.insert(enclosing.kind, table);
        } else if matches!(definition, Definition::ClassAssignable) {
            assignability_table = Some(resource::class_type::prepare_assignability(&mut linker)?);
        }
    }
    let mut types = TypeSection::new();
    linker
        .classes
        .emit(&mut types, linker.identity_counter.is_some());
    let thread_types = linker.thread_scheduling.then_some(linker.classes.count());
    if let Some(base) = thread_types {
        scheduler::emit_types(&mut types, base);
    }
    let extra_types = if thread_types.is_some() {
        scheduler::TYPE_COUNT
    } else {
        0
    };
    let thread_tick = linker
        .indices
        .get(&Task::Thread(scheduler::Operation::Tick))
        .copied();
    let mut function_references = BTreeSet::new();
    let mut imports = ImportSection::new();
    let (targets, mut batches) = Batches::plan(&definitions, &linker);
    let type_base = linker.classes.count() + extra_types;
    let mut metadata_functions = reflection::metadata::Functions::default();
    let member_metadata = if linker.reflection.members.is_empty() {
        None
    } else {
        let columns = definitions
            .iter()
            .filter_map(|definition| match definition {
                Definition::Reflection(_, operation, _) => {
                    reflection::metadata::Column::for_operation(*operation)
                }
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        if columns.is_empty() {
            None
        } else {
            let function_types = batches.function_types(type_base, &targets);
            let packed = reflection::metadata::Packed::new(
                &columns,
                &linker.reflection.members,
                &targets,
                &function_types,
                &mut metadata_functions,
            );
            Some(reflection::metadata::Table::prepare(packed, &mut linker)?)
        }
    };
    let mut var_handle_nestmates = if linker.indices.contains_key(&Task::VarHandleNestmates) {
        Some(super::language::var_handle::fields::nestmates(&mut linker)?)
    } else {
        None
    };
    let mut functions = FunctionSection::new();
    let mut tags = TagSection::new();
    let mut globals = GlobalSection::new();
    let mut exports = ExportSection::new();
    let mut code = CodeSection::new();
    for (index, kind) in linker.globals.iter().enumerate() {
        let ty = kind.wasm();
        let tracks_synchronizers = linker.synchronizer_tracking == Some(index as u32);
        let value = match ty {
            ValType::I32 if tracks_synchronizers => ConstExpr::i32_const(i32::from(
                linker.indices.contains_key(&Task::ManagementThreadSnapshot),
            )),
            ValType::I32 => ConstExpr::i32_const(0),
            ValType::I64 => ConstExpr::i64_const(0),
            ValType::F32 => ConstExpr::f32_const(0.0.into()),
            ValType::F64 => ConstExpr::f64_const(0.0.into()),
            ValType::Ref(reference) => ConstExpr::ref_null(reference.heap_type),
            ValType::V128 => unreachable!("unsupported global type"),
        };
        globals.global(
            GlobalType {
                val_type: ty,
                mutable: !tracks_synchronizers,
                shared: false,
            },
            &value,
        );
    }
    let trace_on_throw = linker
        .trace_layout
        .map(|_| linker.indices[&Task::StackCapture(stack_trace::Capture::Ensure)]);
    let emission = Emission {
        targets: &targets,
        ticks: [future_tick, thread_tick],
        thread_types,
        trace_on_throw,
        trace_on_suspend: linker
            .indices
            .get(&Task::Thread(scheduler::Operation::TraceSnapshot))
            .copied(),
    };
    let mut reflection_parameter_sources = [None; 2];
    let mut trace_frames = archive_runtime::stack_trace::Frames::new();
    let mut dependencies = (!deferred.is_empty()).then(Vec::new);
    let mut identity =
        super::identity::Layout::new(linker.identity_counter.is_some(), batches.function_count());
    let array_mirror = |class| linker.indices[&Task::Mirror(class)];
    let runtime_arrays = linker.dynamic_arrays.map(|layout| RuntimeArrayTypes {
        layout,
        mirror: &array_mirror,
    });
    let type_tests = TypeTests::new(
        &linker.classes,
        linker
            .queue
            .iter()
            .enumerate()
            .filter_map(|(index, task)| match task {
                Task::Array(ArrayHelper::Test(expected)) => Some((*expected, index as u32)),
                _ => None,
            }),
    );
    for (index, definition) in definitions.into_iter().enumerate() {
        let type_index = type_base + imports.len() + functions.len();
        let optional = if let Definition::ReflectAdapter(adapter) = &definition {
            [adapter.target, adapter.initializer]
        } else {
            [None; 2]
        };
        let dynamic_initializer = matches!(&definition, Definition::InitializeMirror(_));
        let mut known = LinkDependencies::default();
        if dependencies.is_some()
            && let Definition::Reflection(_, operation, _) = &definition
        {
            linker
                .reflection
                .metadata_dependencies(*operation, &mut known.direct);
        }
        if dependencies.is_some()
            && linker.indices.contains_key(&Task::InitializeMirror)
            && let Definition::Virtual(_, call, _, _) = &definition
            && let Some(targets) = linker.implementations.get(call)
        {
            for (&class, target) in targets {
                if let DispatchTarget::Method(target) = *target {
                    known.virtual_dispatch.push((class, target));
                }
            }
        }
        let (signature, mut body) = match definition {
            Definition::Import(import) => {
                let (params, result) = import.signature();
                types
                    .ty()
                    .function(params.iter().copied(), result.iter().copied());
                imports.import(
                    archive_runtime::MODULE,
                    import.name(),
                    EntityType::Function(type_index),
                );
                if let Some(dependencies) = &mut dependencies {
                    dependencies.push(known);
                }
                continue;
            }
            Definition::System(stream) => (
                Signature {
                    params: Vec::new(),
                    result: None,
                },
                standard::system(
                    stream,
                    linker.streams,
                    linker.streams_initialized,
                    linker.standard_input,
                ),
            ),
            Definition::Method(signature, body) => (signature, body),
            Definition::VarHandleNestmates => var_handle_nestmates
                .take()
                .expect("linked lookup nest table"),
            Definition::StringLiteral {
                chars,
                string,
                global,
                data,
            } => (
                Signature {
                    params: vec![Value::Int],
                    result: Some(Value::Ref(string)),
                },
                standard::literal(chars, string, global, data, intern_string),
            ),
            Definition::Services(helper) => linker
                .service_catalogue
                .as_ref()
                .expect("service catalogue")
                .emit(helper),
            Definition::ServiceAccess(caller) => services::access(caller, &linker.classes),
            Definition::EnumCompare(signature, code, class, null, incompatible) => (
                signature,
                enums::compare(&linker.classes, code, class, null, incompatible),
            ),
            Definition::EnumLookup(signature, query) => (
                signature,
                linker
                    .enum_lookup
                    .as_ref()
                    .expect("enum lookup registered")
                    .emit(query),
            ),
            Definition::CopyConstantFailure {
                throwable,
                string,
                function,
            } => {
                super::constant_dynamic::copy_failure(&linker.classes, throwable, string, function)
            }
            Definition::StackCapture(capture, throwable) => {
                capture.emit(throwable, linker.trace_layout)
            }
            Definition::MonitorAcquisitionDepth => {
                let mut code = Vec::new();
                if let Some(trace) = linker.trace_layout.filter(|_| linker.monitor_snapshots) {
                    trace.capture(&mut code);
                    code.extend([
                        W::RefCastNonNull(HeapType::Concrete(trace.array)),
                        W::ArrayLen,
                    ]);
                } else {
                    code.push(W::I32Const(-1));
                }
                code.push(W::End);
                (
                    Signature {
                        params: vec![],
                        result: Some(Value::Int),
                    },
                    Body::new([], code),
                )
            }
            Definition::ServletStart => {
                let (signature, mut body) = linker.servlet.as_ref().unwrap().emit(Phase::Start);
                if let Some((global, getter)) = linker.servlet_default_locale {
                    body.prepend([W::Call(getter), W::GlobalSet(global)]);
                }
                (signature, body)
            }
            Definition::ServletStop => linker.servlet.as_ref().unwrap().stop(close_sessions),
            Definition::ServletAllow(allow) => allow.emit(&linker.classes),
            Definition::Start { main, status, exit } => {
                let entry = linker
                    .indices
                    .get(&Task::ScheduleMain(main))
                    .copied()
                    .unwrap_or(main);
                let mut code = vec![W::I32Const(0), W::GlobalSet(status), W::Call(entry)];
                if let Some(&delete) = linker.indices.get(&Task::Import(Import::DeleteFilesOnExit)) {
                    code.push(W::Call(delete));
                }
                code.extend([
                    W::GlobalGet(status),
                    W::If(BlockType::Empty),
                    W::GlobalGet(status),
                    W::Call(exit),
                    W::Unreachable,
                    W::End,
                    W::End,
                ]);
                (command::signature(), Body::new([], code))
            }
            Definition::BeginShutdown => {
                let mut code = Vec::new();
                if let Some(start) = linker
                    .indices
                    .get(&Task::Thread(scheduler::Operation::StartHooks))
                {
                    code.push(W::Call(*start));
                }
                code.push(W::End);
                (command::signature(), Body::new([], code))
            }
            Definition::GuestExit {
                globals,
                current,
                host_exit,
            } => {
                let drive = linker
                    .indices
                    .get(&Task::Thread(scheduler::Operation::Drive))
                    .copied();
                let delete = linker.indices.get(&Task::Import(Import::DeleteFilesOnExit)).copied();
                shutdown::exit(globals, current, host_exit, drive, delete)
            }
            Definition::LinkedClassCount => (
                Signature {
                    params: Vec::new(),
                    result: Some(Value::Long),
                },
                Body::new(
                    [],
                    vec![W::I64Const(linker.classes.linked_class_count()), W::End],
                ),
            ),
            Definition::MonitorContention(error) => {
                let signature = Signature {
                    params: vec![Value::Ref(OBJECT)],
                    result: None,
                };
                let mut code = if let Some(target) = linker
                    .indices
                    .get(&Task::Thread(scheduler::Operation::BlockOnMonitor))
                {
                    vec![W::LocalGet(0), W::Call(*target)]
                } else {
                    Vec::from(exceptions::throw_new(error))
                };
                code.push(W::End);
                (signature, Body::new([], code))
            }
            Definition::RegisterFinalizable(registration) => (
                Signature {
                    params: vec![Value::Ref(OBJECT)],
                    result: None,
                },
                registration.emit(
                    &linker.classes,
                    linker
                        .indices
                        .get(&Task::Thread(scheduler::Operation::StartFinalizer))
                        .copied(),
                ),
            ),
            Definition::ObjectClass(signature, code) => (signature, linker.object_class_body(code)),
            Definition::ObjectClone {
                signature,
                code,
                cloneable,
                array_clone,
                failure,
            } => (
                signature,
                linker
                    .classes
                    .clone_body(cloneable, array_clone, code, failure),
            ),
            Definition::ArrayClass(layout) => {
                let signature = layout.signature();
                (signature, layout.emit(linker.array_mirrors()))
            }
            Definition::InitializeMirror(signature) => (signature, linker.initialize_mirror_body()),
            Definition::SerializationLookup(_) => unreachable!("finalized serialization lookup"),
            Definition::ObjectGraphAllocate(dispatch) => {
                let mut targets: Vec<_> = linker
                    .indices
                    .iter()
                    .filter_map(|(task, &function)| match *task {
                        Task::ObjectGraphFactory(target, name) => Some((target, name, function)),
                        _ => None,
                    })
                    .collect();
                targets.sort_unstable_by_key(|&(target, _, _)| target);
                dispatch.emit(&targets)
            }
            Definition::ObjectGraphApply(dispatch) => {
                let mut targets: Vec<_> = linker
                    .indices
                    .iter()
                    .filter_map(|(task, &function)| match *task {
                        Task::ObjectGraphField(target, name) => Some((target, name, function)),
                        _ => None,
                    })
                    .collect();
                targets.sort_unstable_by_key(|&(target, _, _)| target);
                dispatch.emit(&targets)
            }
            Definition::ObjectGraphLinkedClasses(components) => {
                let targets: Vec<_> = linker
                    .object_graph_linked_classes()
                    .filter_map(|class| {
                        let name = linker.classes.binary_name(class).encode_utf16().collect();
                        let literal = *linker.indices.get(&Task::Literal(name))?;
                        let mirror = *linker.indices.get(&Task::Mirror(class))?;
                        Some((literal, mirror))
                    })
                    .collect();
                components.emit(&targets)
            }
            Definition::SerializationHook(kind, dispatch) => {
                let mut targets: Vec<_> = linker
                    .indices
                    .iter()
                    .filter_map(|(task, &function)| match *task {
                        Task::SerializationHookTarget(operation, target) if operation == kind => {
                            Some((target, function))
                        }
                        _ => None,
                    })
                    .collect();
                targets.sort_unstable_by_key(|&(target, _)| target);
                dispatch.emit(&targets)
            }
            Definition::ObjectGraphRecordDispatch(dispatch) => {
                let mut targets: Vec<_> = linker
                    .indices
                    .iter()
                    .filter_map(|(task, &function)| match *task {
                        Task::ObjectGraphRecord(target) => Some((target, function)),
                        _ => None,
                    })
                    .collect();
                targets.sort_unstable_by_key(|&(id, _)| id);
                dispatch.emit(&targets)
            }
            Definition::ObjectOutputDispatch(dispatch) => {
                let mut targets: Vec<_> = linker
                    .indices
                    .iter()
                    .filter_map(|(task, &function)| match *task {
                        Task::ObjectOutputFactory(target) => Some((target, function)),
                        _ => None,
                    })
                    .collect();
                targets.sort_unstable_by_key(|&(target, _)| target);
                dispatch.emit(&targets)
            }
            Definition::ObjectInputCallbackDispatch(dispatch) => {
                let mut targets: Vec<_> = linker
                    .indices
                    .iter()
                    .filter_map(|(task, &function)| match *task {
                        Task::ObjectInputCallback(target) => Some((target, function)),
                        _ => None,
                    })
                    .collect();
                targets.sort_unstable_by_key(|&(target, _)| target);
                dispatch.emit(&targets)
            }
            Definition::ObjectOutputDefaultDispatch(dispatch) => {
                let mut targets: Vec<_> = linker
                    .indices
                    .iter()
                    .filter_map(|(task, &function)| match *task {
                        Task::ObjectOutputDefaultFields(target) => Some((target, function)),
                        _ => None,
                    })
                    .collect();
                targets.sort_unstable_by_key(|&(target, _)| target);
                dispatch.emit(&targets)
            }
            Definition::ObjectOutputDescriptorDispatch(dispatch) => {
                let mut targets: Vec<_> = linker
                    .indices
                    .iter()
                    .filter_map(|(task, &function)| match *task {
                        Task::ObjectOutputDescriptor(target) => Some((target.id(), function)),
                        _ => None,
                    })
                    .collect();
                targets.sort_unstable_by_key(|&(id, _)| id);
                dispatch.emit(&targets)
            }
            Definition::ResolveClass(..) => unreachable!("finalized class name lookup"),
            Definition::ClassAssignable => resource::class_type::assignability(
                &linker.classes,
                linker.indices.get(&Task::DefinedClassAssignable).copied(),
                assignability_table.expect("linked class relation table"),
            ),
            Definition::SealedSubtypeAllowed(signature, code, equals) => (
                signature,
                resource::sealed::subtype_table(code, &linker.sealed_subtype_names, equals),
            ),
            Definition::AnnotationMetadata(signature) => (
                signature,
                super::annotation::presence::metadata(
                    &linker.classes,
                    linker
                        .indices
                        .get(&Task::DynamicAnnotationMetadata)
                        .copied(),
                ),
            ),
            Definition::RepeatableAnnotations(signature) => (
                signature,
                linker
                    .annotation_instances
                    .unwrap_repeatable(&linker.classes),
            ),
            Definition::DeclarationAnnotations(signature, source) => (
                signature,
                linker.declaration_annotations.as_ref().unwrap().emit(
                    source,
                    &linker.classes,
                    linker
                        .indices
                        .get(&Task::DeclarationAnnotations(
                            annotation_declarations::Source::Class,
                        ))
                        .copied(),
                ),
            ),
            Definition::GenericQuery(signature, query) => {
                (signature, linker.generic_queries.emit(query))
            }
            Definition::Proxy(signature, method, layout, code) => {
                (signature, layout.emit(method, &linker.proxies, code))
            }
            Definition::ProxyMethodCache(cache) => cache.emit(linker.proxy_method_slots.len()),
            Definition::EnclosingExecutable(query) => (
                query.signature(),
                query.emit(
                    &linker.classes,
                    &linker.generic_queries,
                    linker
                        .indices
                        .get(&Task::DefinedEnclosingExecutable(query.kind))
                        .copied(),
                ),
            ),
            Definition::DefinedEnclosingExecutable(query) => {
                let table = enclosing_tables[&query.kind];
                (query.signature(), query.emit(table))
            }
            Definition::ClassPackage(signature) => {
                let mut code = Vec::new();
                let mirror = linker.classes.loaded(Builtin::Class.name()).unwrap();
                super::documents::field(mirror, reflection::CLASS_ID, 0, &mut code);
                code.push(W::LocalSet(1));
                for (&class, &package) in &linker.class_packages {
                    if let Some(package) = package {
                        code.extend([
                            W::LocalGet(1),
                            W::I32Const(class as i32),
                            W::I32Eq,
                            W::If(BlockType::Empty),
                            W::Call(package),
                            W::Return,
                            W::End,
                        ]);
                    }
                }
                if let Some(&defined) = linker.indices.get(&Task::DefinedClassPackage) {
                    code.extend([
                        W::LocalGet(1),
                        W::I32Const(crate::wasm::dynamic_class::CLASS_ID_BASE),
                        W::I32GeS,
                        W::LocalGet(1),
                        W::I32Const(i32::MAX),
                        W::I32Ne,
                        W::I32And,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Call(defined),
                        W::Return,
                        W::End,
                    ]);
                }
                code.extend([W::RefNull(NULL_REF), W::End]);
                (signature, Body::new([ValType::I32], code))
            }
            Definition::Package {
                class,
                global,
                loader,
                fields,
                mut validation,
            } => {
                let register = linker.indices.get(&Task::RegisterLoaderPackage).copied();
                if let Some(register) = register {
                    validation.extend([
                        W::GlobalGet(global),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                    ]);
                    validation.push(if loader == 0 {
                        W::RefNull(NULL_REF)
                    } else {
                        W::Call(linker.indices[&Task::Loader(loader)])
                    });
                    validation.extend(fields);
                    validation.extend([
                        W::StructNew(class),
                        W::Call(register),
                        W::GlobalSet(global),
                        W::End,
                        W::GlobalGet(global),
                        W::End,
                    ]);
                } else {
                    validation
                        .extend(resource::singleton(class, global, fields).into_instructions());
                }
                (
                    Signature {
                        params: Vec::new(),
                        result: Some(Value::Ref(class)),
                    },
                    Body::new([], validation),
                )
            }
            Definition::LoaderParallelStatus => (
                Signature {
                    params: vec![Value::Ref(
                        linker.classes.loaded(Builtin::Class.name()).unwrap(),
                    )],
                    result: Some(Value::Int),
                },
                resource::parallel::status(&linker.classes, &linker.loader_parallel_flags),
            ),
            Definition::VerifyReflectClass => {
                let mut code = Vec::new();
                let failures: BTreeMap<_, _> = linker.verification_failures.iter().collect();
                for (&class, &failure) in failures {
                    code.extend([
                        W::LocalGet(0),
                        W::I32Const(class as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(failure.throw());
                    code.push(W::End);
                }
                code.push(W::End);
                (
                    Signature {
                        params: vec![Value::Int],
                        result: None,
                    },
                    Body::new([], code),
                )
            }
            Definition::Reflection(signature, operation, mut code) => {
                let parameter_query = match operation {
                    Operation::Parameters => Some(0),
                    Operation::ParameterAnnotations => Some(1),
                    _ => None,
                };
                let source = parameter_query.map(|slot| {
                    // Methods and constructors use the same Executable metadata.
                    *reflection_parameter_sources[slot].get_or_insert(index as u32)
                });
                let body = if let Some(target) = source.filter(|&target| target != index as u32) {
                    code.extend([W::LocalGet(0), W::Call(target), W::End]);
                    Body::new([], code)
                } else {
                    linker.reflection.emit(
                        operation,
                        &linker.classes,
                        code,
                        match operation {
                            Operation::Lookup {
                                kind: MemberKind::Method,
                                public,
                            } => linker
                                .indices
                                .get(&Task::LookupDefinedMethod(public))
                                .copied(),
                            Operation::Parameters => {
                                linker.indices.get(&Task::ReadDefinedParameters).copied()
                            }
                            Operation::PermittedSubclasses => linker
                                .indices
                                .get(&Task::DefinedPermittedSubclasses)
                                .copied(),
                            _ => None,
                        },
                        linker
                            .runtime_class_definition
                            .then(|| {
                                linker
                                    .indices
                                    .get(&Task::Array(ArrayHelper::Clone))
                                    .copied()
                            })
                            .flatten(),
                        reflection::class_lookup::Query::for_operation(operation)
                            .and_then(|query| class_lookup_tables.get(&query))
                            .copied(),
                        member_metadata.as_ref(),
                        (!linker.verification_failures.is_empty())
                            .then(|| linker.indices.get(&Task::VerifyReflectClass).copied())
                            .flatten(),
                        linker.indices.get(&Task::ReflectMissingExecutable).copied(),
                    )
                };
                (signature, body)
            }
            Definition::ReflectInvoke(signature, caller, call, exceptions, route) => (
                signature,
                reflection::dispatcher(
                    call,
                    caller,
                    &linker.reflection,
                    &reflection_permissions[&caller],
                    route,
                    exceptions,
                    linker.indices.get(&Task::InvokeDefinedMethod).copied(),
                ),
            ),
            Definition::FieldUpdaterAccess(signature, caller) => (
                signature,
                reflection::updater_policy(&linker.reflection, &reflection_permissions[&caller]),
            ),
            Definition::ReflectRoute(signature, call) => (
                signature,
                reflection_routes
                    .remove(&call)
                    .expect("linked reflection route"),
            ),
            Definition::ReflectOverride(signature, caller, trying, null, inaccessible, message) => {
                (
                    signature,
                    linker.reflection.set_accessible(
                        &linker.classes,
                        caller,
                        trying,
                        null,
                        inaccessible,
                        message,
                    ),
                )
            }
            Definition::ReflectAdapter(adapter) => (adapter.signature, adapter.body),
            Definition::Initializer {
                class,
                package,
                state,
                prerequisites,
                body,
                failure,
            } => {
                // A dependency needed by verification is resolved before the
                // class starts initialization, without marking it erroneous.
                let body = if let Some(&failure) = linker.verification_failures.get(&class) {
                    failure.body()
                } else {
                    let mut body =
                        linker.initializer(class, state, prerequisites, body, failure)?;
                    if let Some(package) = package {
                        body.prepend([W::Call(package), W::Drop]);
                    }
                    body
                };
                (
                    Signature {
                        params: Vec::new(),
                        result: None,
                    },
                    body,
                )
            }
            Definition::Virtual(signature, call, null_pointer, incompatible) => {
                let body = linker.virtual_body(&signature, &call, null_pointer, incompatible);
                (signature, body)
            }
            Definition::Array(operation, exception) => (
                operation.signature(),
                operation.emit(&linker.classes, exception, runtime_arrays, &type_tests)?,
            ),
            Definition::ArrayCopy(copy) => (
                ArrayCopy::signature(),
                copy.emit(&linker.classes, runtime_arrays, &type_tests),
            ),
        };
        if let Task::Initialize(class) = linker.queue[index] {
            // Static field reachability is complete here. Only initialize
            // literal fields whose storage the linker actually allocated.
            body.prepend(linker.initialize_literals(class));
        }
        if let Task::Mirror(class) | Task::Initialize(class) = linker.queue[index]
            && let Some(Some(package)) = linker.package_registrations.get(&class)
        {
            body.prepend([W::Call(*package), W::Drop]);
        }
        for instruction in body.linkage_instructions() {
            if let W::RefFunc(function) = *instruction {
                function_references.insert(targets[function as usize].direct());
            }
            if dependencies.is_some() {
                match *instruction {
                    W::Call(target) | W::RefFunc(target)
                        if !dynamic_initializer
                            && !optional.contains(&Some(target))
                            && !known
                                .virtual_dispatch
                                .iter()
                                .any(|&(_, candidate)| candidate == target) =>
                    {
                        known.direct.push(target)
                    }
                    W::StructNew(class) | W::StructNewDefault(class) => {
                        known.allocations.push(class)
                    }
                    _ => {}
                }
            }
        }
        if let Some(dependencies) = &mut dependencies {
            dependencies.push(known);
        }
        // Logical edges remain attached to the original call even when its
        // physical dispatcher is shared with another signature-equivalent call.
        if !batches.emits(index) {
            continue;
        }
        let target = targets[index];
        if target.arm.is_some() {
            batches.push(target, signature, body);
            continue;
        }
        types.ty().function(
            signature.params.into_iter().map(Value::wasm),
            signature.result.map(Value::wasm),
        );
        functions.function(type_index);
        let (body, frame) = body.emit(emission, &mut identity);
        if let Some(frame) = frame {
            trace_frames.insert(target.direct(), frame);
        }
        code.function(&body);
    }
    if let Some(dependencies) = dependencies {
        required_linkage(&entry_points, &dependencies, deferred)?;
    }
    batches.emit(
        type_base,
        emission,
        &mut identity,
        &mut types,
        &mut functions,
        &mut code,
    );
    identity.emit(
        &linker.classes,
        extra_types,
        &mut types,
        &mut functions,
        &mut code,
    );
    for (export, root) in entry_points {
        exports.export(export, ExportKind::Func, targets[root as usize].direct());
    }
    if linker.uses_exceptions {
        let index = linker.classes.count() + extra_types + functions.len() + imports.len();
        types.ty().function([PAYLOAD], []);
        tags.tag(TagType {
            kind: TagKind::Exception,
            func_type_idx: index,
        });
    }
    if let Some(base) = thread_types {
        tags.tag(TagType {
            kind: TagKind::Exception,
            func_type_idx: base,
        });
    }
    let mut module = Module::new();
    for &(name, data) in sections {
        module.section(&CustomSection {
            name: name.into(),
            data: data.into(),
        });
    }
    if linker.runtime_class_definition
        && linker.resource_table.is_some()
        && let Some(bindings) = linker.classes.binding_archive()?
    {
        module.section(&CustomSection {
            name: archive_runtime::CLASS_BINDINGS_SECTION.into(),
            data: bindings.into(),
        });
    }
    if trace_on_throw.is_some() {
        let app_loader = linker.classes.target_release() >= 9
            && !linker.classes.separate_application_loader()
            && linker.servlet.is_none();
        let metadata =
            archive_runtime::stack_trace::encode(&trace_frames, app_loader.then_some("app"))?;
        module.section(&CustomSection {
            name: archive_runtime::stack_trace::SECTION.into(),
            data: metadata.into(),
        });
    }
    if thread_types.is_some() {
        module.section(&CustomSection {
            name: crate::wasm::THREAD_SCHEDULER_MARKER.into(),
            data: (&[][..]).into(),
        });
    }
    module.section(&types);
    if !imports.is_empty() {
        module.section(&imports);
    }
    module.section(&functions);
    let metadata_targets = metadata_functions.order();
    if !metadata_targets.is_empty() {
        let len = metadata_targets.len() as u64;
        let mut tables = TableSection::new();
        tables.table(TableType {
            element_type: RefType::FUNCREF,
            table64: false,
            minimum: len,
            maximum: Some(len),
            shared: false,
        });
        module.section(&tables);
    }
    if !tags.is_empty() {
        module.section(&tags);
    }
    if !globals.is_empty() {
        module.section(&globals);
    }
    module.section(&exports);
    if !function_references.is_empty() || !metadata_targets.is_empty() {
        let mut elements = ElementSection::new();
        if !metadata_targets.is_empty() {
            elements.active(
                None,
                &ConstExpr::i32_const(0),
                Elements::Functions(metadata_targets.into()),
            );
        }
        if !function_references.is_empty() {
            elements.declared(Elements::Functions(
                function_references.into_iter().collect::<Vec<_>>().into(),
            ));
        }
        module.section(&elements);
    }
    let data = linker.data.finish();
    if !data.is_empty() {
        module.section(&DataCountSection { count: data.len() });
    }
    module.section(&code);
    if !data.is_empty() {
        module.section(&data);
    }
    let bytes = module.finish();
    let mut features = wasmparser::WasmFeatures::default();
    if thread_types.is_some() {
        features.insert(wasmparser::WasmFeatures::STACK_SWITCHING);
    }
    validation::module(
        &bytes,
        features,
        imports.len(),
        &targets,
        &linker.queue,
        &linker.classes,
    )?;
    Ok(bytes)
}

fn compile_method<R: Read + Seek>(
    linker: &mut Linker<R>,
    requested: &MethodRef,
    wrap: bool,
    scoped_lookup: bool,
) -> Result<Definition> {
    let context = || {
        format!(
            "{}{} in {}",
            requested.name, requested.descriptor, requested.class
        )
    };
    let class = linker.classes.load(&requested.class)?;
    if linker.classes.builtin(class).is_some() {
        let method = linker
            .classes
            .builtin_method(class, &requested.name, &requested.descriptor)
            .with_context(context)?;
        let mut signature = linker.signature(&requested.descriptor)?;
        let mut code = Vec::new();
        let access = method.access(linker.classes.target_release());
        if access & STATIC == 0 {
            signature.params.insert(0, Value::Ref(class));
            if requested.name != CONSTRUCTOR {
                code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NullPointerException),
                ));
                code.push(W::End);
            }
        }
        let backing = match &method {
            BuiltinMethod::Collections(method) => method.backing_monitor(),
            BuiltinMethod::Concurrent(method) => method.backing_monitor(),
            BuiltinMethod::FilteredOutput(method) => {
                method.backing_monitor(linker.classes.target_release())
            }
            _ => None,
        };
        if wrap
            && let BuiltinMethod::Concurrent(method) = &method
            && let Some(lock) = method.queue_guard()
        {
            let target = linker.request(Task::MonitorBody(requested.clone()));
            let body = lock.wrap(class, &signature, target, linker)?;
            return Ok(Definition::Method(signature, body));
        }
        if wrap
            && matches!(
                method,
                BuiltinMethod::Loader(resource::LoaderMethod::LoadClassWithResolve)
            )
        {
            let target = linker.request(Task::MonitorBody(requested.clone()));
            let lock = resource::parallel::monitor(class, linker)?;
            let body = super::monitor::wrap(&signature, target, lock, false, linker);
            return Ok(Definition::Method(signature, body));
        }
        if wrap
            && matches!(
                method,
                BuiltinMethod::StandardIo(super::standard_io::Method::ReadLine)
            )
        {
            let target = linker.request(Task::MonitorBody(requested.clone()));
            let lock_class = linker.classes.load_builtin(Builtin::DecodedInput);
            let lock = vec![W::Call(linker.class_mirror(lock_class).1)];
            let body = super::monitor::wrap(&signature, target, lock, false, linker);
            return Ok(Definition::Method(signature, body));
        }
        if wrap
            && (access & SYNCHRONIZED != 0
                || backing.is_some()
                || matches!(&method, BuiltinMethod::Print(method) if method.locking()))
        {
            let body = synchronized(linker, requested, class, &signature, access, backing, false);
            return Ok(Definition::Method(signature, body));
        }
        match method {
            BuiltinMethod::Abstract => code.push(W::Unreachable),
            BuiltinMethod::RequireNonNull => {
                code.push(W::LocalGet(0));
                exceptions::check_nonnull(
                    &mut code,
                    0,
                    linker.exception(Builtin::NullPointerException),
                );
            }
            BuiltinMethod::Constructor
            | BuiltinMethod::ProtectedConstructor
            | BuiltinMethod::ObjectFinalize => {}
            BuiltinMethod::EnumConstructor => {
                for field in 0..2 {
                    code.extend([
                        W::LocalGet(0),
                        W::RefCastNonNull(HeapType::Concrete(class)),
                        W::LocalGet(field + 1),
                        W::StructSet {
                            struct_type_index: class,
                            field_index: field,
                        },
                    ]);
                }
            }
            BuiltinMethod::EnumName | BuiltinMethod::EnumToString | BuiltinMethod::EnumOrdinal => {
                let field = u32::from(matches!(method, BuiltinMethod::EnumOrdinal));
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(class)),
                    W::StructGet {
                        struct_type_index: class,
                        field_index: field,
                    },
                ]);
                if field == 0 {
                    code.push(W::RefCastNullable(HeapType::Concrete(
                        linker.runtime_string(),
                    )));
                }
            }
            BuiltinMethod::EnumCompare(_) => {
                let null = linker.exception(Builtin::NullPointerException);
                let incompatible = linker.exception(Builtin::ClassCastException);
                return Ok(Definition::EnumCompare(
                    signature,
                    code,
                    class,
                    null,
                    incompatible,
                ));
            }
            BuiltinMethod::EnumValueOf
            | BuiltinMethod::EnumConstants
            | BuiltinMethod::EnumClass => {
                let lookup = enums::Lookup::new(linker);
                let lookup = linker.enum_lookup.get_or_insert(lookup);
                let query = match method {
                    BuiltinMethod::EnumClass => {
                        lookup.declaring.get_or_insert_default();
                        enums::Query::DeclaringClass
                    }
                    BuiltinMethod::EnumConstants => enums::Query::Constants,
                    _ => enums::Query::ValueOf,
                };
                lookup.inspect_constants |= !matches!(query, enums::Query::DeclaringClass);
                return Ok(Definition::EnumLookup(signature, query));
            }
            BuiltinMethod::Language(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Throwable(method) => {
                return Ok(Definition::Method(signature, method.emit(linker, code)?));
            }
            BuiltinMethod::Equals => {
                code.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq]);
            }
            BuiltinMethod::ObjectHash | BuiltinMethod::IdentityHash => {
                let counter = if let Some(counter) = linker.identity_counter {
                    counter
                } else {
                    let counter = linker.global(Value::Int);
                    linker.identity_counter = Some(counter);
                    counter
                };
                return Ok(Definition::Method(
                    signature,
                    super::identity::hash(counter, code),
                ));
            }
            BuiltinMethod::ObjectClass => {
                linker.object_class = true;
                return Ok(Definition::ObjectClass(signature, code));
            }
            BuiltinMethod::ObjectClone => {
                let class = super::documents::virtual_call(
                    Builtin::Object,
                    "getClass",
                    "()Ljava/lang/Class;",
                    linker,
                )?;
                let name = super::documents::virtual_call(
                    Builtin::Class,
                    "getName",
                    "()Ljava/lang/String;",
                    linker,
                )?;
                let mut failure = vec![
                    W::LocalGet(0),
                    W::Call(class),
                    W::Call(name),
                    W::LocalSet(1),
                ];
                failure.extend(exceptions::new_throwable(
                    linker.exception(Builtin::CloneNotSupportedException),
                    W::RefNull(NULL_REF),
                    W::LocalGet(1),
                    true,
                ));
                failure.push(W::Throw(TAG));
                return Ok(Definition::ObjectClone {
                    signature,
                    code,
                    cloneable: linker.classes.load_builtin(Builtin::Cloneable),
                    array_clone: linker.array_helper(ArrayHelper::Clone),
                    failure,
                });
            }
            BuiltinMethod::ObjectToString => {
                use super::documents::virtual_call;
                let get_class =
                    virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
                let get_name =
                    virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
                let hash = virtual_call(Builtin::Object, "hashCode", "()I", linker)?;
                let hex = MethodRef {
                    class: Primitive::Int.wrapper().into(),
                    name: "toHexString".into(),
                    descriptor: "(I)Ljava/lang/String;".into(),
                };
                let hex = linker.call(class, &hex, false)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(get_class),
                    W::Call(get_name),
                    W::Call(super::concat::word("@", linker)),
                    W::LocalGet(0),
                    W::Call(hash),
                    W::Call(hex),
                    W::Call(linker.concatenate_strings(3)),
                ]);
            }
            BuiltinMethod::ReflectArray(method) => {
                return Ok(Definition::Method(signature, method.emit(linker, code)?));
            }
            BuiltinMethod::Boxing(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::MethodText {
                generic,
                constructor,
            } => {
                return Ok(Definition::Method(
                    signature,
                    reflection::method_text::emit(generic, constructor, linker, code)?,
                ));
            }
            BuiltinMethod::MethodDefault => {
                return Ok(Definition::Method(
                    signature,
                    reflection::method_text::default_body(linker, code)?,
                ));
            }
            BuiltinMethod::Reflection(operation) => {
                if let Operation::Generic(query) = operation {
                    query.emit(class, linker, &mut code)?;
                    code.push(W::End);
                    return Ok(Definition::Method(signature, Body::new([], code)));
                }
                if let Operation::Declaration(method, source) = operation {
                    let locals = method.emit(source, class, linker, &mut code)?;
                    code.push(W::End);
                    return Ok(Definition::Method(signature, Body::new(locals, code)));
                }
                if let Operation::Parameter(method) = operation {
                    let locals = method.emit(class, linker, &mut code)?;
                    code.push(W::End);
                    return Ok(Definition::Method(signature, Body::new(locals, code)));
                }
                if matches!(operation, Operation::MemberAccessFlags(None)) {
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::UnsupportedOperationException),
                    ));
                    code.push(W::End);
                    return Ok(Definition::Method(signature, Body::new([], code)));
                }
                if matches!(operation, Operation::MemberAccessFlags(Some(_)))
                    && linker.reflection.member_flags.is_none()
                {
                    linker.reflection.member_flags = Some(reflection::member::Flags::new(linker)?);
                }
                ensure!(
                    !matches!(operation, Operation::Call(_)),
                    "reflection invocation needs a linked caller"
                );
                linker.enable_reflection()?;
                if reflection::class_lookup::Query::for_operation(operation).is_some()
                    || reflection::metadata::Column::for_operation(operation).is_some()
                {
                    linker.classes.load("[I")?;
                }
                if reflection::class_lookup::Query::for_operation(operation).is_some() {
                    linker.classes.load("[C")?;
                }
                if !scoped_lookup
                    && let Operation::Lookup { kind, .. } | Operation::Enumerate { kind, .. } =
                        operation
                {
                    linker.reflection.query(kind, None, None);
                }
                if matches!(operation, Operation::PermittedSubclasses) {
                    linker.reflection.enable_permitted_subclasses();
                }
                if matches!(operation, Operation::RecordComponents) {
                    let records = reflection::Records::new(linker)?;
                    linker.reflection.enable_records(records);
                }
                if matches!(operation, Operation::Parameters)
                    && linker.reflection.parameters.is_none()
                {
                    linker.reflection.parameters =
                        Some(reflection::parameters::Parameters::new(linker)?);
                }
                if matches!(operation, Operation::ParameterAnnotations)
                    && linker.reflection.parameter_annotations.is_none()
                {
                    linker.reflection.parameter_annotations =
                        Some(reflection::parameter_annotations::ParameterAnnotations::new(linker)?);
                }
                if matches!(
                    operation,
                    Operation::Lookup { .. } | Operation::Enumerate { .. }
                ) {
                    linker.request(Task::VerifyReflectClass);
                }
                if matches!(
                    operation,
                    Operation::Lookup {
                        kind: MemberKind::Constructor | MemberKind::Method,
                        ..
                    }
                ) {
                    linker.reflect_missing_executable();
                }
                return Ok(Definition::Reflection(signature, operation, code));
            }
            BuiltinMethod::ObjectMonitor(method) => {
                return Ok(Definition::Method(signature, method.emit(linker, code)?));
            }
            BuiltinMethod::Thread(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::ThreadGroup(method) => {
                let locals = method.emit(class, linker, &mut code)?;
                code.push(W::End);
                return Ok(Definition::Method(signature, Body::new(locals, code)));
            }
            BuiltinMethod::ThreadBuilder(method) => {
                let locals = method.emit(class, linker, &mut code)?;
                code.push(W::End);
                return Ok(Definition::Method(signature, Body::new(locals, code)));
            }
            BuiltinMethod::Proxy(method) => {
                if method == proxy::Method::Constructor {
                    return Ok(Definition::Method(
                        signature,
                        proxy::constructor(class, linker, code),
                    ));
                }
                if matches!(method, proxy::Method::New | proxy::Method::Class) {
                    linker.proxies.needed = true;
                }
                let layout = proxy::Layout::new(linker)?;
                return Ok(Definition::Proxy(signature, method, layout, code));
            }
            BuiltinMethod::ThreadLocal(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Loader(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Url(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::FormUrl(method) => {
                return Ok(Definition::Method(signature, method.emit(linker, code)?));
            }
            BuiltinMethod::Stream(builtin, method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(builtin, class, linker, code)?,
                ));
            }
            BuiltinMethod::FilterInput(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::FilteredOutput(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::DataInput(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::DataOutput(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::ObjectInput(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::ObjectOutput(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Serialization(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Process(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::ObjectBlockInput(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::ObjectBlockOutput(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::SequenceInput(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::PushbackInput(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::OutputStream(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Nio(owner, method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(owner, linker, code)?,
                ));
            }
            BuiltinMethod::BufferedInput(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::StandardIo(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::DecodedInputRead => {
                let locals = resource::decoded_input::read(class, linker, &mut code)?;
                code.push(W::End);
                return Ok(Definition::Method(signature, Body::new(locals, code)));
            }
            BuiltinMethod::SetStandardOutput(error) => {
                let field = linker.system_stream_slot(class, usize::from(error));
                code.extend([
                    W::Call(linker.initialize(class)),
                    W::LocalGet(0),
                    W::GlobalSet(field.index),
                ]);
            }
            BuiltinMethod::SetStandardInput => {
                linker.standard_input()?.replace(&mut code);
            }
            BuiltinMethod::File(method) => {
                return Ok(Definition::Method(signature, method.emit(linker, code)?));
            }
            BuiltinMethod::NioPath(method) => {
                return Ok(Definition::Method(signature, method.emit(linker, code)?));
            }
            BuiltinMethod::CommandLine(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::IoException(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::LoggingLevel(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Logging(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::SystemLogging(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Reference(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::SecurityDomain(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Text(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::StackTraceElement(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::String(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::FormatErrorField(field) => {
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(class)),
                    W::StructGet {
                        struct_type_index: class,
                        field_index: field,
                    },
                    W::End,
                ]);
                return Ok(Definition::Method(signature, Body::new([], code)));
            }
            BuiltinMethod::StringBuilder(method) | BuiltinMethod::StringBuffer(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::StringJoiner(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Calendar(_, method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::LegacyTimeZone(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::ClassFileApi(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Date(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::LocalDate(kind, method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(kind, class, linker, code)?,
                ));
            }
            BuiltinMethod::LocalTime(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::LocalDateTime(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Chrono(kind, method) => {
                return Ok(Definition::Method(
                    signature,
                    super::chrono::emit(kind, method, linker)?,
                ));
            }
            BuiltinMethod::LocalChrono(kind, method) => {
                return Ok(Definition::Method(
                    signature,
                    super::chrono::local::emit(kind, method, linker)?,
                ));
            }
            BuiltinMethod::TemporalAdjuster(kind, method) => {
                return Ok(Definition::Method(
                    signature,
                    super::chrono::adjusters::emit(kind, method, linker)?,
                ));
            }
            BuiltinMethod::WeekFields(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::ComputedWeekField(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::IsoDateUnit(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::ZonedDateTime(kind, method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(kind, class, linker, code)?,
                ));
            }
            BuiltinMethod::Instant(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Period(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::TemporalQueryDefault => {
                super::temporal::default_query(linker, &mut code)?
            }
            BuiltinMethod::DateTimeParse(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Http(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Concurrent(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Collections(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Streams(method) => {
                return Ok(Definition::Method(signature, method.emit(linker, code)?));
            }
            BuiltinMethod::Base64(owner, method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, owner, linker, code)?,
                ));
            }
            BuiltinMethod::Naming(owner, method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(owner, class, linker, code)?,
                ));
            }
            BuiltinMethod::Beans(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Sql(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Desktop(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::ZipReader(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Compiler(owner, method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(owner, linker, code)?,
                ));
            }
            BuiltinMethod::Annotation(owner, method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(owner, linker, code)?,
                ));
            }
            BuiltinMethod::Generic(owner, method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(owner, class, linker, code)?,
                ));
            }
            BuiltinMethod::FunctionIdentity => {
                return Ok(Definition::Method(
                    signature,
                    lambda::identity(class, linker),
                ));
            }
            BuiltinMethod::FunctionChain(compose) => {
                return Ok(Definition::Method(
                    signature,
                    streams::function_chain(compose, linker, code),
                ));
            }
            BuiltinMethod::Services(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Servlet(method) => {
                let body = method.emit(class, requested, &signature, linker, code)?;
                return Ok(Definition::Method(signature, body));
            }
            BuiltinMethod::Crypto(owner, method) => {
                let body = method.emit(class, owner, linker, code)?;
                return Ok(Definition::Method(signature, body));
            }
            BuiltinMethod::Document(owner, method) => {
                let body = method.emit(class, owner, linker, code)?;
                return Ok(Definition::Method(signature, body));
            }
            BuiltinMethod::Writer(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, &requested.descriptor, linker, code)?,
                ));
            }
            BuiltinMethod::Formatter(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Print(method) => {
                return Ok(Definition::Method(
                    signature,
                    method.emit(class, linker, code)?,
                ));
            }
            BuiltinMethod::Clock(monotonic) => code.extend([
                W::I32Const(i32::from(monotonic)),
                W::Call(linker.import(Import::SystemTime)),
            ]),
            BuiltinMethod::Exit => {
                code.extend([W::LocalGet(0), W::Call(linker.guest_exit()), W::Unreachable])
            }
        }
        code.push(W::End);
        return Ok(Definition::Method(signature, Body::new([], code)));
    }
    let file = linker
        .classes
        .file(class)
        .context("method requires the Java standard library runtime")?;
    let method = file
        .methods
        .iter()
        .find(|method| method.name == requested.name && method.descriptor == requested.descriptor)
        .with_context(|| format!("missing method {}", context()))?;
    let mut signature = linker.signature(&method.descriptor).with_context(context)?;
    let constructor = requested.name == CONSTRUCTOR;
    if method.access & STATIC == 0 {
        ensure!(
            signature
                .params
                .iter()
                .map(|param| param.slots())
                .sum::<usize>()
                < 255,
            "too many JVM method parameter slots for an instance method"
        );
        let receiver = if constructor {
            Value::Uninitialized {
                class,
                allocation: None,
            }
        } else {
            Value::Ref(class)
        };
        signature.params.insert(0, receiver);
    }
    ensure!(
        !constructor || method.access & STATIC == 0 && signature.result.is_none(),
        "invalid constructor"
    );
    linker.check_catch_dependencies(class);
    if let Some(&failure) = linker.verification_failures.get(&class) {
        return Ok(Definition::Method(signature, failure.body()));
    }
    let is_static = method.access & STATIC != 0;
    let is_synchronized = method.access & SYNCHRONIZED != 0;
    // A static synchronized method initializes its declaring class before
    // acquiring the visible Class monitor. Its inner body is entered locked.
    let initializer =
        (is_static && requested.name != CLASS_INITIALIZER && (wrap || !is_synchronized))
            .then(|| linker.initialize(class));
    if wrap && is_synchronized {
        let mut body = synchronized(
            linker,
            requested,
            class,
            &signature,
            method.access,
            None,
            true,
        );
        body.prepend(initializer.map(W::Call));
        return Ok(Definition::Method(signature, body));
    }
    if method.access & NATIVE != 0 {
        let body = unresolved_native(linker, requested, &file, method.access, initializer)?;
        return Ok(Definition::Method(signature, body));
    }
    let code = method
        .code
        .as_ref()
        .with_context(|| format!("{} has no bytecode", context()))?;
    let body = match lower::compile(
        &file,
        class,
        code,
        &signature,
        requested,
        linker,
        if is_static {
            lower::MethodEntry::Static(initializer)
        } else {
            lower::MethodEntry::Instance
        },
    ) {
        Ok(body) => body,
        Err(error) => {
            let Some(failure) = error.downcast_ref::<lower::MissingVerificationClass>() else {
                return Err(error).with_context(context);
            };
            linker.verification_failure(class, &failure.0).body()
        }
    };
    Ok(Definition::Method(signature, body))
}

fn unresolved_native<R: Read + Seek>(
    linker: &mut Linker<R>,
    method: &MethodRef,
    file: &crate::java::classfile::ClassFile,
    access: u16,
    initializer: Option<u32>,
) -> Result<Body> {
    let class = file.name.replace('/', ".");
    let name = &method.name;
    let text = if linker.classes.target_release() == 8 {
        format!("{class}.{name}{}", method.descriptor)
    } else {
        let (mut params, mut result) = method
            .descriptor
            .strip_prefix('(')
            .and_then(|descriptor| descriptor.split_once(')'))
            .context("invalid native method descriptor")?;
        let mut types = Vec::new();
        while !params.is_empty() {
            types.push(native_type_name(&mut params)?);
        }
        let result = native_type_name(&mut result)?;
        format!("'{result} {class}.{name}({})'", types.join(", "))
    };
    let mut code = Vec::new();
    code.extend(initializer.map(W::Call));
    if access & STATIC == 0 {
        super::documents::nonnull(0, linker, &mut code);
    }
    let entry = code.len();
    exceptions::throw_new_with_message(
        linker.exception(Builtin::UnsatisfiedLinkError),
        W::Call(concat::word(&text, linker)),
        &mut code,
    );
    code.push(W::End);
    let mut body = Body::new([], code);
    body.trace = Some(archive_runtime::stack_trace::Frame {
        class,
        method: name.clone(),
        file: file.source_file.clone(),
        hidden_at_capture: false,
        entry,
        lines: vec![(entry, -2)],
    });
    Ok(body)
}

fn native_type_name(remaining: &mut &str) -> Result<String> {
    if let Some(rest) = remaining.strip_prefix('V') {
        *remaining = rest;
        return Ok("void".into());
    }
    let descriptor = *remaining;
    super::read_value(remaining, &mut |_| Ok(OBJECT))?;
    let descriptor = &descriptor[..descriptor.len() - remaining.len()];
    let component = descriptor.trim_start_matches('[');
    let dimensions = descriptor.len() - component.len();
    let mut name = if let Some(reference) = component.strip_prefix('L') {
        reference.trim_end_matches(';').replace('/', ".")
    } else {
        Primitive::of(component.as_bytes()[0])
            .context("invalid native method type")?
            .name()
            .to_owned()
    };
    for _ in 0..dimensions {
        name.push_str("[]");
    }
    Ok(name)
}

fn synchronized<R: Read + Seek>(
    linker: &mut Linker<R>,
    method: &MethodRef,
    class: u32,
    signature: &Signature,
    access: u16,
    backing: Option<u32>,
    tracked: bool,
) -> Body {
    let lock = if let Some(field) = backing {
        let mut code = vec![W::LocalGet(0)];
        exceptions::check_nonnull(
            &mut code,
            0,
            linker.exception(Builtin::NullPointerException),
        );
        code.extend([
            W::RefCastNonNull(HeapType::Concrete(class)),
            W::StructGet {
                struct_type_index: class,
                field_index: field,
            },
        ]);
        code
    } else if access & STATIC == 0 {
        vec![W::LocalGet(0)]
    } else {
        vec![W::Call(linker.class_mirror(class).1)]
    };
    let target = linker.request(Task::MonitorBody(method.clone()));
    super::monitor::wrap(signature, target, lock, tracked, linker)
}

fn check_static_final_field(class: &str, name: &str, is_static: bool, write: bool) -> Result<()> {
    ensure!(
        is_static,
        LinkageFailure::new(
            Builtin::IncompatibleClassChangeError,
            format_args!("{class}.{name} is a static field")
        )
    );
    ensure!(
        !write,
        LinkageFailure::new(
            Builtin::IllegalAccessError,
            format_args!("{class}.{name} is a final field")
        )
    );
    Ok(())
}

pub(super) fn narrow(descriptor: &str) -> impl Iterator<Item = W<'static>> {
    let instructions: &[_] = match descriptor {
        "Z" => &[W::I32Const(1), W::I32And],
        "B" => &[W::I32Extend8S],
        "C" => &[W::I32Const(0xffff), W::I32And],
        "S" => &[W::I32Extend16S],
        _ => &[],
    };
    instructions.iter().cloned()
}

pub(super) const NULL_REF: HeapType = HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::Eq,
};
