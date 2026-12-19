# JavaWC compatibility limitations and differences

This document lists only known incompatibilities, unsupported or incomplete features, behavioral differences from OpenJDK and Jakarta specifications, and WasmGC/WASI or compile-time constraints. See the [README](../README.md) for usage and API coverage, and [ISSUES_OpenJDK.md](ISSUES_OpenJDK.md) for issues reproduced on OpenJDK itself.

- **Older vs. newer JDK acceptance**: When an older JDK rejects an input and a later JDK processes it successfully with the same API, javawc may also accept that input for older targets. This does not apply when both releases succeed with different results.

## Topics

- [API inventories](#api-inventories)
- [Tomcat context settings](#tomcat-context-settings)
- [REST resource dispatch](#rest-resource-dispatch)
- [RMI](#rmi)
  - [Local JMX and OpenTelemetry](#local-jmx-and-opentelemetry)
- [Browser display](#browser-display)
- [Headless AWT](#headless-awt)
  - [Fonts and Java2D](#fonts-and-java2d)
- [Headless printing and sound](#headless-printing-and-sound)
- [Inspect a JAR or WAR](#inspect-a-jar-or-war)
- [Run an application from a binary archive](#run-an-application-from-a-binary-archive)
  - [Strings and streams](#strings-and-streams)
  - [ZIP and JAR processing](#zip-and-jar-processing)
  - [Character encodings](#character-encodings)
  - [Threads and synchronization](#threads-and-synchronization)
  - [Class loading and modules](#class-loading-and-modules)
- [Compile a static method from a binary archive](#compile-a-static-method-from-a-binary-archive)
- [Link existing Wasm artifacts](#link-existing-wasm-artifacts)
- [WASI HTTP](#wasi-http)
  - [Servlets from binary WARs](#servlets-from-binary-wars)
  - [JSP compilation](#jsp-compilation)
  - [Jakarta XML Binding](#jakarta-xml-binding)
  - [Jakarta Validation](#jakarta-validation)
  - [Dependency injection and CDI](#dependency-injection-and-cdi)
  - [Jakarta namespace compatibility](#jakarta-namespace-compatibility)
  - [Servlet lifecycle callbacks](#servlet-lifecycle-callbacks)
  - [HTTP clients](#http-clients)
- [JSON Processing and XML in binary archives](#json-processing-and-xml-in-binary-archives)
- [Cryptography and TLS in binary archives](#cryptography-and-tls-in-binary-archives)
- [JDBC](#jdbc)
  - [Disconnected row sets](#disconnected-row-sets)
- [Preferences](#preferences)
- [Files in WASI mounts](#files-in-wasi-mounts)
- [Java compiler APIs](#java-compiler-apis)
- [Formatting and localization](#formatting-and-localization)
- [jdk.unsupported](#jdkunsupported)

## API inventories

- Preview APIs are outside the compatibility target while they are in preview (based on the reference JDK's `PreviewFeature` metadata).
- Four-argument `FileChannel.map`: each mapping is subject to the NIO `Integer.MAX_VALUE` byte size limit.
- `SymbolLookup` and foreign linker: the default and class-loader lookups have no host symbols, and native library loading, downcalls, and upcall stubs are unavailable.
- Guest addresses (`ValueLayout.ADDRESS` / `MemorySegment.ofAddress`): copying numeric address bytes to an unrelated scope does not transfer the retained target reference, and ordinary address loads only resolve targets retained by that scope.
- Address target views: report the global scope, but JavaWC additionally enforces the original allocation's lifetime and thread checks on access; unmapped targets (including null pointers) can report a length while rejecting data access, and target views are limited to the signed 32-bit WasmGC array size range.
- `MemorySegment.reinterpret`: a slice can grow only up to the end of the underlying allocation, with access checks covering both the original allocation and the new scope; raw guest address lookup excludes automatic arenas and direct buffers (only existing views of their backing arrays can be resized).
- `Arena`: allocations are limited by WasmGC array sizes and the runtime heap, guest addresses cannot be passed to host native libraries as pointers, automatic arenas do not run cleanup callbacks at garbage collection time, and layout variable handles and foreign calls remain unsupported.
- Jakarta WebSocket: the runtime does not supply a client transport provider or upgrade servlet connections to WebSocket.
- Jakarta Transactions: the standalone Transactions API JAR does not provide a coordinator; distributed recovery and automatic interception of `@Transactional` methods remain unsupported.
- `AuthConfigFactory.getFactory()`: returns `null` when neither an explicitly installed factory nor the `authconfigprovider.factory` security property is set; automatic Servlet authentication module dispatch is pending.

## Tomcat context settings

- `META-INF/context.xml`: read only from the outer WAR archive (UTF-8) at compile time, so changes require recompilation; external Tomcat configuration files and Spring Boot property binding are outside this mechanism.
- Tomcat `Context` configuration: only a subset of [Tomcat Context configuration](https://tomcat.apache.org/tomcat-11.0-doc/config/context.html) is supported; other root attributes have no effect, `WatchedResource` is ignored, and unsupported child elements such as `Valve` or `Resource` are rejected at compile time.

## REST resource dispatch

- `RuntimeDelegate` and Jakarta REST contracts: client and SSE contracts still require application implementations; automatic provider lookup, standalone server hosting, URI builders, response factories, and `SseEventSource.target` remain incomplete.
- Pending features: custom `Application` selection, providers, custom entity readers, custom `ParamConverterProvider` implementations, CDI resource construction, exception mapping, the REST client, multipart REST binding, collection parameters, and combining form parameters with a raw entity.
- `Application` and resource discovery: with annotation discovery enabled, only a single `@ApplicationPath` subclass of `Application` using the default resource set is recognized; only `public` `@Path` classes are mapped before Wasm linkage, and class-level annotations come only from the resource class itself.
- `@Provider` rejection: discovered `@Provider` classes for REST routes are rejected at compile time so request filters cannot be silently omitted.
- Path template regexes: explicit expressions are checked with Rust's `regex` crate and executed with `java.util.regex.Pattern`; backreferences, lookarounds, repeated variable names, and expressions outside the common syntax are unsupported.
- Overlapping path matching: for `codes/{id:[0-9]{2,4}}` vs. `codes/{code}` on `codes/0042`, JavaWC prioritizes the explicit pattern under Jakarta REST 4.0 matching order, whereas Jersey 4.0.0 selected the generic method.
- Duplicate media types: methods sharing a path and HTTP verb with duplicate input and output type sets cause a compilation error.
- Injection and `@BeanParam`: non-public injection points and members on non-public superclasses are unsupported, constructor ties follow classfile order, and `@BeanParam` cycles or combinations of nested form inputs with a raw body fail during WAR compilation.
- Form, cookie, and body handling: `application/x-www-form-urlencoded` parsing uses the Servlet parser and its size limits (defaulting to UTF-8 when no charset is specified), cookie lookup preserves percent escapes, and `String`/`byte[]` entity bodies are consumed once before parameter lookup and materialized in memory.
- Content negotiation: media selection (`@Produces` / `Accept`) compares only type and subtype; media parameters such as profiles are not used to distinguish candidates.
- Validation: for generic interface checks, the concrete method still requires REST binding annotations; inherited `@ValidateOnExecution` declarations and conflict handling remain incomplete; and setting `enabled="false"` disables executable checks even with an explicit `ALL` (while resource bean validation still runs).
- Fallback error handling: unsupported HTTP methods and error bodies use Servlet behavior.

## RMI

- The runtime does not start a registry or a distributed collector; server-side distributed garbage collection, incoming JRMP calls to locally exported application services, downloading stub classes from a remote codebase, and remote JMX remain pending.
- `RMIClassLoader` does not download classes from a remote codebase.
- `MarshalledObject` requires classes to be available locally; remote codebase loading and replacing exported objects with stubs are unsupported.
- `RemoteServer.getClientHost()` returns `127.0.0.1` during local dispatch, `RemoteServer` call logging (`sun.rmi.server.call`) uses the runtime's own date format for the output prefix, and creating an `RMISecurityManager` leaves `System.getSecurityManager()` `null`.
- Local direct calls with incompatible client and server signatures do not emulate the full JRMP byte stream.
- Per-export deserialization filters on local calls can observe the internal `javawc.internal.RmiCallToken` descriptor, and class names and byte counts in these filters can differ from JRMP streams.
- External `Registry.lookup` and `Naming.lookup` calls accept up to 256 distinct remote interfaces, and remote interfaces and serializable `RMIClientSocketFactory` classes must be packaged in the client archive.
- Outgoing external JRMP calls write a `null` codebase for each class descriptor.
- External `RegistryImpl_Stub` references are only recognized with `UnicastRef` or `UnicastRef2` and a `null` codebase; external generated service stubs require the matching `_Stub` class and remote interface in the client JAR, and the wire descriptor must extend `RemoteStub` directly and have no persistent fields.
- Local exports and handles with nonserializable client socket factories cannot be bound externally.
- Custom `RMIClientSocketFactory` implementations for external calls must return a connected runtime TCP or TLS socket; overrides providing independent Java input and output streams are unsupported.
- External registry operations open a connection lazily and close it after each single-operation JRMP exchange, with limits of 16 MiB per response, 100,000 names per `list()` result, a 5-second connect timeout, and a 10-second exchange timeout.
- Client-side DGC lease renewals under TCP and TLS are subject to a 50 ms minimum interval; TLS renewals and releases use the OpenSSL context, endpoint verification, and protocol settings captured at registration, so changes to the default context do not affect existing leases.
- For application-defined `RMIClientSocketFactory` implementations, client-side DGC renews at least every 30 seconds while the stream is healthy, but cannot re-enter the factory during idle periods if the stream fails, so the server may collect a reference before the next call.
- `LocateRegistry.getRegistry` resolves local registries by port before falling back to external JRMP calls.
- Hosted registries listen on IPv4 loopback, enforce a 60-second limit on `StreamProtocol` connections, do not keep the CLI alive after the application exits, and apply incoming remote mutations to the WasmGC binding map on the next local operation.
- Hosted registry incoming bindings accept only standard `RegistryImpl_Stub` references with plain TCP or `SslRMIClientSocketFactory`; application service bindings from external clients, application service lookups, custom server socket factories, and server-side TLS remain pending.
- Older client, registry, and Wasm archives must be recompiled to enable `DGCAck` response handling, custom-factory idle-period collection checks, the hosted registry listener and incoming writes, and updated socket parameters.
- `SslRMIClientSocketFactory` enables HTTPS endpoint identification by default on all targets (including older JDK targets with different defaults), controllable via `jdk.rmi.ssl.client.enableEndpointIdentification`.

### Local JMX and OpenTelemetry

- RMI connector clients: URL discovery, automatic client polling, and reconnection remain unavailable.
- Server-side JMX notification retrieval: each connection retains at most 1,000 events from subscribed sources (not shared across connections); configurable capacity and capture before the first subscription remain unsupported.
- JMX RMI server forwarders: connection initialization does not yet combine the server's class loader repository with the supplied default loader as OpenJDK does.
- MXBean conversion of nested application types and exception translation remain incomplete.
- `JMXServiceURL`: named network interfaces, serialized service URLs, and built-in remote transports remain unsupported.
- JMX connector servers: `SubjectDelegationPermission` supports basic permission name matching only, and the built-in RMI transport remains pending.
- Platform MBean server: exposes only selected Memory attributes (backed by `ManagementFactory`'s `MemoryMXBean`).
- Standard MBeans and descriptors: annotation-derived fields and MXBean type conversion remain incomplete.
- `StandardMBean` and `StandardEmitterMBean`: explicit management interface selection relies on class references visible in the deployment.
- `MBeanServerBuilder`: the delegate reports JavaWC implementation metadata and uses the runtime's server ID format.
- JMX queries: remote expression serialization and formatting of compound expressions remain incomplete.
- JMX permissions: grant no additional access to host resources (only permission values and implication relationships are modeled).
- `MBeanInfo`: JavaWC recomputes the `MBeanInfo` hash on each call.
- JMX timers: remote delivery remains unsupported (local timers use the guest `java.util.Timer` scheduler).
- Runtime class selection: direct calls, reflection, and Servlet discovery ignore application definitions shadowed by enabled runtime classes (including annotations on them), and the reserved `java.*` namespace remains unavailable for application definitions.
- OpenTelemetry Java API: the runtime supplies only a non-recording subset (enabled via `--enable-opentelemetry`; application classes are used by default) and has no active Rust SDK or OTLP exporter yet. The default tracer creates no new trace IDs, recording measurements or emitting logs sends no data, and observable callbacks are neither retained nor invoked.
- OpenTelemetry baggage and context diagnostics: on a null getter or a malformed percent escape in a baggage value, JavaWC returns the fallback context or skips the malformed entry without emitting the reference JVM's `stderr` warning.

## Browser display

- Browser display entries (`--main-class` and `--applet-class`): mutually exclusive, apply only to plain JARs (not Servlet or Spring Boot archives), and do not support module paths or split JARs.
- `run` vs `serve`: `run` forces `java.awt.headless=true` for display entries so `Applet` construction throws `HeadlessException`; `serve` accepts only one active WebSocket session at a time, passes empty `main` arguments when the page opens, and provides no authentication or TLS.
- Compile-time peer mapping: supported GUI classes map to JavaWC peer implementation classes (exposable via reflection), and display support is fixed at compile time so the JAR must be recompiled to use new controls or events.
- Windowing (`Frame`, `Dialog`): independent OS windows, stacking, and dragging are unavailable; all frames share a single browser page as titled sections, `toFront()` and `toBack()` only switch active sections, and disconnecting the browser ends the session even if a `windowClosing` listener ignores the close event.
- Event dispatch: `EventQueue.invokeLater` and all callbacks run sequentially in the guest without separate dispatch threads, so a long-running callback blocks display updates.
- Unsupported UI and display features: separate dispatch threads, animation timers, custom traversal key sets, focus traversal policy providers, file dialogs, screen devices, `Applet` networking and parameters, audio playback, Swing, native GUI windows, and custom cursor images.
- `MenuShortcut`: limited to letters and digits with `Ctrl` or `Meta` (and optional `Shift`), and only triggers when the browser delivers the shortcut.
- `TextField` and `TextArea`: edits are capped at 8192 UTF-16 code units per edit, and during IME composition the browser waits for composition to finish before sending text.
- `ScrollPane` and CSS-backed layouts (`FlowLayout`, `BorderLayout`, `GridLayout`, `null` layout): layout metrics can differ from AWT; `ScrollPane` requires explicit viewport and content sizes, and scrollbar thickness and browser layout metrics can affect the actual scroll range.
- `GridBagLayout`: limited to 4096 tracks per axis; baseline anchors align components only in the first row of their span, custom `getBaseline` receives preferred size plus internal padding, Java's baseline resize policies are not implemented, and a grid can overflow a container smaller than its minimum size.
- Asynchronous layout and bounds reporting (`getLayoutDimensions()`, `getLayoutWeights()`, `getLayoutOrigin()`, `location(x, y)`, `getBounds()`): child bounds are reported in whole CSS pixels after each browser display update; before the first report, grid axes are empty and both `getLayoutOrigin()` and `location(x, y)` return `(0, 0)`, hidden children keep their last bounds, and listener changes become measurable only after the next browser render.
- Custom painting (`Canvas`, `Applet`, custom `Component`): rendered via `BufferedImage` and PNG onto an HTML canvas limited to 4096 pixels per dimension, with an initial `Applet` size of 640 by 480; custom-drawn shapes do not expose accessibility semantics.
- `FontMetrics` (`getFontMetrics(font)`): measures text via the browser's CSS font mapping, rounds results to whole CSS pixels, always reports `0` for leading, depends on available browser fonts, waits up to 15 seconds for a response while queuing user input, and can differ from the raster font used by custom painting.
- Accessibility (`AccessibleComponent`, `List`): the browser implements only a subset of `AccessibleComponent` (geometry, visibility, enabled state, and focus) with screen positions relative to the Java display; individual `List` items have no separate AWT bounds or keyboard focus.
- Input and focus events: key codes and modifier masks approximate AWT, event consumption cannot cancel browser defaults, `requestFocusInWindow()` schedules focus for the next display update and the browser decides whether to grant it, temporary focus changes are treated as permanent, and `FocusEvent` identifies the opposite component only when the browser provides a mapped control.

## Headless AWT

- Default headless AWT runtime: has no display peer; `Applet.newAudioClip` returns a silent clip, and `Panel` and `Container` preserve only the type hierarchy.
- Swing and its subpackages are excluded, including headless Swing.
- Desktop and interactive AWT packages are excluded: `java.awt.desktop`, `java.awt.datatransfer`, `java.awt.dnd`, `java.awt.event`, `java.awt.im`, and `java.awt.im.spi`, along with windows, controls, GUI layout, keyboard and pointer control, screen automation, and onscreen buffer strategies.
- `Toolkit` excludes desktop operations, full-screen control, display mode changes, and window translucency; a type appearing in a signature or a package listed in JDK module metadata does not imply runtime support.
- `ImageIO` input, cache, and memory limits: the image adapter buffers the complete input in memory and limits decoded images to 67,108,864 pixels; `ImageIO.setCacheDirectory` and file overloads require WASI preopened directories (disabling the cache or leaving the directory unset keeps staged bytes in memory).
- `ImageIO` codec direction limits: writes opaque JPEG only and binary WBMP only; decoders falling back to RGBA8 conversion can lose palette indices, higher bit depths, and metadata.
- `ImageIO` provider ordering: the order of unconstrained providers in `ServiceRegistry` can differ from OpenJDK.
- `ImageIO` `readAsRenderedImage` and region reads: built-in codecs other than TIFF decode eagerly, and TIFF still buffers the compressed file in memory; readers retain compressed data until input replacement, reset, or disposal, and region reads other than PNG band selection and partial Adam7 reads may allocate a full intermediate raster.
- `ImageIO` recompilation requirements: older Wasm applications must be recompiled to use custom PNG/BMP palettes, and older Java 8 Wasm modules must be recompiled for explicit PNG readers to ignore RGB transparency keys.
- Incomplete `ImageIO`, image, and BMP features: other destination type requests, cross-type transfers other than 24-bit uncompressed BMP, direct construction of sample models and their `DataBuffer` operations, embedded color profiles, out-of-range offsets in partial reads, two-component JPEG output, TIFF writes with fewer bands, integration of TIFF metadata with file codecs, BMP write bands, and progressive reads for JPEG and GIF remain incomplete.
- GIF codec: writes single-frame GIFs only, treats alpha below 255 as transparent, reduces truecolor input to at most 256 palette entries, and may alter other GIF metadata; without image metadata or an explicit progressive mode, heights 2 through 4 use sequential rows to avoid pixel loss in OpenJDK readers; on reads with a positive start pass, JavaWC still reads all rows whereas OpenJDK leaves them untouched.
- PNG codec: noninterlaced PNG (along with BMP, WBMP, and TIFF) ignores `setSourceProgressivePasses` ranges; selecting only the red band from RGB succeeds on Java 8 while Java 11, 17, 21, and 25 reproduce OpenJDK's `IIOException` (compatibility choice pending).
- JPEG codec: four-component CMYK/YCCK JPEG input is accepted on Java 8 like OpenJDK 11 and later (unprofiled RGB access uses simple CMYK conversion); on 565/555 full-permutation band reads where a green sample exceeds 31 and moves to a five-bit slot, JavaWC keeps the source widths for that pixel unlike OpenJDK 25's inconsistent output for green set to 32.
- BMP codec limits and compatibility: V5 `LINK` profiles do not open linked paths (using default sRGB) and direct-color numeric type 4 (`MBED`) images lack embedded ICC conversion; the BMP writer preserves sample depths only through 24 bits, emitting 24-bit BGR for opaque 32-bit RGB and BGR sources; and 52- and 56-byte header extensions and valid RLE4/RLE8 streams rejected by OpenJDK 8u514 are accepted on Java 8 like later JDKs.
- BMP read/write differences from OpenJDK: reading a 24-bit uncompressed BMP into an existing image of a different standard type converts colors to the destination format and leaves pixels outside a partial-read region unchanged (whereas OpenJDK 8, 11, 17, 21, and 25 can throw, such as `NullPointerException` on a full read into `TYPE_INT_RGB`, or misplace color components, such as incorrect colors in `TYPE_4BYTE_ABGR`); on Java 8 targets, a partial read after a full read of an indexed BMP on the same input returns the selected samples like later JDKs (whereas OpenJDK 8 can return only zero indices); and writing a subsampled view of an indexed BMP with source band `[0]` explicitly selected is accepted (whereas OpenJDK 8, 11, 17, 21, and 25 throw `IllegalArgumentException`).
- TIFF codec availability and omissions: classic TIFF is supported only on Java 11, 17, 21, and 25 profiles (not Java 8); BigTIFF, old-style JPEG blocks (compression code 6), metadata round trips, and the optional uncompressed CCITT fax extension are unsupported.
- TIFF codec restrictions and differences: `ColorMap` components are converted from 16 to 8 bits on input and scaled back by 257 on output; tile dimensions round to the nearest positive multiple of 16; single-band JPEG compression rejects 16-bit gray, binary, and indexed input with `IIOException` (reading into a 16-bit destination retains 8-bit values); explicit CCITT encoding requires a binary source and uses `WhiteIsZero`; and TIFF writes transfer the encoded byte array in one pass rather than seeking between directory entries and tag values like OpenJDK, so partial write failures can leave a different stream position and byte count.
- TIFF metadata limitations and differences: metadata trees use only the SDK class catalogue (application-defined tag set factories are not invoked, and application-defined tag sets are invisible to the bootstrap loader in OpenJDK 11–25); JavaWC imports `SubimageInterpretation` from the standard metadata tree as a single `LONG` in tag 254 (`ReducedResolution` (1), `SinglePage` (2), and `TransparencyMask` (4)), exposing only one interpretation at a time (`TransparencyMask` taking priority over `ReducedResolution`, then `SinglePage`), whereas OpenJDK rejects reverse conversion because `NewSubfileType` requires `LONG` and its importer uses `SHORT`; and following OpenJDK 11, 17, 21, and 25, inch-based `HorizontalPosition` and `VerticalPosition` metadata offsets are multiplied by 254 (reporting 127 mm for a 0.5-inch offset instead of 12.7 mm).

### Fonts and Java2D

- Logical font names currently map to the DejaVu families in `/usr/share/fonts/truetype/dejavu`; font discovery on other platforms, font fallback, and transformed glyph rendering are incomplete.
- Arbitrary path intersections use flattened polygonal approximations and can differ near a boundary, as does point containment close to a curve.
- Skia rasterization masks are limited to 64 megapixels per surface.
- Edge coverage, interpolation rounding, text antialiasing, and unhinted text (at individual pixels) can differ from the JDK rasterizer.
- When either dimension exceeds 512, Skia's native oval stroke can differ at the edges.

## Headless printing and sound

- Printer discovery requires `JAVAWC_IPP_URI` (`ipp://` or `ipps://`) in the host environment and selects a single destination; an unset variable exposes no printers, and print dialogs, remote printer enumeration, and desktop printer drivers are unsupported.
- Supported print document formats are limited to a fixed set of byte-array and input-stream flavors, even when printer capabilities differ.
- AWT printing renders each page to PNG and submits pages separately; the destination must accept PNG, and a later failure can leave earlier pages queued.
- Print job listeners report completion only when the response states the job has finished; the runtime does not poll queued jobs.
- Java Sound exposes no physical playback or recording lines; opening the default MIDI receiver or a connected sequencer fails with `MidiUnavailableException`.
- Sampled audio buffers WAV, AU, and AIFF files in memory.
- General PCM conversion uses a single-precision intermediate, duplicating mono channels, averaging channels for mono output, and truncating or padding other channel layouts.
- Application-supplied audio conversion providers are unsupported.
- Sample-rate conversion supports only linear interpolation (explicit modes such as cubic and sinc are unsupported); resampled streams keep 512 source frames per block, retain at most one earlier block on `mark`, and report an unspecified frame count and zero available bytes.
- Disconnected MIDI sequencers use only an internal master clock with external synchronization disabled, and their position does not advance in real time.
- Recording incoming MIDI events and scheduling delivery to transmitters are unsupported.
- `MidiSystem.getSoundbank` buffers the whole SoundFont 2 bank in memory; other soundbank formats, 24-bit extensions, synthesis, and real-time playback are unsupported.

## Inspect a JAR or WAR

- Packaged Spring Boot launchers require each nested ZIP to be stored without compression in the outer archive (deflated libraries remain available only as outer archive resources), require an explicit ZIP directory entry for the application classes directory (otherwise its files are available only by their full outer archive paths), and use `classpath.idx` only for exploded deployments.
- For Spring Boot loader classes (`LaunchedClassLoader`, `JarUrlClassLoader`, `LaunchedURLClassLoader`), JavaWC handles resource lookup through its linked archive tables and does not implement all methods declared by those classes.
- Ordinary WARs load only files with a lowercase `.jar` suffix directly inside `WEB-INF/lib/`, and a plain `.war` uses the web layout even with `--entry`.
- Malformed headers and sections in the application manifest cause compilation to fail, as can malformed class files and unsupported runtime APIs.
- `Launcher-Agent-Class` is ignored for Java 8 targets, module launches, and ordinary servlet WAR deployments.
- `Instrumentation` transformers do not receive class bytes; JavaWC reports no redefinition, retransformation, or native-prefix capabilities, and class or module eligibility queries do not grant them.
- `Instrumentation.getAllLoadedClasses()` and `getInitiatedClasses(loader)` retain class mirrors for the deployment's lifetime and cannot reproduce HotSpot's internal class inventory, class unloading, or every implicit resolution performed during JVM verification.
- `Instrumentation.getObjectSize()` estimates shallow size using a 12-byte instance header, 16-byte array header, 4-byte references, and 8-byte alignment; estimates for Rust-backed types, runtime-defined classes, and VM-specific layouts can differ from HotSpot.
- JavaWC omits the JVM's native instrumentation diagnostics and some reflection frames.
- `appendToSystemClassLoaderSearch` and `appendToBootstrapClassLoaderSearch` cannot compile new classes at runtime in native output (Wasmtime is required, with external JARs supplied via `--dir`), and appending a JAR does not replace a class already resolved from the deployment or retry a failed verification.
- When a dependent class is defined from embedded linkage data because an appended bootstrap JAR changed a direct supertype, public class resource lookups still return the generated class stubs.
- With no initial bootstrap class path, `appendToBootstrapClassLoaderSearch` additions do not publish ordinary resources through the Java class loader API.
- Package and class conflicts involving bootstrap additions or nested application classes need further verification, and modifying named modules remains unsupported.
- Numeric `jdk.util.jar.version` values are clamped to the range from 8 through the selected Java target; compiled Wasm artifacts record the supplied JAR settings at compile time, so passing properties when launching an existing Wasm cannot relink its classes.
- For `PropertiesLauncher`, an archive manifest cannot select an absolute external JAR—archive-supplied search paths stay under the launcher home, and absolute external paths must be supplied explicitly at compile time on direct runs; plain `inspect` leaves external files unopened and ignores the `loader.home` manifest.
- For `PropertiesLauncher`, the target release and explicitly supplied configuration properties (`loader.home`, `loader.config.name`, `loader.config.location`, `loader.path`, `loader.main`, `loader.args`, and `loader.system`) are embedded at compile time as defaults in the Wasm artifact; a runtime `-D` overrides the property default without changing the linked classes, and older artifacts must be recompiled to retain these defaults.
- The runtime does not read the host environment implicitly when resolving `loader.args`; it checks only `-Dloader.args` and explicit environment entries named `loader.args`, `loader_args`, and `LOADER_ARGS`.
- Compiled Wasm artifacts embed local resources and compile-time launch choices (entry class, archive paths, and configuration selected via `-D` and `--env`); private files and secrets must be kept out of these inputs.
- Embedded Boot resources use a virtual `/deployment` path in `jar:nested:` URLs and external dependencies use virtual `@external/` origins in the Wasm rather than the original archive path.
- For Spring Core 7.1.0, the first Wasmtime compilation can take several minutes and use several GiB of memory.

## Run an application from a binary archive

- Custom system class loader (`-Djava.system.class.loader=CLASS`): must be selected on the archive input; invalid loader classes and missing `ClassLoader`-taking constructors are diagnosed at conversion time, and the main class resolved at startup must match the compile-time linked definition (selecting a different main class definition at run time is unsupported).
- `java.class.path`: set to the artifact path passed to `javawc-cli run`, which is the Wasm path when running a compiled command.
- Manifest `Main-Class` requirement: JAR inputs (except explicit display entries, inspection, nested libraries, and WARs) require a manifest with a non-blank `Main-Class` before compiling or running, even when `--entry` is used or on Spring Boot JARs with only `Start-Class`.
- Launch diagnostics: launch failures for ordinary JARs report only the English messages of the selected OpenJDK profile.
- Compile-time rejection: malformed classfiles, an unsupported entry class version, unsupported runtime APIs, and platform APIs with no runtime declaration can fail compilation.
- Malformed classfile resources: when defects prevent a valid virtual declaration, the exposed resource contains at most the first eight header bytes, so defining that shortened resource can report truncation even when loading the original class reports a more specific error.
- Directory symbolic links: when scanning manifest `Class-Path` directories (and Spring Boot `loader.path`), the compiler skips symbolic links with broken targets, targets outside the class path root, or links back to an ancestor.
- AOT native code cache (Linux): running an archive directly still converts it to Wasm, and runtime-generated Wasm modules are still regenerated to compute the lookup key before reusing cached `.cwasm` files; the cache directory must be kept private and outside guest mounts.

### Strings and streams

- `System.in`: servlet deployments without a standard input see EOF; the raw input descriptor reports zero available bytes and reads on demand, so availability estimates count only already-buffered bytes.
- Standard file descriptors: closing a descriptor affects only the guest, and standard streams are non-seekable even when the host redirects them to a regular file.
- `ObjectInputStream`: application-defined serialization hooks are in progress.
- `ObjectInputFilter`: changes through `System.setProperty` do not affect the startup `jdk.serialFilterFactory` value, and filter checks do not provide full JDK filtering for untrusted streams.

### ZIP and JAR processing

- Duplicate signed class entries: compilation rejects a modified earlier copy when binding duplicate classes, even if the selected copy still matches the signed digest.
- `.class` resource lookups: return virtual class files without method bodies.

### Character encodings

- `Charset.availableCharsets()` (Java 8): `x-COMPOUND_TEXT` is missing relative to tested Linux JDKs.
- `x-JISAutoDetect`: the Windows choice of `windows-31j` is unverified on Windows.
- Binary path: framework startup, dynamic class definition, and the rest of the Java standard library are in progress.
- String templates (Java 21 preview): direct calls to the JDK's method handle linkage API and custom `Processor.Linkage` implementations are unsupported; `FormatProcessor` uses only the runtime's supported formatter conversions.
- Lambda diagnostics: hidden class identifiers in diagnostics are local to the compiled image and can repeat across attempts.
- Serializable lambdas (`altMetafactory`): the capturing class must be available to the linker, and captured objects must have supported serialization layouts.
- `ConstantBootstraps.primitiveClass`: does not reproduce an OpenJDK 25.0.2 initialization cycle failure in `PrimitiveClassDescImpl` on a cold call.
- `MethodType.fromMethodDescriptorString()`: some malformed descriptors produce different exception detail messages from OpenJDK.
- Interned `MethodType` signatures: entries shared across Wasm images (keyed by class mirror identity) stay live for the lifetime of the store.
- `CONSTANT_MethodHandle` bootstrap arguments: full runtime lookup and method handle adaptation remain in progress.
- `ArrayList` sorting: uses a stable WasmGC merge sort; OpenJDK's precise comparison sequence and the array state after a comparator throws remain in progress.
- `PriorityQueue`: serialization remains in progress.
- `TreeSet`: AVL balancing can lead to different split points and comparison callback order from OpenJDK's red-black tree; serialization remains in progress.
- `Vector`: sublists and some bulk operations remain in progress.
- `EnumMap`: collection serialization remains in progress.
- `ConcurrentHashMap`: threshold-based `forEach`, `search`, and `reduce` traverse the table in a single task for every threshold; parallel Java threads, parallel bulk operations, and serialization remain in progress.
- Parallel streams (`Collection.stream()`, `parallelStream()`, and `DoubleStream`): parallel and multithreaded terminal execution remain in progress.
- Splitting finite ordered streams with unknown output sizes (such as filtered arrays, and ordered `takeWhile`/`dropWhile` on Java 11+ targets): javawc buffers retained values before splitting, using memory proportional to the number of retained elements; resulting splits have exact sizes and may differ from OpenJDK in split position and the `SUBSIZED` characteristic.
- Stream gatherers (Java 25 profile): parallel streams use a single gatherer state and the stream engine does not yet partition gatherer work across threads; buffered emissions from an integrator or finisher call can delay short-circuit cancellation until the current callback returns.
- `Gatherers.mapConcurrent`: workers share the cooperative scheduler, so blocking operations can overlap, but CPU-bound mappers do not run on separate host cores.
- `Collectors.partitioningBy`: internal view and iterator class names and some exception messages can differ from OpenJDK.
- `ReferenceQueue`: blocking removal and phantom references remain in progress.

### Threads and synchronization

- `ProcessHandle`: recorded start instants are approximate, handle exit waiters poll at 10 ms intervals, and host accounts, CPU usage, and grandchildren remain pending.
- `ProcessBuilder` file redirects on Linux resolve paths through guest mounts.
- `Process` character streams (`inputReader`, `errorReader`, `outputWriter`): no-argument methods use the guest's native UTF-8 encoding even if `native.encoding` is later modified.
- Timed `Process.waitFor`: polls `Process.exitValue()` and sleeps between attempts.
- `SecurityManager.getClassContext`: resolves captured guest frames through the system class loader; custom class loader identity is not preserved.
- `NullPointerException`: JVM-generated diagnostic messages for implicit null dereferences may differ from OpenJDK.
- `Math` and `StrictMath`: selected operations use Rust `libm` and `Math.log10` uses the host implementation; transcendental results may differ from OpenJDK in the last bit.
- Platform threads are scheduled cooperatively using Wasm stack switching; thread scheduling during Servlet invocations and concurrent host I/O remains in progress.
- `ManagementFactory.getOperatingSystemMXBean()`: extended metrics (memory/swap sizes, process CPU time, sampled CPU loads) are only exposed on Linux; additional management beans and JMX server operations remain in progress.
- Memory and GC MXBeans: automatic threshold and GC completion notification events remain unimplemented.
- Platform MXBeans: the Java 8 profile exposes `ThreadMXBean` depth overloads through JMX without adding them to the public Java 8 interface, descriptors use thread and OS interface names reflecting JavaWC extensions, and memory pool thresholds remain writable in metadata on pools without threshold support (access raises `RuntimeMBeanException` with an `UnsupportedOperationException` cause).

<a id="allocation-decisions"></a>

- `compile --lifetime-report FILE`: omits legacy subroutine expansion, library-internal allocations, and runtime-generated classes; covers only `new`, `newarray`, and `anewarray` instructions seen after earlier bytecode rewrites; rejects conflicting output paths; reports allocation-site counts rather than execution frequencies; and sets `max_live_objects` to `null` when the bound is unknown (excluding objects referenced by fields).
- `ForkJoinPool`: uses a shared guest executor queue where `pollTask()` can claim the oldest submission from another worker or external thread when no local task remains and does not reproduce the JDK's randomized worker selection under contention; quiescence (`isQuiescent`, `awaitQuiescence`, `ForkJoinTask.helpQuiesce`) runs on the cooperative scheduler with timing under heavy contention and delayed execution unverified.
- `ForkJoinTask.getSurplusQueuedTaskCount`: estimates surplus using the active worker count and can vary under contention.
- `CompletableFuture` deadlines (`orTimeout`, `completeOnTimeout`) and `delayedExecutor`: Java callbacks run when the owning store processes event-loop events, so a long operation without a polling point can delay delivery.
- `StructuredTaskScope` (Java 21 preview): workers run on the cooperative scheduler.
- `Phaser`: uses a shared monitor with cooperative scheduling.
- `Exchanger`: uses a single exchange slot under cooperative scheduling and has no multi-slot arena.
- Write-lock and synchronizer conditions: run on the cooperative scheduler.
- `AtomicMarkableReference` and `AtomicStampedReference`: updates run without a scheduling point on the cooperative execution lane.
- `AtomicBoolean`: reads and updates its WasmGC field without a scheduling point within the owning WasmGC store.
- `AtomicInteger`, `AtomicLong`, `AtomicIntegerArray`, `AtomicLongArray`, `LongAdder`, and `DoubleAdder`: operate within the owning WasmGC store.
- `AtomicIntegerFieldUpdater`, `AtomicLongFieldUpdater`, and `AtomicReferenceFieldUpdater`: rely on cooperative scheduling and do not establish atomicity between parallel host threads.
- `IntStream`: the `IntStream` pipeline remains in progress.
- `StreamSupport.intStream` and `StreamSupport.doubleStream`: retain the parallel flag, but traversal currently runs sequentially.
- `Arrays.parallelSort`: uses at most two-way sorting (caller and one helper) for `short`, `char`, `int`, `long`, `float`, and `double` arrays in recompiled applications; reference arrays still sort sequentially.
- `Arrays.parallelSetAll` and `Arrays.parallelPrefix`: use a single sequential partition until guest callbacks can execute simultaneously on multiple CPUs; callback scheduling, floating-point rounding, and partial writes on failure can differ from a multi-worker JDK run.
- `Scanner`: file access uses WASI preopens; `toString()` falls back to the locale's default diagnostic symbols for numbering systems other than locale defaults or explicit `latn`, `arab`, `arabext`, `deva`, and `thai` and can report a different position after buffer compaction on large inputs; and `tokens()`/`findAll()` stream parallel split sizes and internal implementation class names may differ from OpenJDK.
- Regex streams (`Pattern.splitAsStream`, `Matcher.results()`): parallel modification timing remains unverified.
- `Externalizable`, `ObjectInput`, `ObjectOutput`, `DataInput`, and `DataOutput`: Java object-stream formats remain in progress.
- Embedded resources and class path directories: embedded archive resources use `jar:javawc:` URLs, and embedded class path directories retain synthetic deployment addresses.
- Embedded `.class` resources: use a declaration-only representation (whereas `new JarFile(path)` exposes on-disk contents); embedded JAR virtual class entries report the size and CRC of those declaration bytes and use the ZIP stored method.
- JAR connection percent-escape decoding: existing Wasm artifacts must be recompiled to use the profile-specific exception mapping for truncated escapes.
- Dynamic class loader callbacks: older Wasm artifacts must be recompiled to export the loader callbacks required for dynamically defined classes to call `URL.openStream()`, `URL.openConnection()`, or `URLConnection.getInputStream()`.
- Manifest `Class-Path` expansion: the compiler recognizes only built-in URL protocols, embeds only local files, and does not invoke application URL handler providers during compilation; entries with an unknown protocol or a `jar:` URL missing `!/` are excluded along with their outgoing links, and for a malformed launch JAR compilation reports an invalid manifest `Class-Path`.
- Mounted `file:` directory URLs (`URLClassLoader`): require a WASI mount for guest directory lookups and require recompiling the application to include the lookup path.
- `Instrumentation`: VM agent attachment and live class redefinition remain in progress.
- `FileNameMap` (`content.types.user.table`): reads from the WASI guest filesystem; missing or unmounted files leave the built-in mappings in place.
- `java.applet.AudioClip` content handler: does not decode the entire stream or play audio; `play()`, `loop()`, and `stop()` are no-ops on the headless runtime.
- JAR packing during compilation: rewritten root ZIPs and each nested ZIP's inflated input and rewritten output spill to temporary files in the system temporary directory above 4 MiB (requiring adequate temporary space), and individual classes, indexed dependency inputs, and contiguous resource requests can still require whole-member buffers.
- Packaged resources and classes: packaging does not provide code confidentiality (embedded tables for late linkage and fresh class definitions can reproduce implementation bytes in memory).
- Embedded class-containing libraries: represented as virtual archives, so their physical ZIP layout and whole-file digest can change.
- Archived `.java` entries: excluded from the resource index.
- `ClassLoader.findLibrary`: overriding it to return a path does not enable native library loading.

### Class loading and modules

- `ClassLoader.defineClass`: existing compiled archives must be recompiled to pick up the revised null/range exception order.
- Class definition hierarchy checks: superclass and superinterface checks during class definition still use the deployment graph rather than the live module graph.
- Native access (`--enable-native-access`, `Enable-Native-Access` manifest attribute): affects Java module metadata (`Module.isNativeAccessEnabled()`) only; the runtime uses its existing Rust bindings and does not load arbitrary JNI libraries.
- Dynamic module layers and runtime providers: dynamic module layers and providers defined at run time remain in progress; for child layers, loading class bytes from a custom `ModuleReader`, checking a reused loader's earlier definitions across separate layers, searching external module paths, and granting native access remain pending.
- Built-in `java.*` packages (Java 8 profile): `Package` implementation vendor and version identify the JavaWC profile.
- Resolved module references: report a `javawc:` URI as the location for embedded archives (and `jrt:` for system modules).
- `ModuleReader`: serves declaration-only virtual `.class` files (system modules expose virtual `.class` entries for registered Rust runtime types and generated `module-info.class`); non-class system resources and general URL handlers remain in progress.
- Reflective argument validation: when multiple arguments are invalid, javawc checks them in declaration order, whereas OpenJDK can report a different conversion failure first.
- `SwitchBootstraps.typeSwitch` and `ObjectMethods.bootstrap`: qualified enum descriptors in direct `typeSwitch` calls and direct `ObjectMethods.bootstrap` calls remain unsupported (compiler-generated switch and record sites are lowered separately).
- Special lookup on runtime-defined classes remains in progress.
- Annotations on system modules, annotations on packages defined by runtime-loaded classes, and declaration and parameter annotations on runtime-defined classes remain in progress.
- Generic signature coverage for built-in runtime APIs and runtime-defined classes remains in progress.
- Annotation formatting: the order of default-valued members with colliding hashes can differ from OpenJDK.

## Compile a static method from a binary archive

- `--entry` / CLI entry: selects a `public static` method by name and JVM descriptor and exposes only primitive parameters and results.
- Binary entry execution: runs on a single guest thread.
- `Unsafe.throwIllegalAccessError`: stack trace line numbers follow OpenJDK 21.0.2 and 25.0.2 and may vary across OpenJDK updates.
- `Character` names: use compressed OpenJDK 25 name data filtered by the selected release's assigned code points, so historical name changes can differ.
- `Pattern` and `Matcher`: canonical equivalence, parts of Java's Unicode property vocabulary, regex streams, and function-based replacements remain in progress.
- `String` case conversion and word boundaries: dictionary segmentation and locale-provider overrides remain in progress.
- `Locale`: custom locale providers are unsupported; unlisted `tz` extension types fall back to the localized key and raw type, and `Locale.getAvailableLocales()` enumeration order can differ between runs.
- Time-zone offsets: resolved at specific instants using Jiff and can differ from a reference JDK when time-zone rules change between database releases.
- `TimeZone.getDisplayName`: bundled names cover 25 locale tags per release and fall back to English after script, region, and language lookup misses.
- `SimpleTimeZone`: the hash algorithm follows the reference JDK builds used (including the maintenance update in the Java 17 build) and may differ on other patch levels.
- `SplittableRandom`: `rngs` delegates to `splits`, so spliterator characteristics may differ.
- `RandomGenerator` / `RandomGeneratorFactory`: other generator defaults and factories are still incomplete.
- `Class.getEnclosingMethod()` / `Class.getEnclosingConstructor()`: runtime-defined enclosing classes currently expose their primitive-signature static methods through this lookup.
- Dynamic `Proxy` factory calls: for non-literal interface lists, the linker retains single-interface application candidates, and standalone images without the runtime factory retain platform candidates at compile time rather than creating them on demand.
- `Field.hashCode()`: all target profiles follow OpenJDK 25 (XOR of the runtime declaring class name hash and field name hash, including for proxies created in another Wasm instance).
- Dynamic `Proxy` cached `Method` fields: writes are currently rejected on Java 8 and 11 profiles as well as 17, 21, and 25.
- `XMLEncoder`: custom persistence delegates, explicit statement output, alternate encodings, and error recovery are incomplete; XML formatting and identifiers can differ from OpenJDK.
- `EventHandler`: ambiguous overloads and exception details can differ from OpenJDK.
- `PropertyEditorManager`: AWT-specific editors remain pending.
- `FeatureDescriptor` / `PropertyDescriptor`: Java 8 uses the later accessor-selection and update behavior for covariant setters and rejected or cleared accessors.
- `Introspector` explicit event descriptors: generic type substitution remains pending.
- `SimpleBeanInfo.loadImage`: decodes synchronously through `ImageIO`; asynchronous toolkit notifications for broken images are unsupported.
- Annotation reflection: retrieval of annotation instances for classes defined at run time is in progress.
- `Class.forName` / dynamic loading: loading new classfile definitions into a running Wasm deployment remains in progress.
- Implicit `NullPointerException` messages: field and array paths show up to five levels, and choices between independent loads at forward branches omit the ambiguous expression name.
- Virtual thread initialization failures: the saved cause message identifies the carrier, which the cooperative scheduler models as a single carrier named `ForkJoinPool-1-worker-1`.
- `StackWalker`: snapshots the stack eagerly, resolves declaring classes through the system loader, can omit method descriptors and bytecode positions on generated platform frames, and can differ from OpenJDK in hidden and reflection frame visibility.
- Stack trace platform frames: source locations come from reference builds and can vary across JDK updates; the Java 17 reference image lacks debug information for `Class`, so its Java frames show `Unknown Source`.
- Stack traces and exception diagnostics: frames in Rust runtime methods, dynamic class definition, and additional generated exception messages require further support.

## Link existing Wasm artifacts

- Passing multiple Wasm modules (`--module`): providers must be listed before their consumers.

## WASI HTTP

### Servlets from binary WARs

- `HttpServletRequest.upgrade()`: raw connection ownership requires the core Wasm deployment rather than a WASI HTTP 0.2 Component.
- Single context per deployment: JavaWC serves only one context per deployment.
- `--context-path` restrictions: requires a decoded UTF-8 path without a trailing slash (use `/` for the root context), rejects empty segments, `.`, `..`, control characters, backslashes, and `%`, `?`, `#`, `;`, and requires recompiling older artifacts to expose the configured path to `ServletContext` during initialization.
- Legacy `javax` WAR context-path differences from Tomcat 9: for context paths with non-ASCII characters and spaces, JavaWC follows Tomcat 11 rather than Tomcat 9—the include context attribute retains the encoded path, and URL rewriting adds the session ID to local links.
- Virtual server name: fixed to `JavaWC/localhost`.
- HTTP server push: not offered by this ingress; `newPushBuilder()` on the request and its HTTP wrapper returns `null`.

### JSP compilation

- **Build-time compilation**: Only a subset of JSP is translated at build time; updating a page requires rebuilding the WAR, `ServletContext.addJspFile(name, path)` does not trigger JSP translation, and `jsp_precompile` is treated as an ordinary query parameter that never suppresses rendering or requests recompilation.
- **JSP declarations, scriptlets, and tag files**: Java declarations, recursive tag file expansion, and scripting inside tag files or tag bodies are unsupported; scriptlets are listed as unsupported overall (when present, intervening EL expressions and JSP actions separate Java scriptlet blocks), and EL, JSP buffering, and the Pages API have partial coverage.
- **Static includes**: Limited to 64 nested files and 16 MiB of expanded input per page.
- **TLD resolution and tag translation**: TLD libraries and functions are resolved locally at build time without fetching TLD URIs, the page translator does not automatically run TLD validators, and `JspIdConsumer.setJspId` uses a `javawc`-specific identifier format.
- **`PageContext` and `pageContext` EL object**: Java `PageContext` support remains incomplete; only selected Servlet properties are resolved through `pageContext`, and the EL `pageContext` resolver attribute has a page-local identity with no Jasper methods.
- **`PageContext.getELContext()`**: Standalone applications supplying their own `PageContext` do not yet receive the live maps used by `ImplicitObjectELResolver`, strict lookup uses an English exception message, and on generated pages `getFunctionMapper()` resolves unknown names to `null` initially before becoming `null` after a regular inline EL expression is evaluated.

<a id="jsp-runtime-factory"></a>

- **JSP runtime factory and runtime EL**: Standalone archives start with no default `JspFactory` installed, `ExpressionFactory` does not support parsing arbitrary EL strings at runtime, creating method expressions, or selecting an EL provider through properties, and runtime EL expression parsing and standalone `ELProcessor` evaluation remain pending.
- **`sessionScope` on sessionless pages**: Writing a non-null attribute through `sessionScope` on a sessionless page obtains an HTTP session without making the session visible to the page.
- **Buffering and dispatch inside tag bodies**: Inside buffered tag bodies (`c:set`, `c:out`), `jsp:include` and `jsp:forward` are rejected. In a captured JSTL body, `jsp:include` output goes to the captured value even with `flush="true"`, `jsp:forward` exits the entire page, and `jsp:forward` inside a discarded tag body remains unsupported.
- **Dispatch actions**: `jsp:param` elements in dispatch actions require a static `name`, and without an explicit request charset (defaulting to ISO-8859-1) the dispatcher may reject non-UTF-8 escapes when the destination reads the parameters.
- **`jsp:element` and `jsp:param`**: Dynamic `jsp:element` names are re-evaluated for the closing tag (so changes made by the body are visible), dynamic elements do not automatically escape attribute values, an explicit empty body produces separate start and end tags, and named attributes on `jsp:param` remain unsupported.
- **`jsp:useBean` and action attributes**: Dynamic `beanName` resolution on `jsp:useBean` is unsupported, and static variable (`var`) and scope names are still required on JSTL and JSP actions.
- **JSPX markup and `jsp:output`**: Only static portions of attribute values in literal result elements are XML-escaped, XML nesting inside the wrapper is limited to 128 levels, and `jsp:output` DOCTYPE attributes emit output strings without loading the referenced DTD.
- **EL literals, arithmetic, comparisons, and coercion**: EL integer literals and integral comparisons use signed 64-bit integers (unless either comparison operand is floating point), decimal remainder uses `double` arithmetic, `Character` operands convert through a signed `short`, a `null` left operand of `<` or `>` skips evaluation of the right operand, `BigDecimal` equality includes scale while ordering compares numeric values, and custom `BeanInfo`, enum and application object conversions, and full EL coercion remain incomplete.
- **EL dynamic properties and nesting**: Dynamic property lookups on arbitrary objects without a compile-time known class (from `jsp:useBean` or a literal scope-qualified bean) remain unsupported, candidate accessors are limited to the declared bean class and its superclasses, conditional bean property selection requires literal names for both alternatives, implicit `cookie` lookups use a fixed list of Servlet accessors, and EL nesting is limited to 64 levels.
- **Wasm size and startup**: Dynamic property lookup combined with a larger tag library can substantially increase linked Wasm size and cold startup time.
- **JSTL tags and functions**: Only a subset of `jakarta.tags.core` and `jakarta.tags.functions` (and their legacy equivalents) is supported in JSP and JSPX compilation.
- **JSTL validators and diagnostics**: `PermittedTaglibsTLV` and `ScriptFreeTLV` use the runtime StAX reader rather than SAX so malformed XML diagnostics can differ from the reference implementation; invalid locale names can also produce different diagnostics, and `fmt` date/number parsing failures and invalid dynamic types and styles select English or Japanese diagnostics from the default language independently of the parsing locale.
- **`c:catch` and `jstl-url`**: `c:catch` does not yet reproduce every Jasper exception wrapper or message, and `jstl-url` raises `IllegalArgumentException` on invalid explicit context paths.
- **`c:import` (local static files)**: On repeated imports of the same static file, Tomcat 11.0.27 can send the final body directly to the page even with `var` set, whereas `javawc` stores the text in the scoped variable.
- **`c:redirect`**: `javawc` sends a plain-text note in the redirect response body, whereas Tomcat 11.0.27 sends an empty body.
- **JSTL iteration (`c:forEach`, `c:forTokens`)**: Deferred expressions and full JSP exception mapping for invalid dynamic bounds remain unsupported.
- **JSTL SQL**: Dynamic transaction isolation, URL-based data sources, and JNDI string lookup with a comma-delimited JDBC fallback await verification.
- **JSTL XML**: For `x:forEach step="2"`, `javawc` visits the first and third nodes as specified by Jakarta Tags, whereas Tags 3.0.1 on Tomcat visits the second and third; XML filters using the SAX reader supplied to the JAXP identity transformer are pending comparison.
- **`fmt:requestEncoding`**: Calls after reading parameters are ineffective per the Servlet contract, whereas Tomcat 11.0.27 changes the reported encoding name after form parsing while retaining decoded values; unsupported encodings raise the Servlet exception directly without a JSP exception wrapper.
- **JSTL Functions (`fn:*`)**: General EL coercion and invalid argument exceptions remain incomplete, and calls are limited to 64 expression levels including the leaf argument.
- **Built-in Servlet server and connections**: Accepts cleartext HTTP only, and on persistent connections JavaWC closes the connection immediately after a short fixed-length response body instead of keeping it open (unlike Tomcat 11).
- **Default error pages and async listener failure**: Default HTML error page formatting differs from Tomcat, and request attribute listener failure handling differs from Tomcat 9.0.118 on idle requests with an unhandled asynchronous error, where Tomcat 9.0.118 closes the connection.
- **`HttpServletRequest` headers and locales**: The Wasmtime server exposes header names in lowercase. For `getLocale()` / `getLocales()`, older WAR images importing `servlet-request-locales` must be recompiled to change their fixed locale limit, `Accept-Language` scripts such as `Hant` are stored as legacy variants by default, and the `org.apache.tomcat.util.http.parser.StandardAcceptLanguageParser` flag to use `Locale.forLanguageTag` is read once at deployment startup.
- **`Locale.LanguageRange.parse` and ISO tables**: `LanguageRange.parse` reads keys and input ranges through collection snapshots (so custom collections distinguishing iteration from `toArray()` can observe a different access pattern), built-in alias tables track OpenJDK 8u472-b08, 11.0.29+7, 17.0.17+10, 21.0.2+13, and 25.0.2 (so other patch levels may differ), ISO tables use fixed-width data from OpenJDK 25 (with `AN`/`ANT` added for Java 8), and `Locale.IsoCountryCode` uses a single enum class so reflection on constant-specific subclasses differs from OpenJDK.
- **Servlet form parsing and dispatch queries**: URL-encoded parameter parsing accepts up to 1,000 parameters and 2 MiB of form data; dispatch query parsing encodes literal characters in the target query using the request charset before decoding percent escapes, whereas with no charset set Tomcat 11 uses ISO-8859-1 for encoding and UTF-8 for decoding (where a literal `é` can fail while `%C3%A9` succeeds).
- **Multipart upload locations**: A relative multipart location selects an existing directory beneath `ServletContext.TEMPDIR`, and an absolute guest location requires a matching WASI preopen.
- **`ServletContext` lifecycle, dispatchers, and version checks**: For `addServlet` with a supplied instance, `@PreDestroy` callbacks run only for declaring classes whose lifecycle metadata the container already processed for a managed instance; path-based dispatcher lookup returns `null` during servlet startup and shutdown (only named lookup is available during startup); and for programmatically registered context listeners, JavaWC uses the deployment descriptor version rather than the container version to apply Servlet < 6 restrictions (effective version, class loader, and session timeout queries), so an old descriptor on a newer container can produce different results.
- **Embedded WAR resources, static files, and recompilation**: WAR `WEB-INF/classes` and library `META-INF/resources/` expose virtual class declarations (including a digest identifying the linked implementation) across `ServletContext` and class loader lookups, `ServletContext.getRealPath()` returns `null` for embedded files, fallback MIME lookup uses a built-in static table of 1,021 extensions derived from Apache Tomcat 11.0.27 with static file content types stored at compile time, timestamp-only `If-Range` requests always receive the full file instead of a partial response (because ZIP timestamps can be reused across deployments), and older compiled WAR artifacts must be recompiled for missing-static-resource filter routing, asynchronous/error default-servlet redispatch, empty-path dispatcher `IllegalArgumentException` checks, and updated static-file content types.
- **Distributable sessions (`<distributable/>`)**: `java.io.Serializable` is checked only on the outer `HttpSession` attribute object; sessions stay in memory, and automatic passivation, restoration after restart, and cross-server replication are unimplemented.
- **`@RunAs`**: Provides `ServletRegistration.getRunAsRole()` metadata only; it does not switch the identity used for downstream calls.
- **`ByteBuffer`, `VarHandle`, and `byteBufferViewVarHandle()`**: Native memory mapping for `ByteBuffer` remains in progress, and `alignmentOffset` and `alignedSlice` use virtual base addresses in WasmGC so offsets for large alignment units can differ from a native allocation. For `VarHandle` field/array-element operations and `MethodHandles.byteBufferViewVarHandle()`, the cooperative scheduler runs comparisons, conditional writes, and read-modify-write operations without switching guest threads, weak comparison variants use the same strong operation, and atomic updates across processes mapping the same file are not guaranteed.

### Jakarta XML Binding

- Arbitrary scalar wrappers and nil elements that retain attributes on a non-null bean remain open.
- SAX sources with a custom XML reader remain unsupported.
- Prefix preferences in `@XmlSchema.xmlns` remain unsupported.
- `JAXBSource` and `JAXBResult` buffer XML in memory; prefixes can change, and prefix mappings used only in `QName` values are not preserved.
- DOM binders track only root associations on unmarshal; nested associations and automatic provider discovery remain incomplete.
- Schema generation can fall back to `xs:anyType` for cross-namespace references.
- MTOM / Activation: the runtime provides only object-backed `DataHandler` access and byte-array streams for JAXB rather than a full Activation service; the application owns MIME transport and content ID resolution.
- Raw and wildcard collections, sets, accessor pairs split across classes, schema validation, and automatic SwA reference binding remain incomplete or open.

### Jakarta Validation

- `Configuration`: mapping streams passed to `addMapping` are not yet compiled, and arbitrary provider-specific properties are not interpreted.
- Provider bootstrap and groups: external provider registration causes bootstrap to throw `ValidationException`, selecting the default provider via `validation.xml` is unsupported, and requests mixing group sequences with other groups or using some provider-specific configuration remain unsupported.
- `META-INF/validation.xml`: read from a single UTF-8 descriptor at link time; parsing checks supported structure and values without full XSD validation, and missing-class error messages omit the reference JVM's loader identity.
- XML mappings and validator definitions: extending a built-in constraint while retaining the provider's validators is unsupported, and direct return-value validation for an XML getter can differ from Hibernate Validator 9.1.6.Final (which may invoke the getter on the supplied return value and throw `IllegalArgumentException`).
- Container validation: explicit unwrapping of generic containers currently uses the erased element type.
- Constraint descriptors and factory callbacks: built-in constraints use direct Rust checks rather than invoking `ConstraintValidatorFactory` and return an empty validator class list, whereas Hibernate Validator 9.1.6.Final calls the factory for its internal `@NotNull` and `@Min` validators.
- Executable validation: generic substitutions and parallel interface declarations remain incomplete; only simple `javac` bridge methods are followed, and inherited methods without a bridge retain the declaring class's erased parameter and return types (including type-variable upper bounds).
- Message interpolation and EL: literal message expressions are compiled at link time; general EL evaluation is unsupported, and escaping and nested interpolation remain incomplete.
- Message EL expressions: arithmetic on values whose numeric type is unknown at link time is limited; integer remainder (`%`, `mod`) by zero preserves the expression text while floating-point zero produces `NaN`, and a null root, missing getter, formatting failure, or unknown expression leaves the expression text intact.
- Message bundles and delegation: changing the default locale between factory creations does not retain a previous region; dynamic templates and replacement templates passed to the default interpolator use dynamic substitution rather than compiled expressions, application-created interpolation contexts support bundle lookup only, and built-in constraint messages use English fallbacks.
- CDI validation: `ConstraintViolationException` messages use the standard JavaWC violation summary and omit the argument values and bean representation included by Hibernate Validator's CDI extension.

### Dependency injection and CDI

- CDI Lite and `beans.xml` discovery: CDI Full is not enabled, `all` discovery mode in `beans.xml` is rejected, and `<alternatives>` entries in `beans.xml` are ignored by default. Compiling with `--cdi-xml-alternatives` enables archive-local `<alternatives>` selection, but XML-only alternatives have no numeric priority and all matching alternatives require priorities for priority-based disambiguation. Without `beans.xml`, CDI is detected only from context, stereotype, or alternative annotations; other deployments retain standalone Jakarta Inject resolution.
- CDI validation, scopes, and lifecycle: CDI validation does not yet cover all scope, proxyability, and passivation constraints, and full CDI scope and lifecycle management remain open.
- Session and conversation state: beans live in memory within a single deployment; persisting, restoring, and replicating session state across processes remain open.
- Generic injection and `Provider<T>`: raw providers, unresolved type variables, and a wildcard directly inside `Provider<?>` remain unsupported.
- `@Decorator` decoration: injection through a concrete class and automatic subclass generation for abstract decorators remain unsupported.
- Dependent producer-method arguments: for a request product declared by an application-scoped bean, javawc releases dependent arguments with the product at request completion (unlike Weld SE 6.0.3.Final, which did not release the argument at request completion).
- Failed creation cleanup: when a constructor, initializer, or producer fails, javawc releases dependencies created for that attempt, continues cleanup if a destruction callback throws, and propagates the original creation exception (unlike Weld SE 6.0.3.Final, which retained dependencies after failed lookups).
- `PassivationCapable` IDs and serialized CDI metadata/proxies: `PassivationCapable` bean IDs and serialized representations of CDI client proxies and self-injected `Bean<T>`, `BeanManager`, `BeanContainer`, and `getInjectableReference` metadata are specific to JavaWC and reconnect or restore only within the same deployment (unknown IDs or archive selections raise `InvalidObjectException`, cached lookups and dependent instances stay with the runtime, and automatic session persistence and restoration across deployments remain unsupported).
- Observer transaction phases: transaction phases on observer descriptors are metadata only; the runtime does not schedule callbacks or transactions against a transaction manager.
- `BeanManager.getBeans(Type, ...)` and `getReference`: wildcard type-argument matching applies only to linked bean descriptors from reflective signatures; wildcards on custom beans and runtime-only signatures still require an exact match.
- `BeanManager.createAnnotatedType`: requires linked classfile metadata; runtime-only platform classes, array types, and dynamically defined classes without linked metadata are unsupported. Missing field types fail when the affected annotated view is requested, raising `TypeNotPresentException` for a missing generic argument or `NoClassDefFoundError` for a missing erased field type (both with a `ClassNotFoundException` cause), rather than Weld's `ResourceLoadingException`.
- `BeanManager.createBean`: passivation and decorator support for programmatically created beans are not established (only dependent beans and application-supplied factories are covered).
- `BeanManager.getInjectionTargetFactory` and `Unmanaged`: target configuration and interceptor chains on injection targets remain incomplete, and application-provided annotated views use their own member sets without linked superclass-to-subclass hierarchy ordering.
- `BeanManager.createInjectionPoint` and `getInjectableReference`: resolving a decorator delegate or requesting the `InjectionPoint` metadata bean itself remains unsupported; for `Instance<T>`, `Provider<T>`, and `Event<T>`, dynamically supplied parameterized signatures absent from linked declarations, unresolved type variables, and top-level wildcard payloads are also unsupported.
- `BeanManager.getStereotypeDefinition` and `getInterceptorBindingDefinition` return only direct meta-annotations; nested stereotypes and bindings remain unexpanded.
- Circular creation and the remaining manager SPI methods are incomplete.
- `Bean.getInjectionPoints()`: the injector omits overridden initializers from the reported injection points.
- `Interceptor.intercept` and `@AroundConstruct`: checked exceptions propagate directly from `Interceptor.intercept` without Weld's vendor-specific exception wrapper, and primitive argument replacement in `@AroundConstruct` callbacks currently requires the corresponding wrapper type.
- Portable extensions and CDI extension lifecycle: the WAR injector does not run the full CDI extension lifecycle. When an `Extension` service descriptor contains repeated provider lines, JavaWC creates separate instances and `BeanManager.getExtension` returns the last one (Weld 6.0.3 selected different instances as the provider set changed).
- Portable extension lifecycle observers: `addDefinitionError` and `addDeploymentProblem` retain only the first reported problem until the phase ends.
- `BeforeBeanDiscovery.addScope`: for injection and bean metadata, the WAR linker tracks class and flag constants only through local variables, constant integer branches, and statically bound helper calls in the observer class, stopping at unresolved branches, loops, or protected regions; registrations determined only at runtime affect manager queries alone. In an `annotated` archive, the registered marker alone does not trigger discovery (a bean-defining annotation such as a stereotype is required).
- `ProcessAnnotatedType`: because the deployment graph is linked before startup, vetoing, replacing, and configuring annotated types remain unsupported; nested generic arguments are not distinguished when preselecting observers, and `@WithAnnotations` checks only one level of archive-defined meta-annotations.
- `ProcessInjectionTarget.setInjectionTarget` and `ProcessProducer`: the linker still resolves dependencies from the original declaration, so changing `Bean.getInjectionPoints()` alone does not rewire dependencies.
- Invalid class metadata fails at link time, even when missing or ambiguous direct dependencies are deferred to startup for declarations covered by portable injection point observers.
- `ProcessBeanAttributes<T>`: attribute replacement, attribute configuration, and bean vetoes remain unsupported.
- Bean registration notifications (`ProcessBean<T>`, `ProcessManagedBean<T>`, `ProcessProducerMethod`, `ProcessProducerField`) cover only ordinary WAR beans; synthetic beans, session beans, and invoker configuration remain outside this path.
- Build-compatible extensions (`@Discovery` / `MetaAnnotations`): custom contexts, configuration inspection, annotation removal, and annotation instances as configuration arguments are unsupported.
- Build-compatible extensions (`@Enhancement`): enhanced producer, observer, and disposer registration on inherited members and full language model navigation remain unsupported.
- Build-compatible extension execution: callbacks execute during compilation in a temporary Wasm module with bounded fuel, memory, and output; calls requiring application host services or WASI trap during compilation.
- Build-compatible extension `Messages.error(Exception)` reports the exception message and does not render source locations for overloads with an annotation target, bean, or observer.
- Build-time CDI extension metadata: binding member values, qualifier and type argument collections, and `InvokerFactory` parameters remain unsupported.
- `BeanInfo.isSynthetic()`: returns `true` for generated beans, whereas Weld 6.0.3 returns `false`.
- Synthetic bean creation and disposal: language-model builder arguments, stereotypes, and array, enum, annotation, and invoker parameters remain unsupported.

### Jakarta namespace compatibility

- Legacy Java EE (`javax.*`) references resolve to `jakarta.*` equivalents by default; disabling this with `--no-javax-to-jakarta` requires the original API classes to be available.
- Namespace translation alone cannot supply removed methods or unimplemented APIs.
- Ordinary string literals, Java SE packages (such as `javax.annotation.processing`, `javax.crypto`, `javax.net.ssl`, `javax.transaction.xa`, and `javax.xml.parsers`), and unrelated types in mixed packages keep their original spelling.
- Deployment-classpath-inferred aliases never override a packaged legacy (`javax.*`) class or a Java SE package.
- Remapped classes report their `jakarta.*` binary name.
- For `Package.getPackage`, `ClassLoader.getPackage`, `ClassLoader.getDefinedPackage`, `Module.isExported`, and `Module.isOpen`, only unambiguous package names accept the legacy spelling; returned `Package` objects keep their `jakarta.*` name, and package lists contain no extra alias entries.
- On the module path, module names themselves are unchanged, and qualified module access (`exports` and `opens`) still uses the original target module names.
- When resolving `META-INF/services/` files or classloader resources across `javax/` and `jakarta/`, the exact path wins if both exist, and reading the resource returns its original bytes.
- In `ObjectInputStream` deserialization, string values keep their original spelling, normal serialization compatibility checks still apply, and classes moving between namespaces must preserve their original `serialVersionUID` explicitly because the default value depends on the binary name.

### Servlet lifecycle callbacks

- Cookie string output: follows Tomcat 11 and omits the cookie value and attributes included by the standalone Servlet 6.1.0 API jar.
- Inbound TLS listener: does not request client certificates.
- TLS request attributes (`jakarta.servlet.request.*` and mapped `javax.servlet.request.*` attributes): only supplied by the native TLS listener; WASI HTTP deployments without a JavaWC runtime host remain in progress, and WARs must be recompiled to expose these properties.
- Jakarta EE resource injection: in progress (`createListener` instantiates classes with a public zero-argument constructor).
- `AsyncContext.getRequest()` and `getResponse()`: immediately after explicit `complete()`, follows Tomcat 11.0.27 and still allows access.
- `HttpServletRequest.upgrade()` / `WebConnection`: blocking I/O calls hold the shared Wasmtime store until they return (only readiness waits release it), and raw connection handoff in external WASI HTTP components is in progress.

### HTTP clients

- **WASI HTTP component timeouts**: Unlike the archive runtime, the separate WASI HTTP component host defaults each unspecified transport timeout to 600 seconds.
- **Header size limits**: Setting `jdk.http.maxHeaderSize` to a nonpositive value disables only the Java size check; the underlying transport still enforces its own buffer and field-count limits.
- **Async callback execution**: `HttpClient` and `CompletableFuture` Java callbacks execute in the owning WasmGC store—processed as the runtime handles completions during waits, at compiled loop entries, or during Servlet maintenance—without parallel Java execution.
- **WebSocket (`wss://`) error replies**: For unexpected continuations (`1002`) and malformed text (`1007`), JavaWC gives the TLS writer up to one second to flush the error reply before delivering `onError` to the listener, whereas OpenJDK sometimes disconnects before its error reply reaches the peer.
- **Host OpenSSL adapter (`SocketImpl` / TLS)**: Requires native TCP transport; TLS `available()` samples OpenSSL's `SSL_pending` after a read, so it counts only decrypted application bytes and does not initiate a handshake or wait on the network.
- **TLS handler failures**: Native diagnostic text and deeper certificate validation causes may differ from OpenJDK.
- **Application-defined `DatagramSocketImpl`**: Filtering queued packets after connect and full custom multicast behavior remain incomplete.
- **Explicit socket proxies (`Socket` proxy constructor)**: Java `Authenticator` callbacks and HTTP proxy authentication are pending; socket-level SOCKS authentication uses the guest username and an empty password. Data arriving alongside an HTTP `CONNECT` response remains available to the input stream, whereas OpenJDK 25 timed out reading this case on Linux.
- **`URL.openConnection(Proxy)`**: HTTP Digest proxy authentication remains unsupported.
- **SOCKS4 and SOCKS5 null-password fallback username**: Uses the guest `user.name`, which defaults to `javawc` (overridable with `-Duser.name`) and never reads the host account.
- **Java 25 `jdk.includeInExceptions`**: Java 25 applications must be recompiled to enable the HTTP request validation check.
- **`HttpClient.Builder.proxy()`**: Desktop proxy discovery remains in progress.
- **`HttpClient` cookie legacy expiry date parsing**: Locale-specific time zone names and preference for the caller's current zone when an English name is ambiguous remain incomplete.
- **`HttpClient` cookie ordering on Java 8 and 11**: For large lists of mixed-name cookies, merge order can differ from the runtime's binary insertion order because the Java 8 and 11 comparators only compare paths for identically named cookies.
- **`HttpClient` HTTP/1.1 case-variant methods such as `connect`**: JavaWC omits the zero content length on empty requests and keeps HTTP framing on nonempty bodies so the receiver can identify the end of the request, whereas tested OpenJDK versions omitted the length even for a fixed-size body.
- **HTTP/1.1 framing**: JavaWC enforces HTTP/1.1 framing when later JDKs tolerate malformed delimiters or trailers.
- **HTTP/2 receive windows (`jdk.httpclient.windowsize`, `jdk.httpclient.connectionWindowSize`)**: When both windows are smaller than required (the connection window must cover the stream window and at least 65,535 bytes), JavaWC follows the fallback observed on OpenJDK 17 and 25, whereas some builds of OpenJDK 11 and 21 differ.
- **HTTP/2 server push (`jdk.httpclient.enablepush`, `jdk.httpclient.maxstreams`)**: The Java 21 target follows OpenJDK 21.0.2 (enabling push by default and using 100 streams when the configured limit is absent or below 1); later updates may differ.
- **WASI HTTP 0.2 outgoing requests**: Plain HTTP through a forward proxy stays on HTTP/1.1, and the standard component interface exposes neither a protocol version selector nor Java push callbacks.
- **Pathless HTTP/2 `OPTIONS` requests with a query**: JavaWC rejects them locally with a protocol error that never reaches the server, whereas OpenJDK sends the query after `*` for the server to reject, and error messages can differ.
- **HTTP/2 `:authority` header**: JavaWC excludes URI user information on every supported `HttpClient` release, whereas OpenJDK 11.0.30 sends it on Java 11.
- **File-based HTTP body publishers and handlers (`BodyPublishers.ofFile`, `BodyHandlers.ofFile`, `BodySubscribers.ofFile`, `BodyHandlers.ofFileDownload`)**: Paths and destination directories must reside on a WASI preopen; custom filesystem providers for `BodyHandlers.ofFileDownload` are in progress.

## JSON Processing and XML in binary archives

- Some JSON-P provider override paths remain in progress.
- By default, `javax.json` references resolve to `jakarta.json` (unless `--no-javax-to-jakarta` is used); with this mapping enabled, `javax.json.provider` and `javax.json.JsonConfig.keyStrategy` act as fallbacks when the corresponding `jakarta.json` setting is absent.
- `DocumentBuilderFactory`: stores the legacy JAXP `schemaLanguage` attribute, but full DTD validation and schema selection via this attribute remain open (only `setSchema` provides local XSD validation).
- Schema-based attribute defaults and types (outside the validated DOM root path) and the remaining JAXP factories and configuration remain in progress.
- Missing required attributes emit one validation callback per attribute per element in `DocumentBuilder`, `Validator`, and `ValidatorHandler` (including the Java 11 profile), intentionally avoiding OpenJDK 11's duplicate callback.
- Schema validation (`DocumentBuilder`, `Validator`, `ValidatorHandler`): diagnostic wording, diagnostic count per violation, callback timing, locations (which entity expansion can affect), and exception causes may differ from OpenJDK; `Validator.validate` and `ValidatorHandler` buffer input (`ValidatorHandler` retains the event tree until document completion) and deliver SAX and StAX output after validation.
- `DocumentBuilder` and SAX do not open external system IDs or trigger host fetches automatically when `EntityResolver`/`EntityResolver2` is absent or returns `null`, leaving external subsets unloaded; in SAX, external entity character callbacks may also differ from OpenJDK.
- Entity expansion is bounded by fixed runtime limits of 64 nested references, 64,000 references, and 16 MiB of cumulative replacement text (applied across internal and external subsets for general and parameter entities, and per internal subset for default/fixed attribute expansion shared by DOM, synchronous LS, and validating SAX CDATA attributes, which also rejects external references without fetching them); resolver-supplied character and byte streams share a 16 MiB per-parse limit (counting character input as UTF-16).
- `DocumentBuilder` expands entity content before building the DOM tree, so resolver callbacks may run before `fastxml` reports an earlier document syntax error.
- During DOM copy `UserDataHandler` callbacks, editing a nonempty shared child list and subsequent mutations of children whose owner changed while still linked to the source remain unverified.
- `DOMImplementationRegistry`: does not discover providers from the system property or service descriptors.
- `DOMImplementationLS`: local file access uses the filesystem mounts; decoding can read ahead, so the exact number of bytes consumed can differ from OpenJDK; close failures retain the Java exception directly while OpenJDK wraps them in an internal Xerces exception; HTTP PUT serialization sets PUT without reading the response; and full schema validation is incomplete.
- `Validator.validate` (`DOMResult`): for an explicit `xs:ID` attribute, returns an ID attribute for both a fresh result and a separate destination document (ID lookup succeeds in the fresh result and fails in the separate destination document), whereas OpenJDK 8, 11, 17, 21, and 25 raise `NOT_FOUND_ERR` in both cases.
- `Validator.validate` (`XMLEventReader`): on a nested element, advances the event reader to the next sibling where tested OpenJDK versions (8, 11, 17, 21, 25) threw `SAXException`.
- `SchemaFactory` and `Validator`: automatic retrieval of missing schema dependencies is unsupported, the `EntityResolver2` adapter for `LSResourceResolver` does not fetch missing resources, and secure-processing or external-access options do not enable external downloads or replace the runtime's fixed entity limits.
- `SchemaFactory` provider selection: named provider selection uses the build-time class set; a custom class loader cannot load a new implementation at runtime.
- SAX: XML Schema validation configured directly on the SAX parser and diagnostic localization remain incomplete; `fastxml` checks namespace well-formedness in both namespace modes.
- EBCDIC XML encoding (`CP037`, `CP500`, `CP1047`): support is local to XML byte input in SAX and StAX.
- StAX (`XMLInputFactory` / `XMLStreamReader`): byte offsets, relative system ID resolution, DTD and entity events, and additional factory properties are in progress.
- StAX (`StreamSource`): a system ID alone is insufficient; input must be backed by bytes or characters.
- StAX (`XMLEventReader`): `XMLReporter` and `XMLResolver` settings are retained on the reader, but parser warnings and external entities do not invoke them yet.
- StAX (`XMLOutputFactory`): creating stream or event writers from a `StreamResult` with a system ID alone is unsupported (requires a `Writer` or `OutputStream`); automatic namespace repair, namespace context lookup, and translation of underlying write failures to `XMLStreamException` remain incomplete.
- XSLT (`TransformerFactory`): file access uses guest mounts and the factory's external stylesheet policy; mounted JAR and HTTP resource reads are subject to JAXP and runtime permissions; remote JARs remain disabled even when JAXP allows HTTP; and some complex match patterns remain in progress.

## Cryptography and TLS in binary archives

- Built-in `Sasl`: limited to `EXTERNAL`, `PLAIN`, and `CRAM-MD5` on clients and `CRAM-MD5` on servers; `jdk.sasl.disabledMechanisms` is read only on the first call to the built-in factories or factory enumeration and must be set beforehand.
- JGSS input: only initial context token header framing is checked (`DEFECTIVE_TOKEN` / `BAD_MECH`); a recognized header does not establish a security context, and credential acquisition, authenticated exchange, and message protection remain unimplemented.
- Kerberos keytabs: only a subset of Kerberos configuration (`[libdefaults]` settings `default_keytab_name` and `allow_weak_crypto`, explicit file paths, and `user.home/krb5.keytab`) is supported, resolved within WASI guest mounts.
- `KeyTab.getKeys`: retains no key cache and reads the current file on each call; if reading or parsing fails, it returns an empty result even after a prior successful read, intentionally differing from the Java 25 fallback recommendation (updates must be installed by atomically replacing the file).
- OpenSSL build requirement: building the CLI requires development headers and libraries for OpenSSL 1.1.1 or later.
- `javax.crypto.Cipher` and `SecretKeyFactory`: built-in cipher support is limited to AES (ECB and CBC with `NoPadding` or `PKCS5Padding`; CTR, CFB, CFB8, OFB, and GCM with `NoPadding`) and explicitly constructed `NullCipher`; third-party `Cipher` providers remain unsupported, and `SecretKeyFactory` support (DES, DESede, PBE, PBKDF2) does not imply cipher support.
- `KeyAgreement`: selects a service on lookup; key-dependent deferred selection and built-in key agreement algorithms remain unsupported.
- JSSE handshake listeners: run synchronously in the guest.
- Native `KeyManagerFactory`: requires a key store and password; loading multiple key stores through `KeyStoreBuilderParameters` is not yet supported.
- `SSLContext`: built-in client and server engines support only TLS 1.2 and 1.3; enabled and supported cipher suites reflect the platform OpenSSL provider, and default trust verification (`SSLContext.getDefault()`, `getInstance("Default")`, or a `null` trust manager array) verifies peers against the platform OpenSSL trust store.
- `HttpClient` `SSLParameters`: omits the signature scheme and named group arrays.
- `AlgorithmConstraints` callbacks in compiled archives: older Wasm artifacts must be recompiled to export and enable the constraint callbacks for `HttpClient` and TLS key/certificate checks.
- `AlgorithmConstraints` for TLS: signature key type checks pass `null`; certificate signatures other than RSASSA-PSS pass `null` parameters; hybrid key shares are outside the `SSLEngine` ephemeral key share check; and TLS 1.2 DHE clients compare the peer's modulus and generator against allowed groups before publishing a new session, which can reject a peer that OpenJDK accepts when advertised parameters are filtered while all public keys are allowed.
- `AlgorithmConstraints` on constrained `SSLSocket` (TLS 1.2 sockets and TLS client connections) and `HttpClient`: the key check runs after OpenSSL finishes negotiation and before publishing the session or sending application data, so the remote peer may observe a completed handshake followed by a closed connection.
- `CertPathTrustManagerParameters` PKIX builder: candidate path search stops after 100,000 search steps, and callback counts and candidate ordering can differ from OpenJDK.
- TLS 1.2 server certificate signature check: with OpenSSL 3.0.13, a javawc server rejects a handshake where an OpenJDK 25 client offers only RSA-PSS SHA-256 against a self-signed `SHA384withRSA` certificate, whereas an OpenJDK server/client accepts it.
- `SNIHostName.createSNIMatcher`: handles whole-name patterns and internationalized names using the Rust regex engine; full Java `Pattern` syntax is in progress.
- `getHandshakeSession()` during TLS 1.2 ALPN selection: OpenSSL runs the TLS 1.2 ALPN callback earlier in the handshake than OpenJDK, so the cipher suite remains unset until OpenSSL selects one if several suites are possible at that point.
- `CertPathValidator` (`PKIX`): network revocation retrieval and indirect and delta CRLs are in progress.
- `X509ExtendedKeyManager` / `X509KeyManager`: opaque provider keys are in progress.
- `Socket.bind`: a null bind address currently selects the IPv4 wildcard, and explicit binds require a matching peer address family.
- `SSLSocketFactory`: nested TLS and adapters for custom socket transports are in progress.
- TLS maximum packet size (`HttpClient`, `SSLEngine`, `SSLSocket`): a nonzero limit reserves 85 bytes for record overhead before cipher negotiation and clamps the plaintext fragment to 512–16,384 bytes; very small limits are best effort, and record boundaries can differ from OpenJDK.
- DTLS is not implemented (the `SSLParameters` retransmission preference applies only to DTLS).
- `Security` providers: the built-in provider set is smaller than OpenJDK's, and native engines do not all consult the deployment's provider list when choosing a default implementation.
- Native XML signing and `XMLSignatureFactory`: arbitrary XML object marshaling and custom URI dereferencer dispatch are not yet supported; creating a parameter object does not guarantee execution-time support for the transform or signature, and external references, additional transforms, and custom XML structures in `KeyInfo` are in progress.
- `BigInteger` primality: for candidates of 100 bits or more, OpenSSL performs the additional primality check where OpenJDK uses a Lucas test; `isProbablePrime` uses OpenSSL's default test strength for every positive certainty, and `nextProbablePrime` also uses OpenSSL, so probabilistic decisions can differ from OpenJDK's.
- `BigInteger.parallelMultiply` (Java 21 and 25): uses the OpenSSL multiplication path without scheduling additional tasks.
- JNDI / LDAP: there is no built-in LDAP network client or StartTLS provider, full directory continuation support remains pending, and naming provider lookup remains in progress.

## JDBC

- Complete database access is in progress.

### Disconnected row sets

- `WebRowSet` XML: stages documents in memory, rejects DTDs, and does not load remote schemas.
- `WebRowSet` XML reader: resolves classes using the bootstrap loader and rejects application-only classes with `SQLException`.
- Disconnected row set connection lookup: JNDI data sources are unsupported.

## Preferences

- `Preferences` paths resolve inside WASI mounts; when the corresponding home property is absent, relative paths resolve under a mounted guest working directory, and without an accessible location the tree stays in memory.
- `Preferences` XML import uses the standard DTD locally and rejects custom DTDs and internal subsets.
- `Preferences` XML parse errors do not reproduce the JDK parser's detailed messages or source positions.

## Files in WASI mounts

- `java.io.File` and default `java.nio.file` operations use Unix-style guest paths (with relative paths defaulting to `/`) and are confined to preopened WASI directories; `File.getCanonicalPath()` and `getCanonicalFile()` resolve guest paths and throw `IOException` if a symlink escapes a preopened directory.
- The guest `java.home` property grants no filesystem access; lookups using it (such as Kerberos configuration or fallback system preferences, which may create `.systemPrefs`) remain restricted to ordinary WASI preopen grants.
- `FileSystem.getFileStores()` exposes one store per distinct WASI preopen mount and is empty when no directories are preopened.
- Default-provider permission and capacity queries, `Path.toRealPath`, `Files.getFileStore`, `Files.getOwner`/`setOwner`, `PosixFileAttributes`/`PosixFileAttributeView`, `DosFileAttributeView`, `UserDefinedFileAttributeView`, `Files.move`, and `Files.copy` are limited to Linux hosts within WASI preopens; `DosFileAttributeView` requires host filesystem support for `user.DOSATTRIB` extended attributes, and `Files.setOwner` requires write access to the preopen and host OS permission.
- On Linux, the default provider returns `null` for `AclFileAttributeView` and the file store reports no ACL support; ACL views require a custom provider.
- `WatchService` and `Path.register` are supported only on Linux (via inotify on descriptors within WASI preopens), leaving other host platforms unsupported; empty waits yield in 1 ms intervals, and on profile 25 only newly compiled Wasm reads `jdk.nio.file.WatchService.maxEventsPerPoll` on first key registration, while previously compiled Wasm retains the default limit of `512` events before reporting `OVERFLOW`.
- `FileSystem.getPathMatcher()` regex matching uses Rust-compatible regular expressions.
- The read-only JRT provider (Java 11+) resolves paths only against the application's virtual resource table (`/modules/...`, even on Java 11) without searching the host JDK or loading another runtime image from `java.home`; virtual resources have no host image timestamps or compressed image entries (timestamps use the Unix epoch, `compressedSize` is `0`, and file keys use canonical virtual names).
- `FileSystem.getUserPrincipalLookupService()`, `Files.getOwner`, and POSIX group resolution do not query the host account database; named principals (unlike numeric IDs and `OWNER@`, `GROUP@`, `EVERYONE@`) resolve only from the guest's `/etc/passwd` and `/etc/group` within WASI mounts, falling back to numeric IDs when unmapped, and previously compiled Wasm using the original owner and group imports lacks the `file-principal-set` distinction between unmapped IDs and permission errors.
- ZipFS mounts are read-only and restricted to existing local ZIP and JAR files under WASI directory permissions (remote JARs, archive creation, and writes are unsupported); on the Java 8 profile, ZipFS omits OpenJDK 8u514's extra diagnostic stack trace on invalid `encoding` options, permits backward seeking on entry channels unlike OpenJDK 8, and double-quotes archive URIs so archive names containing spaces can cause `Paths.get` to throw `FileSystemNotFoundException`.
- `Files.probeContentType` accesses the guest's `user.home/.mime.types` only through WASI preopens; on Linux Java 8 targets, optional `libgio-2.0.so.0` probing applies only to existing regular files under WASI preopens, passes only the basename and up to 16 KiB of data, and depends on the installed MIME database (falling back to extension tables if unavailable).
- `Class.getProtectionDomain()` / `CodeSource`: application classes use logical `javawc:` locations; timestamp authority processing, code source URL stream handlers, and Java permission policies remain in progress.
- `java.security.Provider`: discovery of built-in providers and registration through legacy property strings remain in progress.
- `Calendar.Builder` (Buddhist and Japanese calendars): historical era boundaries, era-specific field limits, and arithmetic still need work.
- `Calendar` subclasses and built-in instances: factory-created built-in instances keep field and flag arrays in native storage; reflective access to that storage and subclasses that replace the arrays with `null` or change their length remain unverified.
- `Calendar.getDisplayName` and `getDisplayNames`: the concrete map class and iteration order can differ from OpenJDK.
- `Year`, `YearMonth`, and `MonthDay`: support for custom formatters and temporal queries remains incomplete.
- `ZoneId.getDisplayName`: bundled name tables cover 25 locale tags per release using generic names for six text styles; missing languages fall back to English, and offsets and zones without a matching name use the ID.
- `ZoneRules`: `getStandardOffset`, `getDaylightSavings`, and `isDaylightSavings` estimate the standard offset from nearby seasonal transitions in TZif data, so historical changes to the base offset can differ from OpenJDK.
- Time-zone database and custom zone providers: bundled time-zone database revisions may differ from the installed JDK; provider registration is explicit, while service discovery and some custom-zone conversions remain open.
- `HijrahDate` / `HijrahChronology`: separately configured variants are unsupported; only the default Umm al-Qura calendar (AH 1300–1600) is supported.
- `DateTimeFormatter`: long time-zone names remain incomplete; `formatTo` buffers formatted text before writing to the `Appendable` (leaving a destination `StringBuilder` unchanged on failure instead of a partial prefix); partial-date `DateTimeException` field-name order can differ from OpenJDK's map iteration order; and `parse` with application-defined `Chronology` providers uses the JDK 21 cause message when parsing text fields across all target JDK profiles.
- `ConstantDescs` and boxed constant descriptor values: bootstrap method handles, dynamic `null` and boolean constants, and boxed types requiring dynamic constant descriptors (other than `int`, `long`, `float`, `double`, and `String`) remain unsupported.
- Class-File API (`CodeBuilder`): class generation and modification remain in progress.

## Java compiler APIs

- Annotation processing: archive conversion never starts annotation processors; automatic compiler rounds and all diagnostic warnings are not covered, and integration of language model objects into annotation processing remains in progress.
- `JavaCompiler.run` and `JavaCompiler.getTask`: dependency JARs (`run`) and classfile output require WASI preopened directories (unless `getTask` uses a supplied file manager's class output streams); input lookup through custom file managers, annotation processing, and full language and platform API coverage are in progress.
- `StandardJavaFileManager`: limited to supported `Path` objects and WASI preopened directories; `SYSTEM_MODULES` (`jrt:` URIs on Java 11+) serves module descriptors and virtual classfiles only for registered runtime classes.
- Standard types and platform metadata: full generic signatures, standard API coverage in Rust runtime declarations, and complete platform type metadata are in progress.
- Named module compilation (Java 11+): multiple source modules in one task are in progress (only a single named module per task is compiled).
- Repeatable annotations: JavaWC reports a compile error when a single repeatable annotation is used alongside multiple explicit annotations of its container (as required by the JLS), whereas OpenJDK 25.0.2 accepted this combination.
- Type-use annotations: reflection through `AnnotatedType` is in progress.
- Intersection-type casts: serialization and deserialization of lambdas and method references cast to an intersection are in progress.
- `var` local declarations (Java 11+): type inference covers only supported standalone initializers in blocks and basic `for` loops; generic inference is in progress.
- Definite assignment: tracking across exception handlers is limited to supported exception handlers.
- Conditional operator (`? :`): full intersection-type inference and functional-interface specificity are in progress.
- Compound assignments: compound assignments to type variables are in progress.
- Generics: full checking of type argument bounds and capture conversion is in progress; for generic method and constructor calls, anonymous class creation, inference across interdependent arguments, and full least upper bounds also remain in progress.
- Method references and functional expressions: generic abstract methods and full overload specificity remain in progress.
- Lambda expressions: full definite assignment and overload inference remain in progress.
- Compact source files: implicit classes get file-derived binary names and can only be looked up by binary name.
- Member and inner classes: parameterized enclosing types remain in progress.
- Type-name resolution: automatic modules, full type checking, and annotation processing remain in progress.
- Field binding: expression attribution and constant folding remain in progress.
- Method binding: generic inference and target typing of poly expressions remain in progress.
- Constructor binding: complete constructor body validation remains in progress.
- Exception checking: coverage of platform method declarations and generic exception inference is in progress.
- Records: propagation of record-component annotations remains in progress.
- Pattern matching and switch exhaustiveness: generic hierarchy exhaustiveness remains in progress.
- Blocking channel and `Files` adapter interruption: cross-thread interruption covers cooperative guest waits only.
- `File.list`, `File.listFiles`, `FileOutputStream`, and `PrintStream` (`String` and `File` constructors): restricted to the WASI directory capabilities of the store.

## Formatting and localization

- `Formatter`: date and time conversions remain in progress.
- `java.locale.providers`: provider priorities after `CLDR`, parent-locale lookup, and combined available-locale lists remain in progress.
- `Collator`: custom rule strings and element iterators remain in progress.
- `java.util.logging`: file handlers append and rotate within WASI preopened directories; custom log managers and some configuration properties remain unsupported.
- Command-line argument parsing (Java 21 and 25 tool launcher): argument files expand through WASI preopened directories.
- `ResourceBundle` reloading: the embedded archive retains the contents selected at compile time.
- `ResourceBundleControlProvider` (Java 8): loading Java 8 installed extensions remains unsupported.
- `ResourceBundle` cache: concurrent or recursive candidate construction runs under the cooperative scheduler; concurrent publication across multiple CPUs remains unverified.
- `ResourceBundle`: direct lookup of JDK-internal bundles remains incomplete.
- `Properties`: the separate object-stream format is in progress.
- `Map.of`, `Map.ofEntries`, and `Map.copyOf`: Java object serialization is in progress.
- Array identity hashes: can collide for arrays of the same length.

## jdk.unsupported

- `com.sun.nio.file`: Linux watch registration rejects recursive `FILE_TREE` registration.
- `sun.misc.Signal`: uses Linux guest signal numbers and cooperative scheduling (one guest daemon per handled `raise`), and does not send or intercept host OS signals, coalesce pending signals, or model all of HotSpot's reserved signals.
- `Unsafe` layout and memory model: layout constants describe a 64-bit guest with compressed references; non-aligned numeric views use little-endian byte offsets into primitive array storage; instance and static field offsets are opaque tokens scoped to the singleton; fences rely on cooperative guest scheduling (cross-thread memory ordering is not established).
- `Unsafe.shouldBeInitialized` (Java 8, 11, 17, 21): only tracks guest initialization state for linked application classes and returns `false` for primitives, arrays, and runtime types without guest initialization state.
- `Unsafe` off-heap memory (`allocateMemory`, `reallocateMemory`, `freeMemory`): operates on WasmGC byte arrays limited to signed 32-bit lengths, checks guest addresses against live allocations before use, does not expose host pointers, and does not treat mapped regions or direct buffers outside the arena registry as general-purpose `Unsafe` addresses.
- `Unsafe.invokeCleaner`: when detaching an owning direct buffer, outstanding views retain their storage until collection and immediate OS unmapping is not guaranteed.
- `Unsafe.allocateInstance`: availability for runtime-defined and platform classes depends on linked metadata (missing class indices follow the instantiation failure path).
- `sun.reflect.ReflectionFactory.newConstructorForSerialization`: only supports linked application classes; runtime-defined classes and platform classes beyond `Object` are outside this path.
- `sun.reflect.ReflectionFactory.defaultReadObjectForSerialization` and `defaultWriteObjectForSerialization` (Java 25 target): do not cover runtime-defined or platform classes.
