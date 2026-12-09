//! OpenJDK Unsafe bindings that use the runtime's logical address space.

use wasm_encoder::{
    ComponentBuilder, ComponentExportKind, ComponentTypeRef, ExportKind, InstanceType,
    PrimitiveValType, ValType,
};

pub(in crate::wasm) const MODULE: &str = "javawc:runtime/native-memory";
pub(in crate::wasm) const MAPPED_MODULE: &str = "javawc:runtime/mapped-memory";
pub(in crate::wasm) const METRICS_MODULE: &str = "javawc:runtime/system-metrics";
pub(in crate::wasm) const PERF_MODULE: &str = "javawc:runtime/perf-data";
pub(in crate::wasm) const CGROUP_MODULE: &str = "javawc:runtime/container-metrics";
const INTERFACE: &str = "javawc:runtime/native-memory@0.1.0";
const MAPPED_INTERFACE: &str = "javawc:runtime/mapped-memory@0.1.0";
const METRICS_INTERFACE: &str = "javawc:runtime/system-metrics@0.1.0";
const PERF_INTERFACE: &str = "javawc:runtime/perf-data@0.1.0";
const CGROUP_INTERFACE: &str = "javawc:runtime/container-metrics@0.1.0";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm) enum Host {
    Allocate,
    Reallocate,
    Release,
    Read,
    Write,
    Fill,
    Copy,
    IsLoaded,
    Load,
    Unload,
    Force,
    Unmap,
    GetLoadAverage,
    ProcessIdentity,
    PerfAttach,
    PerfTicks,
    PerfCreateLong,
    PerfCreateBytes,
    ContainerQuery,
}

impl Host {
    pub const ALL: [Self; 19] = [
        Self::Allocate,
        Self::Reallocate,
        Self::Release,
        Self::Read,
        Self::Write,
        Self::Fill,
        Self::Copy,
        Self::IsLoaded,
        Self::Load,
        Self::Unload,
        Self::Force,
        Self::Unmap,
        Self::GetLoadAverage,
        Self::ProcessIdentity,
        Self::PerfAttach,
        Self::PerfTicks,
        Self::PerfCreateLong,
        Self::PerfCreateBytes,
        Self::ContainerQuery,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Allocate => "allocate",
            Self::Reallocate => "reallocate",
            Self::Release => "release",
            Self::Read => "read",
            Self::Write => "write",
            Self::Fill => "fill",
            Self::Copy => "copy",
            Self::IsLoaded => "is-loaded",
            Self::Load => "load",
            Self::Unload => "unload",
            Self::Force => "force",
            Self::Unmap => "unmap",
            Self::GetLoadAverage => "get-load-average",
            Self::ProcessIdentity => "process-identity",
            Self::PerfAttach => "attach",
            Self::PerfTicks => "ticks",
            Self::PerfCreateLong => "create-long",
            Self::PerfCreateBytes => "create-bytes",
            Self::ContainerQuery => "query",
        }
    }

    fn parameters(self) -> &'static [(&'static str, ValType)] {
        use ValType::{I32, I64};
        match self {
            Self::Allocate => &[("size", I64)],
            Self::Reallocate => &[("address", I64), ("size", I64)],
            Self::Release => &[("address", I64)],
            Self::Read => &[("address", I64), ("width", I32)],
            Self::Write => &[("address", I64), ("width", I32), ("bits", I64)],
            Self::Fill => &[("address", I64), ("size", I64), ("value", I32)],
            Self::Copy => &[
                ("source", I64),
                ("target", I64),
                ("size", I64),
                ("width", I32),
            ],
            Self::IsLoaded | Self::Load | Self::Unload | Self::Force | Self::Unmap => {
                &[("address", I64), ("length", I64)]
            }
            Self::GetLoadAverage => &[("address", I64), ("count", I32)],
            Self::ProcessIdentity => &[("kind", I32)],
            Self::PerfAttach | Self::PerfTicks => &[],
            Self::ContainerQuery => &[("kind", I32)],
            Self::PerfCreateLong => &[
                ("address", I64),
                ("name-bytes", I64),
                ("utf16", I32),
                ("variability", I32),
                ("units", I32),
                ("value", I64),
            ],
            Self::PerfCreateBytes => &[
                ("address", I64),
                ("name-bytes", I64),
                ("utf16", I32),
                ("variability", I32),
                ("units", I32),
                ("length", I32),
                ("capacity", I32),
            ],
        }
    }

    fn result(self) -> Option<ValType> {
        match self {
            Self::Allocate
            | Self::Reallocate
            | Self::Read
            | Self::ProcessIdentity
            | Self::PerfAttach
            | Self::PerfTicks
            | Self::PerfCreateLong
            | Self::PerfCreateBytes
            | Self::ContainerQuery => Some(ValType::I64),
            Self::IsLoaded
            | Self::Load
            | Self::Unload
            | Self::Force
            | Self::Unmap
            | Self::GetLoadAverage => Some(ValType::I32),
            _ => None,
        }
    }

    pub(in crate::wasm) fn module(self) -> &'static str {
        match self {
            Self::IsLoaded | Self::Load | Self::Unload | Self::Force | Self::Unmap => MAPPED_MODULE,
            Self::GetLoadAverage | Self::ProcessIdentity => METRICS_MODULE,
            Self::ContainerQuery => CGROUP_MODULE,
            Self::PerfAttach | Self::PerfTicks | Self::PerfCreateLong | Self::PerfCreateBytes => {
                PERF_MODULE
            }
            _ => MODULE,
        }
    }
}

pub(in crate::wasm) fn component_instance(builder: &mut ComponentBuilder, module: &str) -> u32 {
    let scalar = |ty| match ty {
        ValType::I32 => PrimitiveValType::S32,
        ValType::I64 => PrimitiveValType::S64,
        _ => unreachable!(),
    };
    let hosts = || Host::ALL.into_iter().filter(|host| host.module() == module);
    let mut instance = InstanceType::new();
    for (index, host) in hosts().enumerate() {
        instance
            .ty()
            .function()
            .params(
                host.parameters()
                    .iter()
                    .map(|&(name, ty)| (name, scalar(ty))),
            )
            .result(host.result().map(|ty| scalar(ty).into()));
        instance.export(host.name(), ComponentTypeRef::Func(index as u32));
    }
    let ty = builder.type_instance(None, &instance);
    let interface = match module {
        MAPPED_MODULE => MAPPED_INTERFACE,
        METRICS_MODULE => METRICS_INTERFACE,
        PERF_MODULE => PERF_INTERFACE,
        CGROUP_MODULE => CGROUP_INTERFACE,
        _ => INTERFACE,
    };
    let instance = builder.import(interface, ComponentTypeRef::Instance(ty));
    let exports: Vec<_> = hosts()
        .map(|host| {
            let function = builder.alias_export(instance, host.name(), ComponentExportKind::Func);
            (
                host.name(),
                ExportKind::Func,
                builder.lower_func(None, function, []),
            )
        })
        .collect();
    builder.core_instantiate_exports(None, exports)
}
