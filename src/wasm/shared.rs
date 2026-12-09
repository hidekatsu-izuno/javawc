//! Links separate Java artifacts through Component Model core-module exports.
//!
//! A common GC heap keeps Java references live across calls inside the linked
//! component. Only the outer public interface uses the scalar canonical ABI.

use std::collections::{BTreeSet, HashMap, HashSet};

use wasm_encoder::{
    ComponentBuilder, ComponentExportKind, ExportKind, ModuleArg, PrimitiveValType,
};
use wasmparser::{BinaryReader, Parser, Payload, TypeRef};

use super::component::{encode_signature, normalized, validate};
use super::jdk_internal::native_memory;
use super::{
    CompileError, Result, checksum, console, environment, file_descriptor, heap, http::filesystem,
    launch, network, process, time,
};

const METADATA: &str = "javawc.shared-core.v1";
const LAUNCH_METADATA: &str = "javawc.launch.v1";
const MODULE: &str = "javawc-module";

/// Checks whether an artifact carries a Java shared-core link interface.
pub fn is_shared_component(bytes: &[u8]) -> bool {
    find_core_and_metadata(bytes).is_ok_and(|artifact| artifact.is_some())
}

/// Links shared Java component artifacts while preserving WasmGC references.
///
/// Dependencies must precede their consumers. The resulting component exports
/// the application's scalar entry points and Java launch commands.
pub fn link_shared_components(app: &[u8], dependencies: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    let mut component = ComponentBuilder::default();
    let mut instances = HashMap::new();
    let mut hosts = HostBindings::default();
    for &(name, bytes) in dependencies {
        if name.is_empty() || instances.contains_key(name) {
            return Err(CompileError::Input(format!(
                "duplicate or empty shared component name {name:?}"
            )));
        }
        let artifact = load(bytes)?;
        let instance = instantiate(&mut component, bytes, artifact.core, &instances, &mut hosts)?;
        instances.insert(name, instance);
    }

    let artifact = load(app)?;
    let instance = instantiate(&mut component, app, artifact.core, &instances, &mut hosts)?;
    let entries = read_entries(artifact.metadata)?;
    let launches = artifact
        .launches
        .map(read_launches)
        .transpose()?
        .unwrap_or_default();
    if entries.is_empty() && launches.entries.is_empty() {
        return Err(CompileError::Input(
            "the linked Java application has no public static scalar entry point or Java main method".into(),
        ));
    }
    let mut names = HashSet::new();
    for entry in entries {
        let name = normalized(&entry.name)?;
        if !names.insert(name.clone()) {
            return Err(CompileError::Input(format!(
                "duplicate component export {name}"
            )));
        }
        let core = component.core_alias_export(None, instance, &entry.name, ExportKind::Func);
        let (index, mut encoder) = component.type_function(None);
        let params = entry
            .params
            .into_iter()
            .map(AbiType::primitive)
            .collect::<Vec<_>>();
        encode_signature(&mut encoder, &params, entry.result.map(AbiType::primitive));
        let function = component.lift_func(None, core, index, []);
        component.export(name.as_str(), ComponentExportKind::Func, function, None);
    }
    launch::component::export(
        &mut component,
        instance,
        launches.entries.into_iter(),
        launches.default_entry,
        &mut names,
    )?;
    let operations = time::Operation::ALL
        .into_iter()
        .filter(|op| hosts.time[*op as usize].is_some());
    let app = time::link(validate(component.finish())?, operations)?;
    let app = console::link(app, hosts.console.is_some())?;
    let app = console::terminal::link(app, hosts.terminal.is_some())?;
    let app = environment::link(app, hosts.environment.is_some())?;
    let app = super::random::link(app, hosts.random.is_some())?;
    filesystem::link(
        app,
        file_descriptor::Host::ALL
            .into_iter()
            .filter(|host| hosts.file_descriptor[*host as usize].is_some())
            .map(file_descriptor::Host::name),
    )
}

struct HostBindings {
    time: [Option<u32>; time::Operation::ALL.len()],
    console: Option<[u32; console::Host::ALL.len()]>,
    terminal: Option<u32>,
    file_descriptor: [Option<u32>; file_descriptor::Host::ALL.len()],
    environment: Option<[u32; environment::Host::ALL.len()]>,
    random: Option<u32>,
    process_exit: Option<u32>,
    heap: [Option<u32>; 2],
    network: [Option<u32>; network::Interface::COUNT],
    native_memory: Option<u32>,
    mapped_memory: Option<u32>,
    system_metrics: Option<u32>,
    perf_data: Option<u32>,
    container_metrics: Option<u32>,
    timezone: Option<u32>,
    checksum: Option<checksum::ComponentBindings>,
    zip_stream: Option<super::zip_stream::ComponentBindings>,
    foreign_upcalls: Option<u32>,
    terminal_echo: Option<u32>,
    signals: Option<u32>,
}

impl Default for HostBindings {
    fn default() -> Self {
        Self {
            time: [None; time::Operation::ALL.len()],
            console: None,
            terminal: None,
            file_descriptor: [None; file_descriptor::Host::ALL.len()],
            environment: None,
            random: None,
            process_exit: None,
            heap: [None; 2],
            network: [None; network::Interface::COUNT],
            native_memory: None,
            mapped_memory: None,
            system_metrics: None,
            perf_data: None,
            container_metrics: None,
            timezone: None,
            checksum: None,
            zip_stream: None,
            foreign_upcalls: None,
            terminal_echo: None,
            signals: None,
        }
    }
}

fn instantiate(
    builder: &mut ComponentBuilder,
    artifact: &[u8],
    core: &[u8],
    instances: &HashMap<&str, u32>,
    hosts: &mut HostBindings,
) -> Result<u32> {
    let mut imports = BTreeSet::new();
    let mut time_imports = Vec::new();
    let mut file_imports = Vec::new();
    let mut with_memory_limits = false;
    let mut network_interface = network::Interface::default();
    let mut checksum_buffer = false;
    for event in Parser::new(0).parse_all(core) {
        if let Payload::ImportSection(section) = event.map_err(invalid)? {
            for item in section.into_imports() {
                let item = item.map_err(invalid)?;
                if item.module == checksum::MODULE
                    && matches!(item.ty, TypeRef::Memory(_))
                    && matches!(item.name, checksum::MEMORY | checksum::BUFFER)
                {
                    checksum_buffer = true;
                } else if item.module == super::zip_stream::MODULE
                    && matches!(item.ty, TypeRef::Memory(_))
                    && matches!(
                        item.name,
                        super::zip_stream::MEMORY | super::zip_stream::BUFFER
                    )
                {
                    // ZIP stream memories are supplied by the adapter.
                } else if !matches!(item.ty, TypeRef::Func(_)) {
                    return Err(CompileError::Input(
                        "shared Java components accept function imports only".into(),
                    ));
                }
                imports.insert(item.module);
                with_memory_limits |=
                    item.module == heap::MODULE && heap::needs_memory_limits(item.name);
                if item.module == network::MODULE
                    && let Some(interface) = network::Interface::for_import(item.name)
                {
                    network_interface = network_interface.max(interface);
                }
                if item.module == time::MODULE && !instances.contains_key(time::MODULE) {
                    let op = time::Operation::ALL
                        .into_iter()
                        .find(|op| op.core_name() == item.name)
                        .ok_or_else(|| {
                            CompileError::Input(format!("unknown WASI time binding {}", item.name))
                        })?;
                    if !time_imports.contains(&op) {
                        time_imports.push(op);
                    }
                }
                if item.module == file_descriptor::MODULE
                    && !instances.contains_key(file_descriptor::MODULE)
                {
                    let host = file_descriptor::Host::ALL
                        .into_iter()
                        .find(|host| host.name() == item.name)
                        .ok_or_else(|| {
                            CompileError::Input(format!(
                                "unknown WASI file descriptor binding {}",
                                item.name
                            ))
                        })?;
                    if !file_imports.contains(&host) {
                        file_imports.push(host);
                    }
                }
            }
        }
    }
    let mut args = Vec::with_capacity(imports.len());
    for name in imports {
        if name == super::signals::MODULE && !instances.contains_key(name) {
            let instance = *hosts
                .signals
                .get_or_insert_with(|| super::signals::component_instance(builder));
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == console::terminal::echo::MODULE && !instances.contains_key(name) {
            let instance = *hosts
                .terminal_echo
                .get_or_insert_with(|| console::terminal::echo::component_instance(builder));
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == super::foreign_upcalls::MODULE && !instances.contains_key(name) {
            let instance = *hosts
                .foreign_upcalls
                .get_or_insert_with(|| super::foreign_upcalls::component_instance(builder));
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == super::zip_stream::MODULE && !instances.contains_key(name) {
            let functions = hosts
                .zip_stream
                .get_or_insert_with(|| super::zip_stream::component_import(builder));
            let instance = super::zip_stream::component_instance(builder, functions);
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == checksum::MODULE && !instances.contains_key(name) {
            let functions = hosts
                .checksum
                .get_or_insert_with(|| checksum::component_import(builder));
            let instance = checksum::component_instance(builder, functions, checksum_buffer);
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == super::timezone::MODULE && !instances.contains_key(name) {
            let instance = *hosts
                .timezone
                .get_or_insert_with(|| super::timezone::component_instance(builder));
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if matches!(
            name,
            native_memory::MODULE
                | native_memory::MAPPED_MODULE
                | native_memory::METRICS_MODULE
                | native_memory::PERF_MODULE
                | native_memory::CGROUP_MODULE
        ) && !instances.contains_key(name)
        {
            let slot = match name {
                native_memory::MODULE => &mut hosts.native_memory,
                native_memory::MAPPED_MODULE => &mut hosts.mapped_memory,
                native_memory::METRICS_MODULE => &mut hosts.system_metrics,
                native_memory::PERF_MODULE => &mut hosts.perf_data,
                _ => &mut hosts.container_metrics,
            };
            let instance =
                *slot.get_or_insert_with(|| native_memory::component_instance(builder, name));
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == network::MODULE && !instances.contains_key(name) {
            let instance = *hosts.network[network_interface as usize]
                .get_or_insert_with(|| network::component_instance(builder, network_interface));
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == heap::MODULE && !instances.contains_key(name) {
            let instance = *hosts.heap[usize::from(with_memory_limits)].get_or_insert_with(|| {
                let exports = heap::component_import(builder, with_memory_limits);
                builder.core_instantiate_exports(None, exports)
            });
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == process::MODULE && !instances.contains_key(name) {
            let function = *hosts
                .process_exit
                .get_or_insert_with(|| process::component_import(builder));
            let instance = builder
                .core_instantiate_exports(None, [(process::EXIT, ExportKind::Func, function)]);
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == time::MODULE && !instances.contains_key(name) {
            let exports: Vec<_> = time_imports
                .iter()
                .map(|&op| {
                    let function = *hosts.time[op as usize]
                        .get_or_insert_with(|| time::component_import(builder, op));
                    (op.core_name(), ExportKind::Func, function)
                })
                .collect();
            let instance = builder.core_instantiate_exports(None, exports);
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == console::MODULE && !instances.contains_key(name) {
            let functions = hosts.console.get_or_insert_with(|| {
                console::Host::ALL.map(|host| host.component_import(builder))
            });
            let exports = console::Host::ALL
                .into_iter()
                .zip(*functions)
                .map(|(host, function)| (host.name(), ExportKind::Func, function));
            let instance = builder.core_instantiate_exports(None, exports);
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == console::terminal::MODULE && !instances.contains_key(name) {
            let function = *hosts
                .terminal
                .get_or_insert_with(|| console::terminal::component_import(builder));
            let instance = builder.core_instantiate_exports(
                None,
                [(console::terminal::QUERY, ExportKind::Func, function)],
            );
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == environment::MODULE && !instances.contains_key(name) {
            let functions = hosts.environment.get_or_insert_with(|| {
                environment::Host::ALL.map(|host| host.component_import(builder))
            });
            let exports = environment::Host::ALL
                .into_iter()
                .zip(*functions)
                .map(|(host, function)| (host.name(), ExportKind::Func, function));
            let instance = builder.core_instantiate_exports(None, exports);
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == file_descriptor::MODULE && !instances.contains_key(name) {
            let exports = file_imports
                .iter()
                .map(|&host| {
                    let function = *hosts.file_descriptor[host as usize]
                        .get_or_insert_with(|| host.component_import(builder));
                    (host.name(), ExportKind::Func, function)
                })
                .collect::<Vec<_>>();
            let instance = builder.core_instantiate_exports(None, exports);
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        if name == super::random::MODULE && !instances.contains_key(name) {
            let instance = *hosts.random.get_or_insert_with(|| {
                let exports = super::random::component_exports(builder);
                builder.core_instantiate_exports(None, exports)
            });
            args.push((name, ModuleArg::Instance(instance)));
            continue;
        }
        let &instance = instances.get(name).ok_or_else(|| {
            CompileError::Input(format!(
                "unresolved shared core module {name}; provide it before its consumers"
            ))
        })?;
        args.push((name, ModuleArg::Instance(instance)));
    }

    let packed = builder.component_raw(None, artifact);
    let packed = builder.instantiate(None, packed, Vec::<(&str, ComponentExportKind, u32)>::new());
    let module = builder.alias_export(packed, MODULE, ComponentExportKind::Module);
    Ok(builder.core_instantiate(None, module, args))
}

struct Artifact<'a> {
    core: &'a [u8],
    metadata: &'a [u8],
    launches: Option<&'a [u8]>,
}

fn load(bytes: &[u8]) -> Result<Artifact<'_>> {
    find_core_and_metadata(bytes)?.ok_or_else(|| CompileError::Input(
        "expected a shared Java component; compile the application and its dependencies with --shared-component".into()
    ))
}

fn find_core_and_metadata(bytes: &[u8]) -> Result<Option<Artifact<'_>>> {
    if !wasmparser::Parser::is_component(bytes) {
        return Ok(None);
    }
    let mut depth = 0;
    let mut core = None;
    let mut metadata = None;
    let mut launches = None;
    let mut modules = 0;
    for event in Parser::new(0).parse_all(bytes) {
        match event.map_err(invalid)? {
            Payload::ModuleSection {
                unchecked_range, ..
            } => {
                if depth == 0 {
                    modules += 1;
                    core = usize::try_from(unchecked_range.start)
                        .ok()
                        .zip(usize::try_from(unchecked_range.end).ok())
                        .and_then(|(start, end)| bytes.get(start..end));
                }
                depth += 1;
            }
            Payload::ComponentSection { .. } => depth += 1,
            Payload::End(_) if depth > 0 => depth -= 1,
            Payload::CustomSection(section) if depth == 0 => {
                let (slot, error) = match section.name() {
                    METADATA => (&mut metadata, "duplicate shared Java component metadata"),
                    LAUNCH_METADATA => (&mut launches, "duplicate Java launch metadata"),
                    _ => continue,
                };
                if slot.replace(section.data()).is_some() {
                    return Err(CompileError::Input(error.into()));
                }
            }
            _ => {}
        }
    }
    match metadata {
        None => Ok(None),
        Some(metadata) => match core {
            Some(core) if modules == 1 => Ok(Some(Artifact {
                core,
                metadata,
                launches,
            })),
            _ => Err(CompileError::Input(
                "a shared Java component must contain one core module".into(),
            )),
        },
    }
}

#[derive(Default)]
struct LaunchEntries<'a> {
    entries: Vec<(&'a str, bool)>,
    default_entry: Option<usize>,
}

fn read_launches(metadata: &[u8]) -> Result<LaunchEntries<'_>> {
    let mut reader = BinaryReader::new(metadata, 0);
    let command = reader.read_var_u32().map_err(invalid)?;
    let count = reader.read_var_u32().map_err(invalid)?;
    if command > count {
        return Err(CompileError::Input(
            "invalid Java default launch entry".into(),
        ));
    }
    let default_entry = command.checked_sub(1).map(|index| index as usize);
    let mut launches = Vec::new();
    for _ in 0..count {
        let name = reader.read_string().map_err(invalid)?;
        let has_arguments = match reader.read_u8().map_err(invalid)? {
            0 => false,
            1 => true,
            _ => {
                return Err(CompileError::Input(
                    "invalid Java launch argument flag".into(),
                ));
            }
        };
        launches.push((name, has_arguments));
    }
    if !reader.eof() {
        return Err(CompileError::Input(
            "unexpected data in Java launch metadata".into(),
        ));
    }
    Ok(LaunchEntries {
        entries: launches,
        default_entry,
    })
}

struct Entry {
    name: String,
    params: Vec<AbiType>,
    result: Option<AbiType>,
}

fn read_entries(metadata: &[u8]) -> Result<Vec<Entry>> {
    let mut reader = BinaryReader::new(metadata, 0);
    let count = reader.read_var_u32().map_err(invalid)?;
    let mut entries = Vec::new();
    for _ in 0..count {
        let name = reader.read_string().map_err(invalid)?.into();
        let arity = reader.read_var_u32().map_err(invalid)?;
        let mut params = Vec::new();
        for _ in 0..arity {
            params.push(AbiType::read(reader.read_u8().map_err(invalid)?)?);
        }
        let result = match reader.read_u8().map_err(invalid)? {
            0 => None,
            byte => Some(AbiType::read(byte)?),
        };
        entries.push(Entry {
            name,
            params,
            result,
        });
    }
    if !reader.eof() {
        return Err(CompileError::Input(
            "unexpected data in shared Java component metadata".into(),
        ));
    }
    Ok(entries)
}

#[derive(Clone, Copy)]
#[repr(u8)]
enum AbiType {
    Boolean = 1,
    Int,
    Long,
    Float,
    Double,
    Char,
    Byte,
    Short,
}

impl AbiType {
    fn read(byte: u8) -> Result<Self> {
        Ok(match byte {
            1 => Self::Boolean,
            2 => Self::Int,
            3 => Self::Long,
            4 => Self::Float,
            5 => Self::Double,
            6 => Self::Char,
            7 => Self::Byte,
            8 => Self::Short,
            _ => {
                return Err(CompileError::Input(
                    "invalid shared Java component entry type".into(),
                ));
            }
        })
    }

    fn primitive(self) -> PrimitiveValType {
        match self {
            Self::Boolean => PrimitiveValType::Bool,
            Self::Byte => PrimitiveValType::S8,
            Self::Short => PrimitiveValType::S16,
            Self::Int => PrimitiveValType::S32,
            Self::Long => PrimitiveValType::S64,
            Self::Float => PrimitiveValType::F32,
            Self::Double => PrimitiveValType::F64,
            Self::Char => PrimitiveValType::U16,
        }
    }
}

fn invalid(error: wasmparser::BinaryReaderError) -> CompileError {
    CompileError::Input(format!("invalid shared Java component: {error}"))
}
