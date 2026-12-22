use std::{
    collections::HashMap,
    ffi::OsString,
    io::{self, Write},
    sync::LazyLock,
    time::{Duration, Instant},
};
use wasmtime_wasi::filesystem::Dir;

mod array_classes;
mod array_order;
mod array_wire;
pub(super) mod assertions;
mod base64;
mod big_decimal;
mod big_integer;
#[cfg(test)]
mod bytecode_tests;
mod break_iterator;
mod calendar;
mod chrono;
mod class_file;
mod class_name;
mod collator;
mod command_line;
mod compilation;
mod compiler;
mod crypto;
mod date_format;
mod decoder;
mod dynamic_classes;
mod symbol;
pub(super) use dynamic_classes::bind_module as bind_class_linkage;
pub(super) mod filesystem;
mod floating_parse;
mod form_url;
mod formatter;
mod floating;
pub(super) mod http;
mod instant;
mod integer_parse;
mod jar_manifest;
mod language;
pub(super) use language::guest_environment_name;
mod legacy_time_zone;
mod local_date;
pub(super) mod locale;
mod management;
mod message_format;
mod module_descriptor;
pub(super) mod object;
pub(super) mod process;
mod properties;
mod serial_filter;
mod credential_permission;
mod property_permission;
mod printdoc;
mod jndildap;
pub(super) mod ipp;
mod midi_file;
mod sampled;
mod jndiname;
mod socket_permission;
mod references;
mod regex;
mod release_data;

pub(in crate::runtime_cli::archive) type Handle = wasmtime::Rooted<wasmtime::ExternRef>;
pub(in crate::runtime_cli::archive) type Object = wasmtime::Rooted<wasmtime::StructRef>;
pub(in crate::runtime_cli::archive) type GuestRef = Option<wasmtime::Rooted<wasmtime::EqRef>>;

pub(in crate::runtime_cli::archive) fn host_ref_opt<'a, T: 'static, S>(
    caller: &'a wasmtime::Caller<'_, S>,
    handle: &Handle,
) -> wasmtime::Result<Option<&'a T>> {
    Ok(handle
        .data(caller)?
        .and_then(|data| data.downcast_ref::<T>()))
}

pub(in crate::runtime_cli::archive) fn host_ref<'a, T: 'static, S>(
    caller: &'a wasmtime::Caller<'_, S>,
    handle: &Handle,
    message: &'static str,
) -> wasmtime::Result<&'a T> {
    host_ref_opt(caller, handle)?.context(message)
}
pub(super) mod request_context;
pub(super) mod servlet_cookie;
mod sql_date_time;
pub(super) mod stack_trace;
pub(super) mod stages;
mod stdin;
mod stream_tokenizer;
mod string_case;
mod string_intern;
mod string_replace;
mod string_text;
mod string_tokenizer;
mod kerberos;
mod catalog;
mod sasl;
#[cfg(feature = "compiler")]
mod script;
mod structured;
mod awt_layout;
mod fonts;
mod image_io;
mod rmi;
mod uri;
mod url;
mod uuid;
mod zip_input;
mod zoned_date_time;

pub(super) use compilation::compile_module;
pub(super) use date_format::{servlet_http_date, servlet_parse_http_date};
pub(super) use management::memory::report_gc;
pub(super) use structured::Encoding as TextEncoding;
pub(super) use structured::char_range;
type WasiAccess<T> = Option<fn(&mut T) -> &mut wasmtime_wasi::p1::WasiP1Ctx>;

use javawc::wasm::archive_runtime::{self as abi, Import};
use wasmtime::{
    ArrayRef, Caller, Func, Global, GlobalType, Linker, Result, Rooted, StorageType,
    StoreContextMut, StructRef, Val, bail, ensure, error::Context,
};
use wasmtime_wasi::I32Exit;

#[derive(Default)]
pub(super) struct Runtime {
    #[cfg(feature = "compiler")]
    pub(super) display: Option<std::sync::Arc<super::browser::Display>>,
    manual_requests: request_context::ManualRequests,
    regex_tables: regex::dfa::Tables,
    aot_cache: Option<super::aot_cache::Cache>,
    arguments: Vec<Vec<u16>>,
    assertions: assertions::Launch,
    properties: HashMap<String, String>,
    exception_details: Option<ExceptionDetails>,
    bundle_encoding: std::sync::OnceLock<Option<String>>,
    legacy_range_suffixes: HashMap<&'static str, String>,
    property_overrides: HashMap<Vec<u16>, Option<Vec<u16>>>,
    system_properties: Option<wasmtime::OwnedRooted<wasmtime::EqRef>>,
    startup_serial_filter: Option<String>,
    startup_charset: Option<structured::Encoding>,
    encodings_initialized: bool,
    defer_default_charset: bool,
    startup_line_separator: Option<String>,
    legacy_temporary_directory: Option<Vec<u16>>,
    legacy_file_temporary_directory: Option<Vec<u16>>,
    environment: HashMap<String, String>,
    pub(super) processes: process::Capabilities,
    process_children: Vec<std::sync::Weak<process::HostProcess>>,
    legacy_time_zone_default: Option<legacy_time_zone::Shared>,
    date_century_start: i32,
    pub mounts: Vec<(String, Dir)>,
    channel_locks: filesystem::ChannelLocks,
    watch_event_limit: std::sync::OnceLock<usize>,
    #[cfg(any(unix, windows))]
    configuration_base: Option<std::path::PathBuf>,
    net_properties: std::sync::OnceLock<HashMap<String, String>>,
    security_settings: std::sync::OnceLock<language::security::Settings>,
    jaxp_access: Option<language::jaxp::Defaults>,
    url_mime_types: std::sync::OnceLock<Option<Box<HashMap<String, String>>>>,
    user_mime_types: std::sync::OnceLock<HashMap<String, String>>,
    preferences: filesystem::PreferencesStore,
    keytab_config: std::sync::OnceLock<kerberos::KeyTabConfig>,
    delete_on_exit: filesystem::PendingDeletions,
    nio_sockets: Option<Box<super::datagrams::Datagrams>>,
    pub(super) finalizers: super::finalization::Finalizers,
    high_surrogate: [Option<u16>; 2],
    console_encoders: Option<[Option<structured::StreamEncoder>; 2]>,
    hint_keys: fonts::HintKeys,
    class_mirrors: array_classes::ClassMirrors,
    defined_classes: dynamic_classes::DefinedClasses,
    pub(super) archive_class_resolver: Option<Func>,
    builtin_globals: HashMap<String, wasmtime::Global>,
    input: stdin::StandardInput,
    interned_strings: string_intern::InternedStrings,
    jar_url_cache: filesystem::JarUrlCache,
    print_error: [bool; 2],
    output_closed: [bool; 2],
    stages: stages::Stages,
    uploads: http::upload::Uploads,
    http_headers: http::request_headers::Settings,
    strict_post_redirect: std::sync::Arc<std::sync::atomic::AtomicBool>,
    http_keep_alive: Option<http::keep_alive::Policy>,
    http_buffer_size: Option<i32>,
    http_retry_limit: Option<usize>,
    url_redirect_limit: Option<i32>,
    url_allow_restricted_headers: Option<bool>,
    http_retry_all_methods: Option<bool>,
    http_retry_connect: Option<bool>,
    http_interim_limit: Option<u32>,
    http_header_limit: Option<usize>,
    responses: http::response::Responses,
    handshakes: http::handshake::Handshakes,
    cookies: http::cookies::Cookies,
    url_auth_cache: std::sync::Arc<http::UrlAuthCache>,
    tls_bindings: crypto::session::Bindings,
    rmi_leases: rmi::Leases,
    rmi_registries: rmi::Registries,
    traces: stack_trace::Traces,
    zip_inflaters: super::zip_stream::Streams,
    operating_system: management::Measurements,
    runtime_info: management::runtime::Info,
    compilation_time: Duration,
    memory: management::memory::Memory,
    synchronizers: management::Synchronizers,
    thread_cpu: Option<management::thread_cpu::Tracking>,
}

fn builtin_global<T>(
    mut store: StoreContextMut<'_, T>,
    runtime: fn(&mut T) -> &mut Runtime,
    name: &str,
    ty: GlobalType,
) -> Result<Global> {
    if let Some(&global) = runtime(store.data_mut()).builtin_globals.get(name) {
        return Ok(global);
    }
    let initial = Val::default_for_ty(ty.content()).context("invalid builtin static field type")?;
    let global = Global::new(&mut store, ty, initial)?;
    runtime(store.data_mut())
        .builtin_globals
        .insert(name.into(), global);
    Ok(global)
}

// The Java launcher writes these after parsing -D options. Use the artifact
// actually launched and the original arguments, before Boot prepends defaults.
pub(super) fn command_properties(
    path: &std::path::Path,
    arguments: &[OsString],
) -> [(String, String); 3] {
    let path = path.to_string_lossy().into_owned();
    let mut command = path.clone();
    for arg in arguments {
        command.push(' ');
        command.push_str(&arg.to_string_lossy());
    }
    [
        ("java.class.path".into(), path),
        ("sun.java.command".into(), command),
        ("sun.java.launcher".into(), "SUN_STANDARD".into()),
    ]
}

pub(super) fn launch_properties(environment: &[(String, String)]) -> HashMap<String, String> {
    environment
        .iter()
        .filter_map(|(name, value)| {
            name.strip_prefix(javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX)
                .map(|key| (key.to_owned(), value.clone()))
        })
        .collect()
}

#[derive(Clone, Copy, Default)]
struct ExceptionDetails {
    non_socket: bool,
    user: bool,
}

impl Runtime {
    // JDK 25 initializes all exception disclosure categories together.
    // Keep that snapshot local to the guest, including across dynamic images.
    fn exception_details(&mut self) -> ExceptionDetails {
        *self.exception_details.get_or_insert_with(|| {
            let property = self
                .properties
                .get("jdk.includeInExceptions")
                .map_or("hostInfoExclSocket", String::as_str);
            let mut details = ExceptionDetails::default();
            for token in property.split(',') {
                let token = token.trim_matches(|c| c <= ' ');
                details.non_socket |= token.eq_ignore_ascii_case("hostInfo")
                    || token.eq_ignore_ascii_case("hostInfoExclSocket");
                details.user |= token.eq_ignore_ascii_case("userInfo");
            }
            details
        })
    }

    pub fn new(
        arguments: &[OsString],
        environment: &[(String, String)],
        mounts: Vec<(String, Dir)>,
        cache: Option<&super::aot_cache::Cache>,
    ) -> Self {
        let properties = launch_properties(environment);
        let startup_charset = properties
            .get("file.encoding")
            .and_then(|name| structured::Encoding::open(name));
        let startup_line_separator = properties.get("line.separator").cloned();
        Self {
            aot_cache: cache.cloned(),
            arguments: arguments
                .iter()
                .map(|arg| arg.to_string_lossy().encode_utf16().collect())
                .collect(),
            assertions: assertions::Launch::from_environment(environment),
            runtime_info: management::runtime::Info::from_environment(environment),
            #[cfg(any(unix, windows))]
            configuration_base: filesystem::configuration_base(),
            startup_serial_filter: properties.get("jdk.serialFilter").cloned(),
            properties,
            startup_charset,
            startup_line_separator,
            environment: environment.iter().cloned().collect(),
            mounts,
            ..Self::default()
        }
    }

    pub(super) fn command(
        bytes: &[u8],
        path: &std::path::Path,
        arguments: &[OsString],
        environment: &[(String, String)],
        mounts: Vec<(String, Dir)>,
        cache: Option<&super::aot_cache::Cache>,
    ) -> anyhow::Result<Self> {
        let mut runtime = Self::new(arguments, environment, mounts, cache);
        runtime.prepare_command(bytes, path, arguments)?;
        Ok(runtime)
    }

    pub(super) fn prepare_command(
        &mut self,
        bytes: &[u8],
        path: &std::path::Path,
        arguments: &[OsString],
    ) -> anyhow::Result<()> {
        use wasmparser::{Parser, Payload};
        for payload in Parser::new(0).parse_all(bytes) {
            if let Payload::CustomSection(section) = payload?
                && section.name() == abi::COMMAND_SECTION
            {
                // Keep the startup values for System.setProperties(null).
                for (key, value) in command_properties(path, arguments) {
                    self.environment.insert(
                        format!("{}{key}", javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX),
                        value.clone(),
                    );
                    self.properties.insert(key, value);
                }
                // Older artifacts already prepend their defaults in Wasm.
                if !section.data().is_empty() {
                    let (defaults, startup) = javawc::java::binary_archive::boot_launch(
                        section.data(),
                        &mut self.properties,
                        &self.environment,
                    )?;
                    for (key, value) in startup {
                        self.environment.insert(
                            format!("{}{key}", javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX),
                            value,
                        );
                    }
                    self.arguments.splice(
                        ..0,
                        defaults.into_iter().map(|s| s.encode_utf16().collect()),
                    );
                }
                break;
            }
        }
        Ok(())
    }

    fn nio_sockets(&mut self) -> &mut super::datagrams::Datagrams {
        self.nio_sockets.get_or_insert_default()
    }

    // Printing alone must not create socket tables or inherited stream handles.
    fn command_stream_detached(&self, stream: usize) -> bool {
        self.nio_sockets.as_ref().is_some_and(|sockets| sockets.command_stream_detached(stream))
    }

    pub(super) fn share_command_streams(&mut self, sockets: &super::datagrams::Datagrams) {
        self.nio_sockets().share_command_streams(sockets);
    }

    pub(super) fn resources(&mut self) -> &mut abi::resources::Store {
        self.defined_classes.resources()
    }

    pub fn register_module_metadata(
        &mut self,
        module: &wasmtime::Module,
        bytes: &[u8],
        compilation: Duration,
    ) -> anyhow::Result<()> {
        self.record_compilation(compilation);
        self.record_native_image(module);
        if self.thread_cpu.is_none()
            && module.imports().any(|import| {
                import.module() == abi::MODULE && import.name() == Import::ThreadCpuMetric.name()
            })
        {
            self.thread_cpu = Some(management::thread_cpu::Tracking::new());
        }
        if module.imports().any(|import| {
            import.module() == abi::MODULE && import.name() == Import::RegexDfaMatch.name()
        }) {
            self.regex_tables.register(bytes);
        }
        self.defined_classes.register_bindings(bytes)?;
        self.traces.register(module, bytes)
    }

    pub(super) fn record_compilation(&mut self, compilation: Duration) {
        self.compilation_time = self.compilation_time.saturating_add(compilation);
    }

    pub(super) fn record_native_image(&mut self, module: &wasmtime::Module) {
        self.memory.record_image(module);
    }

    pub(super) fn enter_java(&self) -> Option<management::thread_cpu::Invocation> {
        self.thread_cpu
            .as_ref()
            .map(management::thread_cpu::Tracking::enter)
    }

    fn argument(&self, index: i32) -> Result<&[u16]> {
        self.arguments
            .get(index as usize)
            .map(Vec::as_slice)
            .context("invalid Java argument index")
    }

    fn line_separator(&self) -> &str {
        self.startup_line_separator
            .as_deref()
            .unwrap_or(language::PLATFORM_LINE_SEPARATOR)
    }

    fn configure_console(&mut self, release: i32) {
        if self.console_encoders.is_some() {
            return;
        }
        let setting = |key: &str| {
            let key = format!("{}{key}", javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX);
            self.environment.get(&key).map(String::as_str)
        };
        // On 11 and 17, constructing either standard stream with the default
        // charset forces its lookup at startup. If both have explicit codecs
        // the first application use still observes changes to file.encoding.
        self.defer_default_charset = matches!(release, 11 | 17)
            && ["sun.stdout.encoding", "sun.stderr.encoding"].iter()
                .all(|key| setting(key).and_then(structured::Encoding::open).is_some());
        self.console_encoders = Some(["stdout", "stderr"].map(|name| {
            let legacy = setting(&format!("sun.{name}.encoding"));
            let encoding = if release >= 19 {
                setting(&format!("{name}.encoding"))
                    .or(legacy)
                    .and_then(structured::Encoding::open)
            } else {
                legacy.and_then(structured::Encoding::open).or(self.startup_charset)
            };
            match encoding {
                None | Some(structured::Encoding::Utf8) => None,
                Some(encoding) => Some(structured::StreamEncoder::new(encoding, release, false)),
            }
        }));
    }

    fn default_charset(&mut self) -> structured::Encoding {
        if std::mem::take(&mut self.defer_default_charset) {
            self.startup_charset = self.properties.get("file.encoding")
                .and_then(|name| structured::Encoding::open(name));
        }
        self.startup_charset.unwrap_or(structured::Encoding::Utf8)
    }

    fn print(
        &mut self,
        stream: i32,
        units: impl IntoIterator<Item = u16>,
        line: bool,
    ) -> Result<()> {
        ensure!(matches!(stream, 1 | 2), "invalid Java standard stream");
        if self.output_closed[stream as usize - 1] {
            self.print_error[stream as usize - 1] = true;
            return Ok(());
        }
        if self.command_stream_detached(stream as usize) {
            return Ok(());
        }
        let newline = if line {
            self.startup_line_separator
                .as_deref()
                .unwrap_or(language::PLATFORM_LINE_SEPARATOR)
        } else {
            ""
        };
        // Keep the direct UTF-8 path for the normal console. Other encodings
        // retain their BOM, shift state and pending surrogate across calls.
        if let Some(encoder) = self.console_encoders.as_mut()
            .and_then(|streams| streams[stream as usize - 1].as_mut())
        {
            let text: Vec<_> = units.into_iter().chain(newline.encode_utf16()).collect();
            let result = if stream == 1 {
                encoder.print(&text, &mut io::stdout().lock())
            } else {
                encoder.print(&text, &mut io::stderr().lock())
            };
            self.print_error[stream as usize - 1] |= result.is_err();
            return Ok(());
        }
        let pending = &mut self.high_surrogate[stream as usize - 1];
        let mut buffer = String::new();
        for unit in units.into_iter().chain(newline.encode_utf16()) {
            if let Some(high) = pending.take() {
                if (0xdc00..=0xdfff).contains(&unit) {
                    let scalar =
                        0x10000 + ((u32::from(high) - 0xd800) << 10) + (u32::from(unit) - 0xdc00);
                    buffer.push(char::from_u32(scalar).expect("paired UTF-16 surrogates"));
                    continue;
                }
                buffer.push('?');
            }
            match unit {
                0xd800..=0xdbff => *pending = Some(unit),
                0xdc00..=0xdfff => buffer.push('?'),
                _ => {
                    buffer.push(char::from_u32(u32::from(unit)).expect("non-surrogate UTF-16 unit"))
                }
            }
        }
        // PrintStream records I/O failures internally and keeps the caller running.
        let write = |stream: &mut dyn Write| {
            stream
                .write_all(buffer.as_bytes())
                .and_then(|()| stream.flush())
        };
        let result = if stream == 1 {
            write(&mut io::stdout().lock())
        } else {
            write(&mut io::stderr().lock())
        };
        self.print_error[stream as usize - 1] |= result.is_err();
        Ok(())
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
) -> Result<()> {
    link_with_exchange(linker, runtime, wasi, |_| None)
}

pub(super) fn link_with_exchange<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    exchange: request_context::Exchange<T>,
) -> Result<()> {
    for register in services() {
        register(linker, runtime, wasi, exchange)?;
    }
    #[cfg(feature = "compiler")]
    {
        dynamic_classes::link(linker, runtime, wasi)?;
        script::link(linker)?;
    }
    link_base(linker, runtime)
}

pub(super) type Service<T> = fn(
    &mut Linker<T>,
    fn(&mut T) -> &mut Runtime,
    WasiAccess<T>,
    request_context::Exchange<T>,
) -> Result<()>;

// A native launcher evaluates its selection at compile time. The resulting
// function-pointer table has no references to unneeded registration routines.
pub(super) const SERVICE_COUNT: usize = services::<()>().len();
pub(super) const fn services<T: 'static>() -> &'static [Service<T>] {
    &[
        |l, r, _, e| request_context::link(l, r, e),
        |l, _, _, _| array_order::link(l),
        |l, _, _, _| array_wire::link(l),
        |l, r, _, _| http::link(l, r),
        |l, _, _, _| servlet_cookie::link(l),
        |l, r, _, _| language::link(l, r),
        |l, _, _, _| credential_permission::link(l),
        |l, _, _, _| property_permission::link(l),
        |l, _, _, _| printdoc::link(l),
        |l, _, _, _| jndildap::link(l),
        |l, _, _, _| ipp::link(l),
        |l, _, _, _| midi_file::link(l),
        |l, _, _, _| sampled::link(l),
        |l, _, _, _| jndiname::link(l),
        |l, _, _, _| socket_permission::link(l),
        |l, r, _, _| management::link(l, r),
        |l, r, _, _| super::finalization::link_archive(l, r),
        |l, r, _, _| zip_input::link(l, r),
        |l, _, _, _| jar_manifest::link(l),
        |l, _, _, _| module_descriptor::link(l),
        |l, _, _, _| class_name::link(l),
        |l, r, _, _| array_classes::link(l, r),
        |l, r, w, _| stdin::link(l, r, w),
        |l, r, _, _| assertions::link(l, r),
        |l, _, _, _| uri::link(l),
        |l, r, _, _| rmi::link(l, r),
        |l, r, _, _| url::link(l, r),
        |l, r, _, _| locale::link(l, r),
        |l, _, _, _| string_case::link(l),
        |l, _, _, _| string_text::link(l),
        |l, r, _, _| string_intern::link(l, r),
        |l, _, _, _| string_replace::link(l),
        |l, _, _, _| string_tokenizer::link(l),
        |l, _, _, _| uuid::link(l),
        |l, _, _, _| break_iterator::link(l),
        |l, _, _, _| collator::link(l),
        |l, r, _, _| regex::link(l, r),
        |l, r, _, _| message_format::link(l, r),
        |l, r, _, _| formatter::link(l, r),
        |l, r, _, _| date_format::link(l, r),
        |l, r, _, _| sql_date_time::link(l, r),
        |l, r, _, _| calendar::link(l, r),
        |l, _, _, _| class_file::link(l),
        |l, r, _, _| legacy_time_zone::link(l, r),
        |l, _, _, _| chrono::link(l),
        |l, r, _, _| local_date::link(l, r),
        |l, r, _, _| properties::link(l, r),
        |l, r, _, _| serial_filter::link(l, r),
        |l, r, _, _| process::link(l, r),
        |l, r, _, _| references::link(l, r),
        |l, r, _, _| command_line::link(l, r),
        |l, r, _, _| compiler::link(l, r),
        |l, r, _, _| decoder::link(l, r),
        |l, r, _, _| form_url::link(l, r),
        |l, _, _, _| stream_tokenizer::link(l),
        |l, r, w, _| filesystem::link(l, r, w),
        |l, r, _, _| super::datagrams::archive::link(l, move |value| r(value).nio_sockets()),
        |l, r, _, _| super::datagrams::tcp::archive::link(l, move |value| r(value).nio_sockets()),
        |l, _, _, _| floating_parse::link(l),
        |l, _, _, _| instant::link(l),
        |l, r, _, _| zoned_date_time::link(l, r),
        |l, _, _, _| integer_parse::link(l),
        |l, r, _, _| stages::link(l, r),
        |l, _, _, _| base64::link(l),
        |l, r, _, _| kerberos::link(l, r),
        |l, _, _, _| catalog::link(l),
        |l, _, _, _| sasl::link(l),
        |l, r, _, _| structured::link(l, r),
        |l, r, _, _| fonts::link_hints(l, r),
        |l, _, _, _| awt_layout::link(l),
        |l, _, _, _| fonts::link(l),
        |l, _, _, _| image_io::link(l),
        |l, _, _, _| big_decimal::link(l),
        |l, _, _, _| big_integer::link(l),
        |l, r, _, _| crypto::link(l, r),
        |l, r, _, _| stack_trace::link(l, r),
        |l, r, _, _| dynamic_classes::link_shared(l, r),
    ]
}

pub(super) fn link_base<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    // Application classes, proxies and other late images use separate
    // linkers. Resolve their display against the same store as the entry.
    #[cfg(feature = "compiler")]
    super::browser::Display::link(runtime, linker)?;
    #[cfg(not(feature = "compiler"))]
    linker.func_wrap(
        abi::MODULE,
        Import::BrowserExchange.name(),
        |_: Option<http::GuestArray>, _: Option<http::GuestArray>, _: Option<http::GuestArray>| -1i32,
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ResolveArchiveClassName.name(),
        move |mut caller: Caller<'_, T>, name: Rooted<StructRef>, scope: i32| {
            let Some(resolve) = runtime(caller.data_mut()).archive_class_resolver else {
                return Ok(None);
            };
            let mut result = [Val::AnyRef(None)];
            resolve.call(
                &mut caller,
                &[Val::AnyRef(Some(name.to_anyref())), Val::I32(scope)],
                &mut result,
            )?;
            result[0]
                .unwrap_anyref()
                .map(|class| class.as_struct(&caller))
                .transpose()
                .map(Option::flatten)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ProcessCharset.name(),
        move |mut caller: Caller<'_, T>, template: Rooted<ArrayRef>| {
            // Process character streams use the guest's native pipe encoding.
            http::char_array(&mut caller, &template, "UTF-8".encode_utf16())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ConfigureConsole.name(),
        move |mut caller: Caller<'_, T>, release: i32| {
            runtime(caller.data_mut()).configure_console(release);
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ConsoleCharset.name(),
        move |mut caller: Caller<'_, T>, stream: i32, template: Rooted<ArrayRef>| {
            ensure!(matches!(stream, 1 | 2), "invalid Java standard stream");
            let name = runtime(caller.data_mut()).console_encoders.as_ref()
                .and_then(|streams| streams[stream as usize - 1].as_ref())
                .map_or("UTF-8", structured::StreamEncoder::console_name);
            http::char_array(&mut caller, &template, name.encode_utf16())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::TextDefaultCharset.name(),
        move |mut caller: Caller<'_, T>, template: Rooted<ArrayRef>| {
            let encoding = runtime(caller.data_mut()).default_charset();
            http::char_array(&mut caller, &template, encoding.name().encode_utf16())
        },
    )?;
    // Guest threads share a cooperative WasmGC store. Keep host memory
    // ordering explicit without requiring WebAssembly shared linear memory.
    use std::sync::atomic::{Ordering, fence};
    for (operation, order) in [
        (Import::FullFence, Ordering::SeqCst),
        (Import::AcquireFence, Ordering::Acquire),
        (Import::ReleaseFence, Ordering::Release),
    ] {
        linker.func_wrap(abi::MODULE, operation.name(), move || fence(order))?;
    }
    linker.func_wrap(abi::MODULE, Import::ThreadPark.name(), |nanos: i64| {
        if nanos > 0 {
            std::thread::sleep(std::time::Duration::from_nanos(nanos as u64));
        }
    })?;
    linker.func_wrap(abi::MODULE, Import::SystemTime.name(), |monotonic: i32| {
        static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);
        if monotonic != 0 {
            ORIGIN.elapsed().as_nanos() as i64
        } else {
            super::current_time_millis()
        }
    })?;
    linker.func_wrap(
        abi::MODULE,
        Import::ArgumentCount.name(),
        move |mut caller: Caller<'_, T>| -> Result<i32> {
            Ok(i32::try_from(runtime(caller.data_mut()).arguments.len())?)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ArgumentLength.name(),
        move |mut caller: Caller<'_, T>, index: i32| -> Result<i32> {
            Ok(i32::try_from(
                runtime(caller.data_mut()).argument(index)?.len(),
            )?)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ReadArgument.name(),
        move |mut caller: Caller<'_, T>, index: i32, array: Rooted<ArrayRef>| -> Result<()> {
            let units = runtime(caller.data_mut()).argument(index)?.to_vec();
            ensure!(
                matches!(array.ty(&caller)?.element_type(), StorageType::I16)
                    && array.len(&caller)? as usize == units.len(),
                "argument destination must be a char array of the requested length"
            );
            array.copy_i16_range_from_slice(&mut caller, 0, &units)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SystemOutputClose.name(),
        move |mut caller: Caller<'_, T>, stream: i32| -> Result<()> {
            ensure!(matches!(stream, 1 | 2), "invalid Java standard stream");
            runtime(caller.data_mut()).output_closed[stream as usize - 1] = true;
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PrintBytes.name(),
        move |mut caller: Caller<'_, T>,
              stream: i32,
              array: Option<Rooted<ArrayRef>>,
              start: i32,
              len: i32| {
            ensure!(matches!(stream, 1 | 2), "invalid Java standard stream");
            let state = runtime(caller.data_mut());
            if state.output_closed[stream as usize - 1] {
                state.print_error[stream as usize - 1] = true;
                return Ok(());
            }
            if state.command_stream_detached(stream as usize) {
                return Ok(());
            }
            let mut failed = false;
            let mut stdout;
            let mut stderr;
            let output: &mut dyn Write = if stream == 1 {
                stdout = io::stdout().lock();
                &mut stdout
            } else {
                stderr = io::stderr().lock();
                &mut stderr
            };
            if let Some(array) = array {
                let input = super::http_io::GuestBytes::new(&caller, &array, start, len)?;
                let mut buffer = [0; 16384];
                let mut copied = 0;
                while copied < input.len() {
                    let size = (input.len() - copied).min(buffer.len());
                    input.copy_to(&mut caller, copied, &mut buffer[..size])?;
                    if output.write_all(&buffer[..size]).is_err() {
                        failed = true;
                        break;
                    }
                    copied += size;
                }
            } else {
                failed = output.write_all(&[start as u8]).is_err();
            }
            failed |= output.flush().is_err();
            runtime(caller.data_mut()).print_error[stream as usize - 1] |= failed;
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PrintError.name(),
        move |mut caller: Caller<'_, T>, stream: i32| {
            ensure!(matches!(stream, 1 | 2), "invalid Java standard stream");
            Ok(i32::from(
                runtime(caller.data_mut()).print_error[stream as usize - 1],
            ))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PrintText.name(),
        move |mut caller: Caller<'_, T>,
              stream: i32,
              array: Option<Rooted<ArrayRef>>,
              mode: i32|
              -> Result<()> {
            let units = if let Some(array) = array {
                http::units(&mut caller, &array)?
            } else if mode == abi::LINE {
                Vec::new()
            } else {
                "null".encode_utf16().collect()
            };
            runtime(caller.data_mut()).print(stream, units, mode != abi::TEXT)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PrintInt.name(),
        move |mut caller: Caller<'_, T>,
              stream: i32,
              value: i32,
              kind: i32,
              line: i32|
              -> Result<()> {
            let runtime = runtime(caller.data_mut());
            match kind {
                abi::CHARACTER => runtime.print(stream, [value as u16], line != 0),
                abi::BOOLEAN => runtime.print(
                    stream,
                    if value == 0 { "false" } else { "true" }.encode_utf16(),
                    line != 0,
                ),
                abi::INTEGER => runtime.print(stream, value.to_string().encode_utf16(), line != 0),
                _ => bail!("invalid Java print value type"),
            }
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::PrintLong.name(),
        move |mut caller: Caller<'_, T>, stream: i32, value: i64, line: i32| -> Result<()> {
            runtime(caller.data_mut()).print(stream, value.to_string().encode_utf16(), line != 0)
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ConvertHalf.name(),
        |bits: i32, to_half: i32| {
            if to_half != 0 {
                floating::to_half(bits as u32) as i16 as i32
            } else {
                floating::from_half(bits as u16) as i32
            }
        },
    )?;
    for (import, convert) in [
        (
            Import::FormatFloating,
            abi::floating_text as fn(i64, bool) -> String,
        ),
        (Import::FormatLegacyFloating, abi::legacy_floating_text),
        (Import::FormatHexFloating, floating::hex),
    ] {
        linker.func_wrap(
            abi::MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>, template: Rooted<ArrayRef>, bits: i64, double: i32| {
                http::char_array(
                    &mut caller,
                    &template,
                    convert(bits, double != 0).encode_utf16(),
                )
            },
        )?;
    }
    linker.func_wrap(
        abi::MODULE,
        Import::Exit.name(),
        |status: i32| -> Result<()> { Err(I32Exit(status & 255).into()) },
    )?;
    Ok(())
}
