# JavaWC compatibility and API support

This document covers Java SE and Jakarta API declarations, differences from
OpenJDK and Jakarta specifications, and limitations of archive conversion,
WasmGC and WASI. See the [CLI reference](../README.md#javawc-cli-arguments)
for usage and [OpenJDK issues](ISSUES_OpenJDK.md) for behavior reproduced
on OpenJDK itself.

- **Older vs. newer JDK acceptance**: When an older JDK rejects an input and a later JDK processes it successfully with the same API, javawc may also accept that input for older targets. This does not apply when both releases succeed with different results.

## Topics

- [API support](#api-support)
  - [Java SE and Jakarta packages](#java-se-and-jakarta-packages)
  - [JDK compatibility extensions](#jdk-compatibility-extensions)
- [API inventories](#api-inventories)
- [Tomcat context settings](#tomcat-context-settings)
- [REST resource dispatch](#rest-resource-dispatch)
- [RMI](#rmi)
  - [Local JMX and OpenTelemetry](#local-jmx-and-opentelemetry)
- [Browser display](#browser-display)
- [Headless AWT](#headless-awt)
  - [Fonts and Java2D](#fonts-and-java2d)
- [Headless printing and sound](#headless-printing-and-sound)
- [JAR and WAR loading](#jar-and-war-loading)
- [Run an application from a binary archive](#run-an-application-from-a-binary-archive)
  - [Wasm scripts](#wasm-scripts)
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

## API support

Each count shows **matching declarations / reference declarations** in the
runtime's virtual classfiles. A dash means the reference declares no members
in that category. Matching all declarations does not guarantee matching behavior.
See [Topics](#topics) for known differences and limitations.

**Preview APIs** are outside the compatibility target for releases where
they are in preview. The Java 25 inventory includes the final versions of
`java.lang.foreign` and `java.lang.ScopedValue`. This policy leaves the
existing language preview switches unchanged.

**Current exclusions from the Java SE inventory** include `javax.swing`,
`java.awt.datatransfer`, `java.awt.desktop`, `java.awt.dnd`, `java.awt.event`,
`java.awt.im` and all their subpackages. The Java SE counts exclude these
packages, desktop controls, windowing types and desktop operations on
`Toolkit`, `GraphicsDevice` and `GraphicsConfiguration`.

The [headless desktop stubs](#headless-awt) for
`java.awt.desktop` are available from Java 9 and remain outside the inventory.
Their concrete operations throw `UnsupportedOperationException`.

The inventory includes [RMI](#rmi). JavaWC supports local
RMI identifiers, leases, exceptions, explicit and dynamic stubs,
`MarshalledObject`, `javax.rmi.ssl` socket factories, local JMX server management, and
[OpenTelemetry context, W3C propagation, no-op metrics and logs](#local-jmx-and-opentelemetry).
JRMP clients can manage registry references and call external services through
remote interfaces packaged with the client. Clients can pass existing service
proxies as arguments and receive them in return values. Wasmtime builds multi-interface
proxies on demand. Remote JMX and telemetry export remain pending.

See [browser sessions](../README.md#serve-a-browser-session) for the current
limits of interactive AWT during migration to the Rust runtime.
Headless rendering, image processing, fonts, print output and JavaBeans
remain in scope. See [Headless AWT](#headless-awt)
for the boundaries and [the inventory](JAVA_SE_25.md) for counting rules.

The references are [OpenJDK 25](JAVA_SE_25.md) and Jakarta Servlet 6.1, Annotations 3.0,
Dependency Injection 2.0, JSON Processing 2.1, CDI 4.1, Validation 3.1, Tags 3.0,
EL 6.0, Pages 4.0, Transactions 2.0, WebSocket 2.2, XML Binding 4.0,
Authentication 3.1 and RESTful Web Services 4.0. The CDI counts
include the full API. JavaWC targets CDI Lite. For Servlet archives that
select alternatives in `beans.xml`, use
`javawc-cli compile --cdi-xml-alternatives app.war -o app.wasm`.
This enables XML class and stereotype selections per bean archive.

Every registered `jakarta.*` runtime type also accepts its `javax.*` name
by default. Both names resolve to the same class. For additional Jakarta
types in the archive, JavaWC infers aliases unless a legacy class or Java SE
package takes precedence. See [namespace compatibility](#jakarta-namespace-compatibility).
Use `--disable-javax-to-jakarta` to disable this mapping when compiling or running
an archive. Java SE packages such as `javax.crypto` retain their original names.

### Java SE and Jakarta packages

<!-- api-support:start -->

| Package | Types | Methods + constructors | Fields | Runtime notes |
|---|---:|---:|---:|---|
| **Java SE 25 total** | 3,007/3,120 | 25,849/27,569 | 5,197/5,429 | 158/158 packages have at least one matching type. |
| **Jakarta total** | 905/905 | 4,797/4,797 | 543/543 | 63/63 packages have at least one matching type. |
| `jakarta.annotation` | 9/9 | 14/14 | 2/2 | Lifecycle callbacks run in the embedded container. |
| `jakarta.annotation.security` | 5/5 | 3/3 | — | Role checks use the deployment's configured realm. |
| `jakarta.annotation.sql` | 2/2 | 19/19 | — |  |
| `jakarta.decorator` | 2/2 | — | — | Concrete decorators on CDI interface injection sites. Injection and `BeanManager.resolveDecorators` share priority and `beans.xml` ordering. |
| `jakarta.el` | 36/36 | 227/227 | — | `ELManager`, `StandardELContext`, imports, bean names and properties, static fields, listeners, lambda expressions, type converters, method metadata, exceptions, and array, list, map, Optional, record, resource bundle and composite resolvers. JSP compilation folds constant expressions. The runtime parses dynamic value and method expressions for `ELProcessor` and `ExpressionFactory`. |
| `jakarta.enterprise.context` | 22/22 | 38/38 | 17/17 | WAR conversations are isolated by HTTP session and retained across async dispatch. |
| `jakarta.enterprise.context.control` | 2/2 | 2/2 | — | Manual activation tracks the Java thread and owning controller. |
| `jakarta.enterprise.context.spi` | 4/4 | 9/9 | — | WAR contexts share storage and destruction callbacks with injected proxies. Portable extensions register contexts with `AfterBeanDiscovery.addContext`. Managed beans and producers use the active custom pseudo-scope at injection or lookup. Custom normal-scope proxies select the active context on each method call. Explicit proxy destruction delegates to `AlterableContext`. Custom passivating scopes check managed beans, dependencies and producer results. Object streams reconnect normal-scope client proxies within a deployment. Automatic context persistence remains unsupported. Application-defined `Contextual` keys use Java equality or a passivation ID. Manager-created contexts release dependents obtained via `getInjectableReference`, including lazy provider lookups. |
| `jakarta.enterprise.event` | 10/10 | 27/27 | 7/7 | WAR-local observers support repeatable qualifiers and `EventMetadata`. The linker resolves generic event types across class and interface hierarchies and for `Event.select(TypeLiteral)`. Async notification can run inline when the host cannot schedule workers. |
| `jakarta.enterprise.inject` | 29/29 | 52/52 | 7/7 | Lazy WAR lookup supports repeatable qualifiers, `@Typed` and `Instance.select(TypeLiteral)` for parameterized bean and producer types. Chained selections check qualifier conflicts, reapply alternative priorities and expose the selected type and qualifiers through `InjectionPoint`. XML alternatives are opt-in per deployment. Explicit destruction releases dependent objects, producer arguments and the current instance behind a normal-scope proxy. |
| `jakarta.enterprise.inject.build.compatible.spi` | 36/36 | 270/270 | — | The WAR compiler honors `@SkipIfPortableExtensionPresent` and runs `@Discovery`, `@Enhancement`, `@Registration`, `@Synthesis` and `@Validation` in an isolated Wasmtime store. Enhancements configure classes, inherited and declared members, and parameters per selected bean. Supports `ScannedClasses`, `Messages`, partial `MetaAnnotations` and marker annotations via `addAnnotation(Class)`. Registration exposes partial `BeanInfo`, `ObserverInfo` and `InterceptorInfo`. CDI class beans support `@AroundConstruct`, `@AroundInvoke`, repeatable bindings, runtime binding lookup and lifecycle interception (`@PostConstruct`, `@PreDestroy`). Synthetic beans support class-based types, marker qualifiers, creators and disposers. Both callbacks receive string, boolean, int, long, double and class parameters. Synthetic observers share event matching and priority ordering with ordinary observers. Event metadata exposes the runtime class, qualifiers and original injection point across selection and asynchronous delivery. |
| `jakarta.enterprise.inject.literal` | 4/4 | 5/5 | 4/4 |  |
| `jakarta.enterprise.inject.se` | 2/2 | 22/22 | — | Service discovery uses the application archive. A container provider is required. |
| `jakarta.enterprise.inject.spi` | 54/54 | 213/213 | 14/14 | CDI subclasses share provider state. `BeforeBeanDiscovery.addScope` updates manager queries at startup. WAR injection follows constant registrations through locals, statically bound helpers in the same class and constant branches. WAR handles expose bean attributes, injection points and passivation IDs. Managed beans and producer methods can inject their own `Bean<T>` metadata. Object streams restore these references by archive and bean ID, and reconnect injected managers to their archive. Dependent beans and producers retain injection metadata across direct injection, lazy selection and `BeanManager.getInjectableReference`. `BeanManager` resolves managed and producer beans by ID. `BeanManager` creates annotated views, derives class and producer attributes and validates scopes, `@Typed` entries and injection points without instantiating beans. Bean and event matching use linked generic signatures and wildcard bounds. `createBean` supports injection targets and producer factories without registering the resulting beans. Standalone producer factories track dependent receivers separately from injected arguments. WAR injection targets use linked class hierarchy order for injection and lifecycle callbacks on application-created instances. `Unmanaged` uses the supplied manager. WARs can resolve observers and interceptors. Direct SPI calls chain inherited interceptor callbacks. Injected `BeanManager` and `BeanContainer` support lookup, resolution, annotation role queries, built-in scope contexts, dependent references and events. `BeanManager` ignores `@Nonbinding` in comparisons and hashes. Its stereotype and interceptor binding definitions include extension markers while Java reflection retains the original declarations. Portable extensions receive five startup and shutdown phases and filtered notifications for annotated types, injection points, injection targets, producers, bean attributes and bean registration. Extensions can retain injection targets and producers for later use. Producers obtained from `ProcessProducer` call linked `@Disposes` methods. `ProcessProducer.setProducer` overrides production and disposal for a linked declaration. `ProcessInjectionTarget.setInjectionTarget` replaces managed bean lifecycle callbacks within the original scope. `Bean.getInjectionPoints()` reflects replacements immediately. `ProcessInjectionPoint.setInjectionPoint` redirects individual linked injection sites through the manager using replacement types and qualifiers. Portable injection point observers can repair missing or ambiguous direct dependencies before startup validation. |
| `jakarta.enterprise.inject.spi.configurator` | 11/11 | 106/106 | — | `ProcessProducer.configureProducer` supplies `produceWith` and `disposeWith` callbacks per observer. Unchanged operations delegate to the previous producer. `configureInjectionPoint` supports all eight configurator methods. The runtime publishes the updated injection point when the observer returns. |
| `jakarta.enterprise.invoke` | 2/2 | 4/4 | — | Applications supply invoker implementations. |
| `jakarta.enterprise.lang.model` | 4/4 | 49/49 | 14/14 | Default methods use the extension’s annotation and type views. |
| `jakarta.enterprise.lang.model.declarations` | 8/8 | 78/78 | 6/6 |  |
| `jakarta.enterprise.lang.model.types` | 10/10 | 57/57 | 15/15 |  |
| `jakarta.enterprise.util` | 4/4 | 12/12 | 1/1 | WasmGC literals use runtime annotation metadata and class-file generic signatures. |
| `jakarta.inject` | 6/6 | 2/2 | — | The compiler links injection points across WAR classes and libraries. CDI providers report missing or ambiguous beans at `get()`. |
| `jakarta.json` | 23/23 | 192/192 | 22/22 | The Rust runtime uses `sonic-rs` and preserves JSON number text. |
| `jakarta.json.spi` | 1/1 | 35/35 | 1/1 | The built-in provider can be replaced through `ServiceLoader`. |
| `jakarta.json.stream` | 9/9 | 69/69 | 11/11 | The parser uses `sonic-rs` for JSON values. |
| `jakarta.security.auth.message` | 9/9 | 26/26 | 8/8 | Message policies preserve array component types and application-defined targets. Default responses reuse the same `AuthStatus` objects as static field reads. |
| `jakarta.security.auth.message.callback` | 14/14 | 42/42 | — | Key and certificate callbacks retain Java object identity. Caller and group principal callbacks share the JAAS subject. Password validation copies the input and clears the stored array in place. |
| `jakarta.security.auth.message.config` | 9/9 | 28/28 | 1/1 | An explicit factory takes precedence over the Java security property. Application factories own registrations and listener notifications. |
| `jakarta.security.auth.message.module` | 2/2 | 4/4 | — | Applications can invoke their own client and server modules. Servlet container dispatch is pending. |
| `jakarta.servlet` | 45/45 | 378/378 | 36/36 | Embedded Servlet 6.1 container for core Wasm and WASI HTTP. Static files and context lookups share the target OpenJDK MIME defaults and Web fallbacks. JSP pages compile at build time with EL collection literals, assignments, immediate and stored lambdas, JSTL `c:out`, nested `c:if` and `c:choose`, and 16 JSTL functions, including array joins and collection lengths. Scriptlets and custom tags have partial support. |
| `jakarta.servlet.annotation` | 11/11 | 43/43 | 4/4 | Deployment annotations are scanned at compile time. |
| `jakarta.servlet.descriptor` | 3/3 | 17/17 | — |  |
| `jakarta.servlet.http` | 22/22 | 224/224 | 55/55 | The host manages sessions and HTTP transport. TLS uses OpenSSL. WARs support [Tomcat context settings](#tomcat-context-settings) for redirects and session cookies. |
| `jakarta.servlet.jsp` | 12/12 | 94/94 | 18/18 | JSP pages compile at build time. The runtime provides a per-deployment factory, scoped page contexts and UTF-16 output buffers. [JSP runtime limits](#jsp-runtime-factory) |
| `jakarta.servlet.jsp.el` | 4/4 | 24/24 | — | Generated pages share live implicit maps with custom tags. [Resolver limits](#jsp-runtime-factory) |
| `jakarta.servlet.jsp.jstl.core` | 8/8 | 70/70 | 21/21 | Deferred loop values delegate indexed access to EL and retain cursors for iteration. |
| `jakarta.servlet.jsp.jstl.fmt` | 2/2 | 10/10 | — | LocaleSupport uses resource bundles from the deployment. |
| `jakarta.servlet.jsp.jstl.sql` | 3/3 | 9/9 | — |  |
| `jakarta.servlet.jsp.jstl.tlv` | 2/2 | 6/6 | — | Both validators read PageData through StAX. [Translation limits](#jsp-runtime-factory) |
| `jakarta.servlet.jsp.tagext` | 26/26 | 160/160 | 28/28 | Generated pages supply per-site JSP IDs. Tag metadata supports application validation callbacks. [Coverage and limits](#jsp-runtime-factory) |
| `jakarta.transaction` | 19/19 | 56/56 | 17/17 | JNDI and CDI access, timeouts, synchronization and one-phase commit for one XA resource. No distributed recovery or CDI transaction interceptor. |
| `jakarta.validation` | 52/52 | 185/185 | 11/11 | [Built-in bean validation](#jakarta-validation) for classes, fields, getters, groups, nested beans, container elements and composed or custom constraints. Supports CDI injection, automatic REST checks, XML bootstrap settings and configuration of clocks, message interpolators, value extractors, parameter names and factories for custom constraint validators. Partial coverage. |
| `jakarta.validation.bootstrap` | 2/2 | 4/4 | — | Application resolvers and archive providers take precedence over the built-in provider. |
| `jakarta.validation.constraints` | 45/45 | 105/105 | 7/7 | Standard annotations and repeatable containers. |
| `jakarta.validation.constraintvalidation` | 2/2 | 3/3 | 2/2 |  |
| `jakarta.validation.executable` | 3/3 | 7/7 | 6/6 | [Explicit method and constructor validation](#jakarta-validation). REST routes invoke validation automatically. Ordinary CDI method interception remains unsupported. |
| `jakarta.validation.groups` | 3/3 | 3/3 | — | Group conversion metadata. |
| `jakarta.validation.metadata` | 18/18 | 53/53 | 7/7 | [Constraint searches and executable metadata](#jakarta-validation). Partial behavior. |
| `jakarta.validation.spi` | 3/3 | 14/14 | — | [Provider selection](#jakarta-validation) uses the deployment service loader. |
| `jakarta.validation.valueextraction` | 9/9 | 14/14 | — | Built-in extractors, unwrapping and custom extractors registered via services, `Configuration` or `ValidatorContext`. Partial coverage. |
| `jakarta.websocket` | 42/42 | 144/144 | 16/16 | Client configuration, close codes, send results and provider lookup. Connections require an application provider. |
| `jakarta.websocket.server` | 8/8 | 37/37 | 4/4 | Endpoint configuration, negotiation and instantiation. HTTP upgrade and frame dispatch are pending. |
| `jakarta.ws.rs` | 45/45 | 179/179 | 25/25 | REST exceptions preserve responses and causes. SeBootstrap forwards to an explicitly installed RuntimeDelegate. [WAR dispatch](#rest-resource-dispatch) selects methods by `@Consumes` and `@Produces` for the same path and verb. Supports multiple path variables, embedded captures and a subset of regular expressions. Discovers inherited and default methods. Resolves REST annotations across overrides, including generic and covariant bridges. Binds path, matrix, query, header, cookie and URL-encoded form values to strings, primitives, boxed types, enums and classes with string factories or constructors. Binds repeated values to unmodifiable List, Set and SortedSet views. Injects resource and nested `@BeanParam` values through public constructors, fields and setters. Handles string, byte array and JSON-P bodies. Forwards Response and WebApplicationException results to the servlet response. Validates constrained resources, arguments and return values. |
| `jakarta.ws.rs.client` | 17/17 | 261/261 | 1/1 | ClientBuilder loads application providers through system properties or ServiceLoader. Transport requires an application provider. |
| `jakarta.ws.rs.container` | 13/13 | 83/83 | 1/1 | Application filters and callbacks can be invoked directly. Automatic WAR filter registration remains open. |
| `jakarta.ws.rs.core` | 42/42 | 452/452 | 127/127 | In-memory response builders, media types, forms, multivalued maps and generic type capture. URI templates, typed cookies and links use Rust header and URI helpers. Input stream handling remains incomplete. |
| `jakarta.ws.rs.ext` | 16/16 | 54/54 | 1/1 | WARs resolve inherited ExceptionMapper type arguments and select by exception type and priority. RuntimeDelegate requires explicit installation. |
| `jakarta.ws.rs.sse` | 9/9 | 49/49 | 2/2 | SseEventSource.target resolves an application builder. Applications supply the event stream transport. |
| `jakarta.xml.bind` | 30/30 | 252/252 | 14/14 | [StAX binding](#jakarta-xml-binding), DOM root associations and schema generation for supported models. Legacy `javax.xml.bind` uses the same runtime. |
| `jakarta.xml.bind.annotation` | 40/40 | 67/67 | 10/10 | The compiler reads package defaults from `package-info.class` for namespaces, access and ordering. Typed choices and `xsi:type` use context-specific mappings. |
| `jakarta.xml.bind.annotation.adapters` | 7/7 | 17/17 | — | The compiler resolves field, package and type annotations and follows generic adapter superclasses. |
| `jakarta.xml.bind.attachment` | 2/2 | 9/9 | — | Application callbacks provide attachments. The runtime includes a minimal object-backed DataHandler for JAXB. |
| `jakarta.xml.bind.helpers` | 8/8 | 99/99 | — | The abstract helpers dispatch to application overrides and reset null event handlers to the default handler. |
| `jakarta.xml.bind.util` | 3/3 | 10/10 | — | JAXBSource and JAXBResult bridge JAXB and SAX using in-memory XML buffers. |
| `java.applet` | 5/5 | 48/48 | — | The inventory includes `Applet.AccessibleApplet`. Browser sessions support basic Applet lifecycle callbacks. Construction in `run` throws `HeadlessException`. AudioClip playback is silent. |
| `java.awt` | 54/54 | 586/586 | 385/385 | [Image graphics configurations](../tests/compare-volatile-image.sh) provide software surfaces, including packed 25-bit RGB with one alpha bit. Requests that require acceleration throw `AWTException`. [`Image.getScaledInstance`](../tests/compare-scaled-image.sh) defers pixel acquisition until requested. Drawing caches the first completed frame. Later animation frames are not refreshed. Counts cover the selected server-side declarations. They do not measure widget support or pixel fidelity. See [browser display](#browser-display) for interactive support. Browser and headless applications share the Rust implementations of `Dimension`, `Dimension2D` and `Insets`. `skia-rs` rasterizes transformed paths and glyphs. Image sampling uses the inverse transform. Clipping supports multiple contours and Bézier curves. |
| `java.awt.color` | 7/7 | 45/45 | 152/152 | [Application subclasses](../tests/compare-custom-color-space.sh) implement the four RGB and CIEXYZ conversion methods. Built-in ICC profiles expose white points, RGB matrices, gamma values and tone curves. [ICC color conversions](../tests/compare-icc-color-space.sh) use 16-bit input and output samples for sRGB, linear RGB, gray and CIEXYZ. [Profile I/O](../tests/compare-icc-profile.sh) supports the five bundled profiles. [Tag edits](../tests/compare-icc-edit.sh) update per-profile WasmGC storage. [Object streams](../tests/compare-icc-serial.sh) preserve singleton and repeated references. [PhotoYCC](../tests/compare-photo-ycc.sh) uses tetrahedral interpolation on the bundled ICC tables. Arbitrary device profiles remain unsupported. |
| `java.awt.font` | 20/20 | 216/216 | 199/199 | `TextLayout` supports baseline offsets and strong caret selection. Custom LayoutPath implementations support coordinate conversion. Straight baselines return a null layout path. Graphic attributes draw shapes and images. `TransformAttribute` and `GlyphMetrics` copy their input geometry. [Glyph vectors](../tests/compare-glyph-vector.sh) expose codes, character indices, positions and per-glyph transforms. Both equality overloads compare fonts, rendering contexts, codes, positions and transforms. See [text layout limitations](#headless-awt) for mixed styles and bidirectional text. `GlyphJustificationInfo` stores spacing limits. Physical fonts use `skrifa` for outlines, line and glyph metrics and `harfrust` for shaping. Text runs use `unicode-bidi` and `icu_segmenter`. |
| `java.awt.geom` | 36/36 | 602/602 | 106/106 | `Arc2D` supports tangent construction, rectangle intersection and containment. Its iterator snapshots the arc geometry and applies the live affine transform to cubic segments. `Path2D` and `GeneralPath` share the Rust segment representation with Java2D clips. Iterators snapshot the path and read the live transform. `Area` uses `i_overlay` for set operations. Curves split at intersections can retain polygonal approximations. `Ellipse2D` and `RoundRectangle2D` support containment, intersection and cubic paths. `FlatteningPathIterator` converts curves to line segments. `Line2D` supports distance, intersection and path iteration. Rectangles support cloning, containment, line intersection, outcodes, expansion and union. Quadratic and cubic curves use Rust for polynomial roots, region tests and extrema bounds on Java 21+. WasmGC stores double-precision transforms. Shape snapshots retain fractional bounds and support path iteration. |
| `java.awt.image` | 54/54 | 774/774 | 86/86 | [`ColorConvertOp`](../tests/compare-color-convert-op.sh) transfers one row at a time to Rust for built-in sRGB, linear RGB, gray, PhotoYCC and CIEXYZ conversions. Matrix and tone curve arithmetic can round differently from OpenJDK. [Indexed destinations](../tests/compare-indexed-conversion.sh) use a temporary image and Java2D compositing. Arbitrary ICC tables remain unsupported. [Component color models](../tests/compare-component-model.sh) keep transfer width separate from significant component bits. Double rasters retain double precision during alpha coercion. [Application color spaces](../tests/compare-custom-color-space.sh) supply RGB conversions and component ranges for integer samples. High-precision conversions remain incomplete. [Application color models](../tests/compare-model-subclass.sh) keep component widths and masks in WasmGC arrays. RGB conversion dispatches to application overrides. [Direct color models](../tests/compare-direct-model.sh) reuse predefined layouts or retain custom channel masks in WasmGC. Linear RGB conversion uses 8-bit intermediate channels. [Application RGB color spaces](../tests/compare-custom-color-space.sh) receive normalized packed components through virtual conversion calls. Alpha coercion preserves the supplied color space. [Caller-supplied rasters](../tests/compare-attached-raster.sh) share storage with subimages. RGB access uses the raster and color model transfer methods to respect band order and bank selection. [Alpha conversion](../tests/compare-color-coercion.sh) updates shared raster samples in place and preserves the original image type. Indexed image construction retains the supplied palette and chooses 1, 2 or 4 bits per binary pixel by palette size. [Indexed palettes](../tests/compare-index-palette.sh) accept packed RGB and RGBA bytes, integer entries and sparse validity masks. Construction reads the mask once as signed big-endian bytes. [Color model comparisons](../tests/compare-color-identity.sh) include component widths, channel masks and palette validity. [Color component conversion](../tests/compare-color-components.sh) runs in WasmGC. The component model transfers normalized floats directly to and from pixel arrays to preserve OpenJDK’s rounding order for premultiplied alpha. [Raster factories](../tests/compare-raster-factory.sh) share the Java data buffer across translated views and delegate to the supplied sample model. `setRect` preserves floating-point samples during row transfers. Application subclasses can access protected raster and sample model fields. The two declarations of `numBands` have distinct WasmGC slots. Internal raster subclasses can differ from OpenJDK. [Packed sample models](../tests/compare-packed-sample-model.sh) keep application-defined masks and bit offsets in WasmGC. Multi-pixel transfers select the Java array type by pixel depth, independently of the storage word size. [Explicit component models](../tests/compare-component-sample-model.sh) store pixel and scanline strides in WasmGC. Compatible layouts preserve the ordering of pixel, scanline and band strides. [`BandedSampleModel`](../tests/compare-banded-sample-model.sh) copies bank indices and band offsets into WasmGC arrays. Subsets address the original data buffer, including float and double banks. [`VolatileImage`](../tests/compare-volatile-image.sh) stores pixels in a software surface. Snapshots copy the pixel array. The first validation and validation after a flush restore a white background. [`AffineTransformOp`](../tests/compare-affine-transform-op.sh) maps pixel centers through the inverse transform in WasmGC. Nearest, bilinear and bicubic sampling share the raster path. Conversion across color models uses ARGB and can lose precision. [`BufferedImageFilter`](../tests/compare-buffered-image-filter.sh) reuses pixel collection and palette conversion from `PixelGrabber`. Completed frames pass through the application or runtime image operation before delivery. [Scaling filters](../tests/compare-scale-filter.sh) reuse a scanline buffer. Area averaging accumulates premultiplied channels across input rows and falls back to replication when the producer cannot supply ordered full rows. [`FilteredImageSource`](../tests/compare-image-filter.sh) clones the filter for each consumer. `CropImageFilter` forwards the original array with adjusted coordinates and offset. [`RGBImageFilter`](../tests/compare-rgb-image-filter.sh) transforms indexed palettes when enabled and otherwise reuses one ARGB row per update. [`PixelGrabber`](../tests/compare-pixel-grabber.sh) uses the runtime monitor for completion and timed waits. `BufferedImage.getSource()` caches a producer that reads the live raster and preserves packed and indexed samples. [`MemoryImageSource`](../tests/compare-memory-image-source.sh) passes the original WasmGC arrays to consumers with adjusted scanline offsets. `IndexColorModel` copies separate RGB and optional alpha planes into an ARGB palette. Raster operations on custom palettes deeper than 8 bits are incomplete. `ConvolveOp` snapshots source samples in WasmGC and reuses an output row. `IndexColorModel.convertToIntDiscrete` expands indexed sources one row at a time. Indexed destinations use the shared surface compositor. `RescaleOp` clamps each sample to the destination band width. Conversion between images with different band counts remains unsupported. `LookupOp` uses WasmGC arrays for byte and short tables and calls application-defined lookup tables through virtual dispatch. Cross-color-space conversion remains incomplete. `BandCombineOp` applies a copied matrix with single-precision arithmetic and reuses pixel buffers across translated rasters. Application-defined `BufferedImageOp` implementations can delegate to `RasterOp`. Multi-resolution images select variants by requested dimensions. Automatic variant selection during drawing remains incomplete. Byte and short lookup tables map pixel components. `SampleModel` supports band values and packed pixel transfers. Color models create compatible rasters and sample models. Standard images support writable alpha views, band selection and reordering, independent snapshots and clipped copies. See [raster storage and array access](#headless-awt). |
| `java.awt.image.renderable` | 7/7 | 98/98 | 3/3 | Headless rendering through application factories. |
| `java.awt.print` | 10/10 | 68/68 | 6/6 | Headless rasterization at 72 dpi. Each page is an IPP Print-Job. |
| `java.beans` | 41/41 | 274/274 | 8/8 | Introspection and expressions use guest reflection. EventHandler uses guest proxies. BeanInfo and editor search paths are per runtime. XMLDecoder uses fastxml SAX. Custom persistence delegates and indexed properties are partial. Headless Applet construction fails before AppletInitializer callbacks. |
| `java.beans.beancontext` | 23/23 | 168/168 | 20/20 | Headless child membership and service lookup. Persistence is incomplete. |
| `java.io` | 86/86 | 833/833 | 89/89 | Host paths require WASI directory preopens. Standard file descriptors and their NIO channels share guest command streams. Java 17 and later support composable input filters and a per-guest deserialization filter factory selected by `jdk.serialFilterFactory` or application code. Stream subclasses can customize class descriptors. Validation callbacks run after graph restoration. A headless process has no console. Object serialization is partial. |
| `java.lang` | 128/128 | 1,538/1,538 | 666/666 | WasmGC objects and cooperative threads. StackWalker uses Wasmtime frames. ProcessHandle sees the runtime and its direct children. Child layers support inherited modules. Linux redirects use guest mounts. Pipelines connect child processes with OS pipes. Math and StrictMath use Rust libm for selected operations. Unicode blocks and scripts share versioned regex tables. Character names use compressed OpenJDK 25 data. Class loading is partial. |
| `java.lang.annotation` | 12/12 | 20/20 | 15/15 | Missing required annotation elements throw IncompleteAnnotationException on access. |
| `java.lang.classfile` | 102/102 | 674/674 | 429/429 | [`CompoundElement.toDebugString()`](../tests/compare-classfile-debug-string.sh) renders diagnostic YAML from parsed class, field, method and code models. Detailed annotation and module output, some dynamic constants and buffered transform models remain incomplete. The parsed constant pool implements `ClassReader`. Offset reads use the original WasmGC byte array. The first traversal of each attribute table calls the application mapper for nonstandard names and caches decoded objects. Unmapped attributes retain their raw bytes. `ClassFile.build` writes class headers, interfaces, fields, method declarations and selected attributes. [Module generation](../tests/compare-module-build.sh) writes all five directive tables, package and main class information, target, resolution flags and supplied module hashes. `buildTo` and `buildModuleTo` use `Files.write` after successful generation and respect directory permissions. Custom mappers write to a growable WasmGC byte array before the constant pool is serialized. The writer appends `BootstrapMethods` after all custom mappers have run, preserving shared references for dynamic constants and call sites. `CodeBuilder` resolves forward and backward jumps, writes exception tables and emits compressed stack map frames. [Structured blocks](../tests/compare-structured-code.sh) share the enclosing instruction stream and reuse local slots across sibling scopes. Multi-catch handlers use a shared stack map entry typed as `Throwable`. [Stack map generation](../tests/compare-frame-locals.sh) tracks multiple primitive locals across forward branches, including sparse slots and overlapping two-slot stores. Local copies and single-item stack frames preserve references from the receiver, array and object parameters, and null. Full frames preserve receiver and parameter types. Forward joins use the [configured hierarchy resolver](../tests/compare-resolver-build.sh) or the default loader without running static initializers. Reference arrays merge recursively. Unresolved classes needed for joins raise IllegalArgumentException. Parameter type changes, multi-value stacks and loops requiring repeated type analysis remain incomplete. `lookupswitch` sorts signed keys and `tableswitch` fills gaps with the default target. `TypeKind` overloads share the concrete local, array, conversion and return encodings. Opcode-based field and invocation builders share the named instruction encoders. Scoped debug tables resolve forward labels after assembly. Explicit line numbers survive `DROP_LINE_NUMBERS` during generation, as in OpenJDK 25. Direct `multianewarray` calls reject dimensions outside 1–255 immediately, while OpenJDK 25 can defer rejection. [Generation options](../tests/compare-code-options.sh) control stack maps and unbound labels. When dropping handlers, the exception table count reflects the surviving entries, including mixed live and unbound ranges that produced a malformed count on the tested OpenJDK 25. [Class transformations](../tests/compare-class-transform.sh) reuse the source constant pool. Unchanged method bodies retain their original Code attributes. Rewritten methods use a separate label map per builder. `andThen` resolves stateful stages on each traversal. Start callbacks run from the last stage to the first, and end callbacks run in the opposite order. Downstream filters see fields and methods added by upstream callbacks. `CodeBuilder.transforming` routes fixed instructions, local accesses, immediate operands and branches through the transform. Some convenience methods still write directly to the terminal builder. General reference type merging and automatic widening of overflowing jumps remain incomplete. [Generated class comparison](../tests/compare-code-builder.sh). Annotation factories retain supplied pool entries and snapshot element lists. `AnnotationValue.of` recursively converts primitive and reference arrays. Class headers, field and method declarations, record components and annotations retain references to the original constant pool entries, including distinct indices for equal values. Type annotation targets share labels with code traversal. Type paths preserve array, inner type, wildcard and type argument steps. The Rust classfile implementation supports path parsing, hierarchy resolvers and constant pool entries. `withOptions` preserves earlier settings. Code traversal honors debug and line number options. Generic class and method signatures use the Rust JVM signature parser and round-trip through SignatureAttribute. Generation policies remain incomplete. |
| `java.lang.classfile.attribute` | 55/55 | 246/246 | 16/16 | `BootstrapMethods` shares handles and argument lists with the parsed constant pool. Parameter annotation factories copy both list levels. Parsed source debug extensions and unknown attributes return fresh byte arrays. `SourceDebugExtensionAttribute.of` retains the supplied array. `EnclosingMethod` shares name and descriptor entries across views and preserves absent method references in initializers. `InnerClassInfo` validates access flags against the inner class location. `StackMapTable` preserves frame tags and expands locals and operand stacks. Frame targets and uninitialized values share labels with the instruction sequence. Module directives preserve table order, flag masks and constant pool indices for modules and packages. ModuleHashes transfers stored bytes directly to WasmGC byte arrays. Module builders preserve insertion order and discard duplicate directives. Parsed attribute names, signatures, source files, nest and permitted classes, declared exceptions, inner classes, parameter names and local variable tables retain their original constant pool entries. Module versions, services, provider classes, hash targets and enclosing method pairs retain their original entries. Stack maps use the declaring pool for explicit class references and the implicit receiver, and a temporary pool for descriptor-derived parameters. Record components preserve declaration order, generic signatures and declaration annotations separately from backing fields. [Class generation](../tests/compare-metadata-build.sh) writes `Record`, `InnerClasses`, `EnclosingMethod`, `MethodParameters`, `SourceID` and `CompilationID` into a new constant pool. Component signatures and annotations round-trip. [Annotation generation](../tests/compare-annotation-build.sh) re-interns values in the destination pool, including nested annotations, arrays, enums and class literals. Visible and invisible declaration, parameter and type annotations outside `Code` are supported, along with `AnnotationDefault`. [Type annotations in `Code`](../tests/compare-code-type-build.sh) encode local and resource ranges, exception table indices, instruction offsets and type arguments. OpenJDK 25 and javawc copy bound attributes unchanged when the constant pool is shared. After moving instructions, rebuild the attribute from its annotation list to update offsets. Visible and invisible type annotations remain accessible as attributes when `DROP_DEBUG` omits them from code traversal. `MethodParameters` preserves optional names and raw flag masks. Factories copy the supplied list or array. ConstantValue attributes retain the typed pool entry. Raw character ranges, line numbers and local variable tables remain readable when traversal omits debug elements. Character ranges use exclusive end labels. SourceID and CompilationID retain UTF-16 code units. |
| `java.lang.classfile.constantpool` | 26/26 | 111/111 | 17/17 | The Rust classfile reader preserves original indices and reserved slots. `ConstantPoolBuilder.of(ClassModel)` shares the original entries and bootstrap methods. Each builder stores its own additions. The Rust runtime builds separate shared lookup indexes for constants and bootstrap methods on first use. Reading the size alone leaves the parsed pool unmaterialized. The shared temporary pool creates distinct entries with negative indices and rejects indexed lookup. On first access, WasmGC allocates entries before linking references so cyclic dynamic constants can be inspected without resolution. |
| `java.lang.classfile.instruction` | 37/37 | 125/125 | 9/9 | Parsed instructions and catch types retain the original constant pool entries. InvokeDynamic entries expose the bootstrap method and its arguments. |
| `java.lang.constant` | 12/12 | 86/91 | 77/77 | All 64 Java 25 ConstantDescs fields, both bootstrap factories, DynamicCallSiteDesc resolution and MethodHandleDesc.asType are available. |
| `java.lang.foreign` | 25/25 | 244/244 | 17/17 | WasmGC shares seven primitive array types with heap segments and backs direct buffers and arenas. File-backed segments share NIO mappings up to `Integer.MAX_VALUE` bytes. Address loads use the storing scope. `reinterpret` can resolve live explicit and global arena allocations by guest address. Layout VarHandles use the same guest bounds and scope checks. The linker models a 64-bit guest ABI and composes guest symbol lookups. Native calls and GC-triggered cleanup remain unsupported. |
| `java.lang.instrument` | 6/6 | 28/28 | — | Packaged agent startup, guest class enumeration and transformer registration. No bytecode rewriting. |
| `java.lang.invoke` | 25/25 | 279/279 | 52/52 | Interned method types cache primitive identity and zero handles. Java 21 also shares zero-valued constants with zero handles. Java 25 creates distinct constant handles. Handle adapters check the resulting signature against the 254-slot limit. Invokers also reserve a slot for the target. Spread invokers check the prefix and array after packing. Direct method handles and field and array variable handles expose nominal descriptors. [Varargs collectors](../tests/compare-varargs-direct.sh) reuse the fixed target’s conversion cache for compatible array arguments. Narrowing the array type preserves access to the original member through the collector while its adapted fixed target is indirect. MethodHandleProxies and explicit LambdaMetafactory calls use dynamic proxies with callbacks to the originating Wasm instance. Lambda linkage checks caller access, captured arguments, instantiated signatures and bridge types. Runtime lambda proxies support captures, marker interfaces and reflectively invocable additional bridges. Each explicit lambda factory has its own generated class, shared across captures. On Java 25 it reports a synthetic hidden class with no canonical name and passes the negative Proxy.isProxyClass check. With `FLAG_SERIALIZABLE`, object streams use `SerializedLambda` and the capturing class’s `$deserializeLambda$` callback. Serializable runtime lambdas expose a private `writeReplace` in the capturing class’s module. Superclass reflection still exposes Proxy for runtime lambdas. All six VarHandle combinators share method handles cached per access mode. Direct filters declaring checked exceptions are rejected at registration. As in OpenJDK 25, checked exceptions thrown by composed filters propagate through `filterCoordinates`. Both `filterValue` and `collectCoordinates` wrap them in `IllegalStateException`. `findSpecial` supports named and hidden runtime-defined callers with separate Wasm entry points for non-virtual calls. |
| `java.lang.management` | 20/20 | 159/159 | 13/13 | Compilation counters include Wasmtime compilation. BufferPoolMXBean estimates accumulate direct and mapped allocations because WasmGC does not report reclamation. |
| `java.lang.module` | 19/19 | 136/136 | 12/12 | Child configurations bind service providers and check package conflicts and service visibility. Child layers isolate controller grants. Class loading from custom ModuleReader instances remains pending. |
| `java.lang.ref` | 7/7 | 22/22 | — |  |
| `java.lang.reflect` | 34/34 | 273/273 | 73/73 | Reflection uses linked metadata and virtual classfiles. Dynamic lookup is partial. |
| `java.lang.runtime` | 3/3 | 24/24 | — | Record bootstrap sites are lowered during compilation. [Direct ObjectMethods calls](../tests/compare-object-methods.sh) use runtime method handles and constant call sites. |
| `java.math` | 4/4 | 147/147 | 28/28 | Rust uses OpenSSL BIGNUM for integer and decimal arithmetic and primality checks. Random generation calls the supplied Java `Random`. `parallelMultiply` uses the same multiplication path as `multiply`. |
| `java.net` | 66/66 | 667/667 | 98/98 | Address literals are parsed without DNS. Reachability uses host ICMP with a TCP echo fallback. IPv6 scopes retain interface names and explicit numeric zero. DatagramSocket uses the WASI UDP provider and native Linux sockets for multicast. Custom SocketImpl and DatagramSocketImpl callbacks run in Wasm. TLS layering requires a native TCP socket. Socket.bind reserves a host TCP socket before connect. Socket(Proxy) supports direct, SOCKS and HTTP CONNECT routes. A null bind address uses the IPv4 wildcard. IDN uses ICU4X and Punycode. JAR connections expose entry certificates after verification. HTTP connections capture the redirect default when opened. URL connections support explicit HTTP and SOCKS5 proxies with SOCKS4 fallback for IPv4. The guest account defaults to `javawc` and can be set with `-Duser.name`. Basic proxy authentication is disabled by default for CONNECT. ResponseCache registration is available, automatic URLConnection caching is pending. UnixDomainSocketAddress retains a guest Path. Unix socket channels are pending. |
| `java.net.http` | 22/22 | 162/162 | 7/7 | WASI HTTP 0.2 with a native HTTP/2 transport and OpenSSL for TLS. [Bodyless HTTP/1.1 responses](../tests/compare-http-no-content.sh) preserve HEAD and 304 metadata. Invalid 204 framing raises `IOException` before the body handler runs and prevents connection reuse. Header lookups use binary search over cached, case-insensitively sorted names. New HTTPS connections apply Java algorithm constraints, including EC, finite-field DH and RSA-PSS parameters, before session lookup. |
| `java.net.spi` | 5/5 | 10/10 | 4/4 | Service providers are loaded from the application archive. |
| `java.nio` | 14/14 | 362/362 | 2/2 | `ByteBuffer.allocateDirect` uses a WasmGC array. |
| `java.nio.channels` | 56/56 | 269/269 | 7/7 | WasmGC pipes share the selector loop with sockets. The Rust runtime uses WASI Preview 2 for TCP opened with INET or INET6. On Linux, default TCP and UDP use native sockets for options such as TCP_NODELAY and SO_LINGER and for multicast. |
| `java.nio.channels.spi` | 6/6 | 47/47 | — | Provider selection runs in Wasm and checks system properties, system class loader services and built-in providers in order. Socket I/O calls javawc host functions in the same process. |
| `java.nio.charset` | 12/12 | 92/92 | 14/14 | Selected codecs use `encoding_rs`. Containment uses release-specific OpenJDK tables. JavaWC excludes the X11-only `x-COMPOUND_TEXT` on Java 8. |
| `java.nio.charset.spi` | 1/1 | 3/3 | — |  |
| `java.nio.file` | 47/47 | 226/226 | 26/26 | Paths and file stores are scoped to WASI preopens. Linux uses inotify and copies accessible `user.*` attributes with COPY_ATTRIBUTES. The built-in provider returns ordinary directory streams. The built-in ZipFS provider handles local ZIP and JAR files under the same directory permissions. |
| `java.nio.file.attribute` | 25/25 | 86/86 | 34/34 | Native attributes depend on the host filesystem. The Linux provider does not expose an ACL view. |
| `java.nio.file.spi` | 2/2 | 33/33 | — |  |
| `java.rmi` | 20/20 | 42/42 | 1/1 | Naming.lookup resolves external registry references and dynamic service proxies over JRMP. |
| `java.rmi.dgc` | 3/3 | 10/10 | — | JRMP clients acquire, renew and release leases over TCP and OpenSSL with the standard TLS client factory. Registry lookups and service replies acknowledge registered references with `DGCAck`. Application-defined factories reuse the JRMP stream for renewal and release. After a failed renewal, the next stub call attempts to reconnect. |
| `java.rmi.registry` | 3/3 | 14/14 | 1/1 | External registries support all five operations over TCP, including binding registry handles, dynamic service proxies and generated `_Stub` classes from the client JAR. Hosted registries support all five operations over IPv4 loopback for standard registry handles. |
| `java.rmi.server` | 27/27 | 114/114 | 12/12 | JRMP clients exchange values, external service proxies and server exceptions through Java object streams. Dynamic proxies, static stubs and registry handles can carry serializable client socket factories from the archive. Local calls support dynamic proxies and archive `_Stub` and `_Skel` classes. Input filters also check nested callbacks. `getClientHost()` reports loopback during dispatch. |
| `java.security` | 94/94 | 615/615 | 27/27 | Platform OpenSSL via the Rust `openssl` crate. MessageDigest can copy in-progress hashes or use an explicitly selected guest SPI. DigestOutputStream updates after successful writes. KeyFactory and KeyPairGenerator accept explicitly selected guest services. OpenSSL generates DH and DSA parameters, processes their DER encodings and validates explicit DSA domains for key generation. SignedObject uses the Java serialization stream. getInstanceStrong selects OpenSSL-backed NativePRNG. DRBG parameter objects are available without a built-in DRBG engine. [SignatureSpi](../tests/fixtures/SignatureSpiProbe.java) supports application subclasses. Automatic selection of custom Signature providers remains incomplete. File factories detect JKS and PKCS#12 on guest mounts. [KeyRep](../tests/fixtures/KeyRepProbe.java) resolves serialized key material through JCA factories. Dynamic installation via system.scope and full serialization of legacy identities remain incomplete. |
| `java.security.cert` | 54/54 | 373/390 | 30/30 | OpenSSL handles X.509 certificates, extension OIDs and extended key usage. Selectors check subject alternative names, public key DER, algorithm OIDs, policies and key identifiers. CRL selection supports issuer, date and number bounds. Application PKIX checkers run after OpenSSL path validation. Certificate and CertPath serialization proxies decode through CertificateFactory. PKIXRevocationChecker stores OCSP configuration without network retrieval. LDAP and URI store parameters do not provide network retrieval. |
| `java.security.interfaces` | 19/19 | 44/44 | 8/8 | OpenSSL-backed keys expose algorithm-specific interfaces and components. Multi-prime RSA generation is pending. |
| `java.security.spec` | 35/35 | 146/146 | 26/26 | WasmGC objects hold key specifications and defensive copies of mutable input. Algorithm support depends on the selected provider. |
| `java.sql` | 55/55 | 1,055/1,055 | 189/189 | Includes batch update counts, truncation warnings, client info errors and driver property metadata. Applications supply JDBC drivers. Database access is partial. |
| `java.text` | 35/35 | 400/471 | 87/88 | ICU4X normalization preserves isolated UTF-16 surrogates and characters unassigned in the selected Java release. Bidi uses unicode-bidi on UTF-16. ListFormat and MessageFormat share JDK 25 locale patterns. |
| `java.text.spi` | 6/6 | 21/21 | — | Providers are loaded from the archive. Locale matching ignores extensions. |
| `java.time` | 19/19 | 748/748 | 43/43 | Region IDs and generic zone names follow the reference JDK profile. Names cover 25 locale tags per release. Jiff resolves time-zone rules. |
| `java.time.chrono` | 21/21 | 375/375 | 17/17 |  |
| `java.time.format` | 8/8 | 73/107 | 34/34 | Numeric fields use Rust parsers and per-release numbering tables. formatTo buffers the output before calling the guest Appendable. |
| `java.time.temporal` | 16/16 | 115/115 | 58/58 | ChronoField and ISO week labels use per-release locale tables. |
| `java.time.zone` | 6/6 | 62/62 | 3/3 | Bundled Jiff data and OpenJDK recurrence rules. Applications can register providers explicitly. |
| `java.util` | 134/134 | 2,108/2,108 | 126/126 | Rust handles Base64 and UUID text. UUID generation uses OpenSSL. XML properties use `fastxml`. Calendar and Locale display names and Scanner diagnostic symbols use per-release OpenJDK data with lazy loading for Unicode time-zone qualifiers. TimeZone IDs, raw offsets and standard and daylight names use per-release JDK snapshots covering 25 locale tags. Date and JDBC timestamps share the Rust calendar and time zone calculations. With URLClassLoader, ServiceLoader searches visible boot-layer module providers before classpath resources, including mounted JARs. |
| `java.util.concurrent` | 73/73 | 1,157/1,157 | 12/12 | Tasks share the cooperative Java scheduler. Fork/join timers can run late when all workers are busy. Per-task executors use a zero-keepalive pool. Skip list views share the backing tree and monitor. `LinkedTransferQueue` uses FIFO waiters. `SubmissionPublisher` dispatches through the selected executor. |
| `java.util.concurrent.atomic` | 16/16 | 319/319 | — |  |
| `java.util.concurrent.locks` | 14/14 | 201/201 | — | Conditions use the cooperative scheduler for write locks and both 32-bit and 64-bit synchronizers. |
| `java.util.function` | 43/43 | 79/79 | — |  |
| `java.util.jar` | 8/8 | 73/73 | 20/20 | Archive resources are embedded in Wasm. Class resources expose virtual classfiles. |
| `java.util.logging` | 17/17 | 184/184 | 18/18 | File handlers use WASI preopened directories. Custom log managers and some configuration properties remain unsupported. |
| `java.util.prefs` | 9/9 | 104/104 | 5/5 | [Preferences](#preferences) support XML import/export, custom stores and Linux OpenJDK stores on WASI mounts. Listener callbacks are synchronous. |
| `java.util.random` | 7/7 | 90/90 | — | All 13 OpenJDK generators, including Xoroshiro and Xoshiro. Defaults to `L32X64MixRandom`. |
| `java.util.regex` | 4/4 | 73/73 | 9/9 | The Rust host uses `regex` with Java-specific handling. Pattern syntax is partial. |
| `java.util.spi` | 10/10 | 33/33 | — | ToolProvider discovers application services from archive resources. |
| `java.util.stream` | 21/21 | 297/297 | 3/3 | Java 25 gatherers buffer outputs in WasmGC. `mapConcurrent` uses cooperative Java virtual threads. Parallel stream partitioning is partial. |
| `java.util.zip` | 21/21 | 210/210 | 30/30 | DEFLATE uses `zlib-rs`. |
| `javax.accessibility` | 28/28 | 186/186 | 163/163 | Headless contexts, relations and localized state names. Swing remains excluded. |
| `javax.annotation.processing` | 13/13 | 54/54 | 1/1 | Processor contracts and defaults are available to application code. Archive conversion does not run processors. |
| `javax.crypto` | 35/35 | 253/253 | 9/9 | Platform OpenSSL via the Rust `openssl` crate. Two-party KeyAgreement supports DH, ECDH and XDH with runtime keys. Multi-party DH and explicit agreement parameters are unavailable. KEM and KDF require application providers. Cipher, Mac, KeyAgreement and SecretKeyFactory can use application providers. |
| `javax.crypto.interfaces` | 4/4 | 8/8 | 3/3 | Runtime DH keys use OpenSSL key handles. PBKDF2 uses the platform OpenSSL implementation. |
| `javax.crypto.spec` | 22/22 | 97/97 | 4/4 | Parameter objects retain guest arrays with defensive copies. Cryptographic operations use platform OpenSSL. |
| `javax.imageio` | 11/11 | 259/273 | 26/61 | ImageIO reads and writes PNG, JPEG, BMP, WBMP, GIF and classic TIFF (Java 11+). ImageReader supports multiple GIF, JPEG and TIFF images. Writers produce single images. Explicit cache directories must be preopened. |
| `javax.imageio.event` | 5/5 | 24/24 | — | Guest listeners run on the codec caller’s thread. |
| `javax.imageio.metadata` | 6/6 | 165/165 | 31/31 | WasmGC metadata trees implement DOM interfaces. Codec-specific metadata is incomplete. |
| `javax.imageio.plugins.bmp` | 1/1 | 4/4 | — | BMP write parameters are stored in WasmGC. The default writer uses the 24-bit skia-rs-codec path. |
| `javax.imageio.plugins.jpeg` | 4/4 | 28/28 | 8/8 | JPEG output supports quality, progressive scans and Huffman optimization. Explicit readers and writers support external quantization and Huffman tables for RGB JPEG. |
| `javax.imageio.plugins.tiff` | 12/12 | 84/84 | 392/392 | TIFF writers support strips and tiles with raw, LZW, PackBits, ZLib, Deflate, JPEG (opaque RGB, optional shared tables) or CCITT RLE, T.4 and T.6 (1-bit) data. The metadata API is separate from pixel decoding. |
| `javax.imageio.spi` | 11/11 | 81/81 | 24/24 | ImageIO queries registered Java readers and writers alongside built-in codecs. |
| `javax.imageio.stream` | 11/11 | 205/205 | 4/4 | Seekable stream caches use guest buffers. |
| `javax.lang.model` | 3/3 | 15/15 | 26/26 |  |
| `javax.lang.model.element` | 29/29 | 143/143 | 44/44 |  |
| `javax.lang.model.type` | 18/18 | 48/48 | 22/22 |  |
| `javax.lang.model.util` | 50/50 | 262/262 | 9/9 | Visitors dispatch to archive-defined methods through the runtime language model. |
| `javax.management` | 73/73 | 477/477 | 31/31 | Local query evaluation uses the calling thread’s MBean server. Arithmetic query text preserves operator precedence and grouping. Delegates report JavaWC implementation metadata. Reflective metadata reads `@DescriptorKey` on attributes, operations, constructors and individual parameters, converting class and enum arrays to string arrays and rejecting nested annotation values. Remote query serialization and complex MXBean conversions remain incomplete. |
| `javax.management.loading` | 3/3 | 6/6 | — |  |
| `javax.management.modelmbean` | 12/12 | 125/125 | — |  |
| `javax.management.monitor` | 10/10 | 129/129 | 10/21 |  |
| `javax.management.openmbean` | 25/25 | 212/212 | 16/16 | Java 21 and 25 use record component names for CompositeData accessors. CompositeData proxies recursively convert enum names, nested interfaces, arrays, lists, sets and maps. TabularData rows retain insertion order for `Map` and key order for `SortedMap`. Non-null arrays with parameterized components such as `List<State>[]` raise `ClassCastException` as in OpenJDK. Generic return types are checked even for empty collections. General MXBean conversion remains incomplete. |
| `javax.management.relation` | 27/27 | 223/223 | 14/14 |  |
| `javax.management.remote` | 18/18 | 75/75 | 13/13 | Client and server provider discovery, connection tracking and notifications. Local MBean registration is supported. Built-in RMI transport is pending. |
| `javax.management.remote.rmi` | 9/9 | 137/137 | 5/5 | Local RMI stubs fail the optional `jmx.remote.x.check.stub` check before credentials are sent. Direct RMIServer connections support MBean operations and replay of up to 1,000 notifications per connection. A failed close can be retried without reopening the connection. Server and client settings require string keys. Client overrides are merged before filtering hidden names, credentials and values that fail serialization. URL discovery, automatic polling and cross-process transport remain incomplete. |
| `javax.management.timer` | 3/3 | 54/54 | 5/5 | Local timers, listeners and management through MBeanServer. |
| `javax.naming` | 41/41 | 273/273 | 36/36 | Rust parses composite and compound names. Initial contexts use application providers. |
| `javax.naming.directory` | 18/18 | 165/165 | 10/10 | In-memory attributes and search controls. Directory operations require an application provider. |
| `javax.naming.event` | 7/7 | 24/24 | 11/11 | Listener dispatch uses application-supplied contexts. |
| `javax.naming.ldap` | 22/22 | 118/118 | 13/13 | Rust handles distinguished names with quoted values and escaped separators, BER controls with OpenJDK-compatible signed page counts and sort codes, empty sort attribute IDs and LDAP sort result exceptions. Applications supply LDAP and StartTLS providers. |
| `javax.naming.ldap.spi` | 2/2 | 5/5 | — |  |
| `javax.naming.spi` | 12/12 | 32/32 | 3/3 | Non-string factory settings raise ClassCastException. InitialContext routes URL schemes in strings and first name components through the configured package prefixes in order. References without an explicit factory try URL addresses in order before configured object factories. Continuation factories receive a private environment copy with the original exception. Java 8 creates an initial context factory per lookup. Java 11 and later reuse it per provider in the deployment. |
| `javax.net` | 2/2 | 13/13 | — | Default client and server factories reuse the runtime Socket and ServerSocket constructors, including local address binding. |
| `javax.net.ssl` | 43/43 | 313/313 | 12/12 | TLS uses platform OpenSSL through `openssl` and `tokio-openssl`. Socket input streams report decrypted bytes buffered by OpenSSL. Applications can register JSSE services or supply a provider directly. Handshake listeners run synchronously. Engines and sockets apply recognized signature schemes and named groups per connection. Disabling session creation requires resumption. Custom constraints filter protocols, cipher suites, named groups and signature schemes, including javawc defaults. Callbacks receive EC and finite-field DH parameters and, since Java 11, RSA-PSS parameters. Constrained TLS 1.2 clients also check the peer’s DHE group directly. Default contexts and built-in trust managers check certificate signatures and public keys on the validated path, including issuers added from certificate stores. The JSSE PKIX builder retries alternative issuers when constraints reject a path. RSA-PSS certificate checks expose the signature’s digest, MGF1 digest and salt length. SSLEngine, SSLSocket and HttpClient check the negotiated ephemeral public key. TLS 1.3 servers check offered XDH, NIST EC and FFDHE keys before group selection. |
| `javax.print` | 25/25 | 90/90 | 78/78 | The WASI HTTP host submits to the printer selected by `--ipp-uri`. |
| `javax.print.attribute` | 26/26 | 139/139 | 4/4 | WasmGC attribute sets indexed by category. |
| `javax.print.attribute.standard` | 77/77 | 338/338 | 339/339 | Printer state reasons expose severity-filtered views. IPP submission currently uses job names and copy counts. |
| `javax.print.event` | 8/8 | 26/26 | 6/6 | Local job listeners. No remote job monitoring. |
| `javax.rmi.ssl` | 2/2 | 13/13 | — | OpenSSL sockets support mutual TLS 1.2 and 1.3 for JRMP registry operations and service calls. Service proxies and registry handles retain the TLS factory when rebound. |
| `javax.script` | 12/12 | 119/119 | 15/15 | Archive providers and a built-in [Wasmtime engine](../README.md#run-wasm-from-java). |
| `javax.security.auth` | 8/8 | 41/41 | — | Subject scope follows the guest thread. Credential sets enforce read-only state. |
| `javax.security.auth.callback` | 10/10 | 47/47 | 14/14 |  |
| `javax.security.auth.kerberos` | 8/8 | 91/91 | 7/7 | In-memory tickets and keys. KeyTab reads files from WASI mounts on demand without caching keys. No KDC refresh. |
| `javax.security.auth.login` | 15/15 | 45/45 | 4/4 | Application-supplied configurations and login modules. No host login configuration. |
| `javax.security.auth.spi` | 1/1 | 5/5 | — |  |
| `javax.security.auth.x500` | 2/2 | 18/18 | 3/3 |  |
| `javax.security.cert` | 7/7 | 32/32 | — | Legacy X.509 adapters use the runtime certificate backend. |
| `javax.security.sasl` | 10/10 | 43/43 | 14/14 | EXTERNAL and PLAIN clients, plus CRAM-MD5 client and server via OpenSSL. No GSSAPI, NTLM or DIGEST-MD5. |
| `javax.sound` | 1/1 | 6/6 | — | Java 25. Clips remain inactive without an audio device. |
| `javax.sound.midi` | 28/28 | 223/223 | 48/48 | Standard MIDI Files, disconnected sequencer, software MIDI ports and SoundFont 2 metadata. No device playback. |
| `javax.sound.midi.spi` | 4/4 | 22/22 | — |  |
| `javax.sound.sampled` | 34/34 | 219/219 | 45/45 | No mixers. In-memory WAV, AIFF and AU processing. Rust handles PCM, G.711, channel mixing and linear resampling. |
| `javax.sound.sampled.spi` | 4/4 | 29/29 | — |  |
| `javax.sql` | 19/19 | 198/198 | — |  |
| `javax.sql.rowset` | 12/12 | 270/270 | 15/15 | Disconnected rows use WasmGC storage. Supports WebRowSet XML interchange, JoinRowSet inner joins and JdbcRowSet queries. Writing changes back to a database remains incomplete. |
| `javax.sql.rowset.serial` | 10/10 | 135/135 | — |  |
| `javax.sql.rowset.spi` | 8/8 | 38/38 | 18/18 |  |
| `javax.tools` | 24/24 | 150/150 | 32/32 | The Rust compiler and [documentation tool](../tests/compare-documentation-tool.sh) run without linking a JDK. Documentation output covers basic class pages and an index. Custom doclets and full Javadoc option handling remain unsupported. The [file manager](../tests/fixtures/ForwardingToolsProbe.java) delegates through application wrappers. The standard manager [loads services](../tests/compare-tools-services.sh) from JARs on package-oriented paths using the guest filesystem. On [module paths](../tests/compare-tools-module-services.sh), the manager binds providers using service declarations from resolved platform and [application modules](../tests/compare-tools-application-services.sh). Explicit modules can supply a [static provider factory](../tests/compare-tools-service-factory.sh) or a public no-argument constructor. Automatic modules use constructors. The manager checks [missing dependencies, cycles and package conflicts](../tests/compare-tools-service-errors.sh) among external modules. It checks [parent exports and service visibility](../tests/compare-tools-service-parents.sh) during resolution and class loading. External classes share a URL loader. Independent module layers remain unsupported. The manager applies custom path factories to [path options](../tests/fixtures/ToolsOptionsProbe.java) and honors [encoding and multi-release selection](../tests/compare-tools-options.sh). The file manager resolves [patch module locations](../tests/compare-tools-patch.sh) across directories and JARs. It also groups [module sources](../tests/compare-tools-sources.sh) across roots, expands patterns and applies per-module overrides. Both compiler entry points and the standard file manager follow [local manifest Class-Path dependencies](../tests/compare-tools-manifest-path.sh) in depth-first order. The manager expands `CLASS_PATH` for class and resource lookup and listing. It reads manifests through seekable WASI files. [Java 8](../tests/fixtures/ToolsManifestPath8Probe.java) preserves literal percent escapes in compiler paths and retains initialized locations when later task options specify paths. Java 11 and later resolve manifest links as URLs. [Compilation tasks](../tests/compare-tools-task-options.sh) delegate file options and resolve binary patches on the module path. [Multi-module compilation](../tests/compare-tools-module-task.sh) accepts explicit sources or discovers them with `--module` / `-m`. For discovered sources, only missing or older class files trigger compilation. Existing module outputs supply unchanged types and descriptors. The compiler follows source module dependencies and compiles their descriptors and referenced types. Implicit lookup reads files named after top-level types from the guest filesystem and honors the [file manager charset or `-encoding`](../tests/compare-tools-module-encoding.sh). Implicit files are available through [Diagnostic.getSource() and output sibling callbacks](../tests/fixtures/ToolsModuleEncodingProbe.java). Some code generation errors still lack source positions. Patching platform classes remains incomplete. |
| `javax.transaction.xa` | 3/3 | 16/16 | 39/39 |  |
| `javax.xml` | 1/1 | — | 16/16 |  |
| `javax.xml.catalog` | 8/8 | 26/26 | 7/7 | Uses `fastxml` for OASIS catalogs. File access follows the guest directory grants. Catalog chains are limited to 64 levels. |
| `javax.xml.crypto` | 15/15 | 65/65 | 4/4 | Context properties and URI data are kept in the guest. |
| `javax.xml.crypto.dom` | 3/3 | 22/22 | — | ID lookup uses the guest DOM. |
| `javax.xml.crypto.dsig` | 18/18 | 92/98 | 58/58 | OpenSSL handles XML signatures. TransformService lookup uses guest providers. Digest input is retained only when reference caching is enabled. |
| `javax.xml.crypto.dsig.dom` | 2/2 | 12/12 | — |  |
| `javax.xml.crypto.dsig.keyinfo` | 8/8 | 35/35 | 6/6 | External key retrieval is unsupported. |
| `javax.xml.crypto.dsig.spec` | 12/12 | 21/21 | 4/4 | The OpenSSL backend rejects unsupported signature and transform parameters. |
| `javax.xml.datatype` | 6/6 | 98/98 | 38/38 | Rust calendar and duration arithmetic uses checked, fixed-width integers. Custom provider discovery and arbitrary-precision arithmetic are incomplete. |
| `javax.xml.namespace` | 2/2 | 13/13 | — |  |
| `javax.xml.parsers` | 6/6 | 69/90 | — | DOM and SAX use `fastxml`. DocumentBuilder accepts resolver-supplied external DTD streams and validates the resolved DOM against a local compiled XML Schema. |
| `javax.xml.stream` | 15/15 | 186/197 | 25/27 | Input cursors use `fastxml`. Supports filtered readers, event factories and stream and event writers. Namespace repair is incomplete. |
| `javax.xml.stream.events` | 14/14 | 59/59 | — | Events from cursor snapshots and XMLEventFactory. |
| `javax.xml.stream.util` | 4/4 | 66/66 | — | Reader delegates and custom event allocators. |
| `javax.xml.transform` | 12/12 | 67/73 | 12/12 | Identity transforms and incremental Rust XSLT 1.0 stylesheet support using fastxml DOM and XPath. |
| `javax.xml.transform.dom` | 3/3 | 20/20 | 2/2 |  |
| `javax.xml.transform.sax` | 5/5 | 33/33 | 4/4 |  |
| `javax.xml.transform.stax` | 2/2 | 13/13 | 2/2 |  |
| `javax.xml.transform.stream` | 2/2 | 29/29 | 2/2 |  |
| `javax.xml.validation` | 7/7 | 56/56 | — | Validators share schemas compiled by `fastxml`. Resolvers support imports, includes, redefinitions and root schema hints. Validation buffers input. File and packaged inputs and file output are supported. Automatic downloads and built-in streaming validation are unavailable. |
| `javax.xml.xpath` | 14/14 | 60/60 | 14/14 | Uses `fastxml` to compile expressions and evaluate current DOM snapshots. Node results reuse Java DOM wrappers. Supports Java variable and extension function resolvers, including node sets from other documents. Operator limits approximate JDK counting. |
| `org.ietf.jgss` | 8/8 | 115/115 | 35/35 | DER OIDs and Kerberos principal name tokens use Rust. Credential acquisition and authenticated message protection are pending. |
| `org.w3c.dom` | 29/29 | 177/177 | 48/48 | Rust arena populated by `fastxml`. Internal DTD attribute types, ID lookup, defaults with internal entity references, document configuration and document-scoped user data. Clone and import follow source edits made by callbacks. DocumentBuilder expands resolver-supplied general and parameter entities and handles external DTD conditional sections. Local XSD support includes named types, default and fixed attributes and ID lookup. DOM TypeInfo tracks anonymous types, restriction, extension and namespace-qualified `xsi:type`. Compiled XSD declarations drive list item derivation, nested union selection, whitespace normalization and checks on dynamic type overrides. |
| `org.w3c.dom.bootstrap` | 1/1 | 4/4 | 1/1 | Built-in feature lookup and explicitly registered sources. |
| `org.w3c.dom.events` | 8/8 | 36/36 | 8/8 | Capture, target and bubble phases. Listeners stay scoped to their registering document across adoption. Mutation events cover direct edits, text replacement and normalization. Root replacement preserves the original document element during callbacks. |
| `org.w3c.dom.ls` | 11/11 | 56/56 | 14/14 | Synchronous parsing and serialization. System IDs use filesystem mounts and built-in or application URL handlers. HTTP output does not confirm delivery. Parser filters run while `fastxml` builds the tree and can interrupt input. Serializer filters inspect original nodes and omit nodes per write. |
| `org.w3c.dom.ranges` | 3/3 | 26/26 | 7/7 | Live UTF-16 boundaries track DOM and range edits. Range events cover document, attribute, element and character data boundaries. CDATA, comment and processing instruction edits follow OpenJDK sibling traversal. |
| `org.w3c.dom.traversal` | 4/4 | 23/23 | 16/16 | Iterators and tree walkers support Java filters. NodeIterator tracks removals and moves in the original document. |
| `org.w3c.dom.views` | 2/2 | 2/2 | — | Applications can implement both view interfaces. |
| `org.xml.sax` | 17/17 | 122/122 | — | `fastxml` streams events to Java handlers. SAX1 and SAX2 share the reader through adapters. Supports DTD attribute types, defaults, ID checks and resolver-supplied external entities. |
| `org.xml.sax.ext` | 8/8 | 55/55 | — | The reader exposes XML version, encoding and DTD attribute flags through Locator2 and Attributes2. |
| `org.xml.sax.helpers` | 10/10 | 160/160 | 2/2 | Rust namespace contexts, mutable attributes and locators, reader discovery and filter chains. |

<!-- api-support:end -->

### JDK compatibility extensions

The following counts cover public declarations in the three packages exported
by OpenJDK 25's `jdk.unsupported` module. They are separate from the Java SE
inventory. See [JDK compatibility limits](#jdkunsupported).

| Package | Types | Methods + constructors | Fields | Runtime notes |
| --- | ---: | ---: | ---: | --- |
| `com.sun.nio.file` | 4/4 | 9/9 | 9/9 | Linux watch registration accepts sensitivity hints. File providers can still reject individual options. |
| `sun.misc` | 3/3 | 96/96 | 22/22 | Signal handlers run asynchronously on guest daemon threads. `Unsafe` uses checked guest addresses, shared arena storage on Java 25 and the same park permits as `LockSupport`. |
| `sun.reflect` | 1/1 | 14/14 | — | Serialization constructors invoke the selected superclass constructor. Java 25 default serialization handles use guest stream callbacks for linked application classes. |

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

- `RuntimeDelegate` accepts an explicitly installed instance. The built-in outbound response builder supports in-memory entities, typed cookies and links. Reading input streams, converting generic entities and case-insensitive lookup through the full header map remain incomplete. `getHeaderString` supports case-insensitive lookup.
- The REST client and SSE factories use application builders from system properties or ServiceLoader. Built-in network transport, automatic RuntimeDelegate discovery, and standalone server hosting remain incomplete. URI builders support templates, resource paths, matrix parameters and query parameters.
- The [REST contract comparisons](../tests/compare-rest-interfaces.sh) use Jersey only as an OpenJDK reference provider. The guest checks the [Jakarta REST ResponseBuilder contract](https://jakarta.ee/specifications/restful-ws/4.0/apidocs/jakarta.ws.rs/jakarta/ws/rs/core/response.responsebuilder) for status codes outside 100–599 and checks that a cloned builder can change a header independently. Jersey 4.0.0 accepts status 600 and shares the cloned header list in these tests. A separate guest assertion checks a quoted semicolon in a Link title because this Jersey version rejects that header.
- WAR resource methods can return `Response` or throw `WebApplicationException`. Both paths forward status, media type and repeated headers through the servlet response. The transport manages framing. Supported entities include strings, bytes, JSON-P values and `StreamingOutput`, including values wrapped in `GenericEntity`. A null result produces 204. Custom message body writers remain pending.
- Pending features: custom `Application` selection, filter and interceptor registration, custom entity readers, custom `ParamConverterProvider` implementations, CDI resource construction, built-in REST client transport, multipart REST binding, and combining form parameters with a raw entity.
- `Application` and resource discovery: with annotation discovery enabled, only a single `@ApplicationPath` subclass of `Application` using the default resource set is recognized; only `public` `@Path` classes are mapped before Wasm linkage, and class-level annotations come only from the resource class itself.
- WAR discovery accepts public `@Provider` classes with a public no-argument constructor that implement `ExceptionMapper<T>` with a concrete exception type. Discovery follows application superclasses and interfaces and substitutes their type arguments. Other provider shapes fail compilation so a request filter cannot be silently omitted.
- Jersey 4.0.0 fails to resolve the exception type of the test application’s StockMapper. The [reference server](../tests/rest/MapperTypes.java) explicitly declares the two inherited mapper types and inherits the application methods. The WARs contain only the original providers.
- For exceptions thrown by the resource method, the closest mapped superclass wins. Lower `@Priority` numbers win for identical types. Each selected mapper uses a shared instance initialized on first use. A null mapped response yields 204. A runtime exception thrown by the mapper yields 500 without invoking a second mapper. Exceptions during parameter binding, resource construction and response writing bypass this mapping.
- [REST path templates](../src/wasm/http/servlet/binary_annotations/rest/template.rs) use the same Java regex parser at build time and at run time for the selected Java release. Repeated path variable names are rejected. Numeric backreferences count the enclosing captures in the combined path. Prefer named backreferences inside a variable. The [ordered NFA](../src/runtime_cli/archive/regex/engine/pike.rs) merges equivalent paths for eligible expressions. Other expressions, including backreferences and lookarounds, can still incur expensive backtracking on untrusted paths. There is no forced match timeout.
- Overlapping path matching: for `codes/{id:[0-9]{2,4}}` vs. `codes/{code}` on `codes/0042`, JavaWC prioritizes the explicit pattern under Jakarta REST 4.0 matching order, whereas Jersey 4.0.0 selected the generic method.
- Duplicate media types: methods sharing a path and HTTP verb with duplicate input and output type sets cause a compilation error.
- Injection and `@BeanParam`: non-public injection points and members on non-public superclasses are unsupported, constructor ties follow classfile order, and `@BeanParam` cycles or combinations of nested form inputs with a raw body fail during WAR compilation.
- `@MatrixParam` reads the final request path segment. Literal semicolons delimit parameters before percent decoding, and a plus in the path remains a plus. Servlet routing still uses the normalized path. `@Encoded` on individual query and matrix parameters preserves raw values. Class-level and resource method-level `@Encoded` remain unsupported.
- REST collection binding supports `List<T>`, `Set<T>` and `SortedSet<T>` for a concrete element class with a supported scalar conversion. Values are collected separately by source. Lists keep duplicates, sets deduplicate after conversion, and sorted sets use natural order. Missing inputs produce an empty collection or a single converted default. The generated servlet exposes unmodifiable views. Raw collections, nested parameterized elements, unresolved variables and wildcards fail WAR compilation.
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

`wasm --web --main-class=CLASS` and `wasm --web --applet-class=CLASS` link entries in a plain
JAR directly to the Rust runtime. For these Web builds, `run` runs
Wasm on the server and exchanges display updates and input with the HTML
client over WebSocket. The server accepts one session at a time and
defaults to loopback without authentication or TLS.

- Browser screen queries use the current viewport (up to 4096 CSS pixels
  per axis), 96 CSS pixels per inch and the default RGB color model.
  The same queries in headless mode throw `HeadlessException`.
- Applets receive viewport dimensions before `init`, then `start`. They
  receive `stop` and `destroy` when the session disconnects.
- [Frames](../tests/fixtures/BrowserWindowState.java) support explicit bounds,
  visibility, closing, moving, resizing, minimum dimensions, minimization,
  maximization on either axis and restoration. A window state listener receives
  the old and new state. Browser measurements supply maximized dimensions,
  leaving the requested normal bounds available for restoration.
- [Containers](../tests/compare-awt-container-events.sh) support indexed insertion,
  removal, moving children between parents, ancestry queries and snapshots
  of the child list. Container listeners see each change after the parent
  link has been updated. Layouts include flow, grid, border, card, grid bag and
  null layouts. Frames default to `BorderLayout`, panels and applets to
  `FlowLayout`. Grid placement gives positive row counts priority and
  recalculates the column count on each display update. Border constraints
  use left-to-right orientation. CSS controls final pixel sizes and clamps
  negative gaps to zero. [Preferred and minimum sizes](../tests/compare-awt-layout-size.sh)
  are computed on the server for flow, grid, card, border and grid bag layouts.
  These queries include container insets and respect explicit sizes and custom
  layout manager overrides. Flow layout supports baseline measurements.
  Standalone implementations of `LayoutManager` and `LayoutManager2` receive
  child registration and removal callbacks. `doLayout()` runs the manager in
  the guest. The browser uses those child bounds and reports container size
  changes for another layout pass. Automatic placement for subclasses of
  built-in managers still follows the built-in rules. Native peer measurements
  and GridBag baseline sizing can differ from OpenJDK.
- `CardLayout` supports gaps, named cards, first/last and cyclic next/previous
  navigation. Only the selected card receives input. `GridBagLayout` stores
  independent copies of constraints and insets. HTML layout uses spans,
  weights, anchors, fill, padding and column/row overrides. The browser
  limits each axis to 4096 tracks. Grids can use custom baselines and
  left-to-right or right-to-left component orientation. After a browser
  layout report, `getLayoutDimensions`, `getLayoutWeights`,
  `getLayoutOrigin` and `location` use the last measured grid. Before the
  first report, axes are empty and the origin is zero.
- Child bounds use whole CSS pixels relative to the parent content area.
  `getComponentAt` returns the direct child and `findComponentAt` descends
  into visible children. Hit tests use rectangular bounds. Measurements
  normally arrive asynchronously and leave explicit preferred sizes intact.
  On a visible display, `validate()` and `doLayout()` request a layout pass
  and wait for the browser to report bounds and grid geometry. User input
  stays queued until the callback returns. Hidden and detached components
  have no browser measurements.
- `ScrollPane` displays one child in a focusable HTML region. It supports
  scrollbar policies, wheel enablement, position changes and adjustment
  listeners on both axes. The browser clips offsets to the viewport and
  reports the resulting position. Both pane axes and standalone `Scrollbar`
  controls support unit and block increments for arrow and page keys.
  Wheel and pointer scrolling use browser behavior.
- `Choice` and `List` support adding options, querying and changing selection,
  clearing the options and handling item events. A list can allow multiple
  selections. `CheckboxGroup` uses native radio buttons. `TextArea` supports
  rows, columns, scrollbar policy, appending and text changes on commit.
  Browser sessions run `EventQueue.invokeLater` callbacks in submission order
  after startup and between input events.
- HTML buttons invoke `ActionListener` on the server. The application
  can read text field changes and checkbox state and update labels.
  Accessible names and descriptions are reflected in HTML.
- [Browser font measurements](../tests/fixtures/BrowserStyles.java) use the
  CSS font of a displayed component. For transformed fonts the browser
  reports unscaled widths and line metrics in 1/64 CSS pixel units. The
  server applies the transform and superscript offset before rounding.
  Labels, button captions and checkbox text use inline HTML with the font
  matrix. The control and focus outline keep their original orientation.
  Native text editors and select options still use the base CSS font.
- A sized `Canvas` and subclasses of `Panel` or `Applet` that override or
  inherit a custom `paint(Graphics)` draw on server-side ARGB images.
  Panels and applets display the image behind their HTML children.
  A panel can take its initial size from browser layout measurements.
  The HTML client displays a PNG on the first paint and after reattachment.
  Repaints send the bounding rectangle of changed pixels, including alpha.
  Unchanged pixels require no image message. Each axis is limited to 4096
  pixels. Timed repaint requests wake the server display loop even without
  browser input. Pending requests for the same component share the earliest
  deadline. Multiple dirty rectangles can trigger a full paint. A resize
  or reattachment forces an immediate full paint.
  A standalone `Canvas` exposes an image role, accessible name and description.
  Panel and applet backgrounds are hidden from assistive technology.
- [Component listeners](../tests/fixtures/BrowserComponentEvents.java) receive resize, move, show and hide notifications. Browser measurements are applied in batches. Duplicate measurements do not repeat a notification. Programmatic changes currently call listeners synchronously, including in [headless mode](../tests/compare-awt-component-events.sh).
- [Accessible contexts](../tests/compare-awt-accessible-tree.sh) query the current parent, sibling index and children. Accessible states are fresh snapshots. Buttons, labels and menu items use their current label when no accessible name was set.
- [Multiple windows](../tests/fixtures/BrowserFrames.java) keep creation order separate from stacking order. `toFront()`, `toBack()` and browser activation change the active window. `setAlwaysOnTop(true)` keeps a window above ordinary windows without taking their keyboard focus. Owned windows inherit the setting. `toBack()` clears it even while hidden. The browser toolkit supports all combinations of iconification and horizontal and vertical maximization. The headless toolkit reports no always-on-top support and throws `HeadlessException` for frame state queries. Window focus notifications use the opposite component’s enclosing window when available. `getWindows()`, `getFrames()`, `getOwnerlessWindows()` and `getOwnedWindows()` return fresh arrays. The session keeps references to disposed windows so they can be shown again. [Headless window lists](../tests/compare-awt-focus.sh) are empty.
- [Component property listeners](../tests/compare-awt-focus.sh) support global and named registration, removal and listener snapshots. Notifications cover name, foreground, background, font, minimum, preferred and maximum sizes, component orientation, focusability, focus cycle root, traversal policy and provider, window title and the always-on-top setting. Components and menus generate names lazily with separate counters for each kind. An explicit `setName(null)` disables automatic naming.
- [Component sizing](../tests/fixtures/AwtFocusProbe.java) exposes the three size-set flags and returns copies of dimensions. Containers consult `LayoutManager2` for maximum dimensions and alignment. An explicit maximum overrides the layout manager until cleared. Browser layouts can exceed a component’s maximum when the manager allocates a larger area.
- [Focus listeners](../tests/fixtures/BrowserFocus.java) receive gain and loss events with the opposite component when both controls are known. The browser confirms focus before Java observes the new owner. A custom traversal policy can change Tab and Shift+Tab order. [Headless requests](../tests/compare-awt-focus.sh) leave the focus owner unset.
- [Traversal keys](../tests/fixtures/BrowserKeys.java) support forward and backward movement on key press or release. The runtime copies each set, rejects conflicting directions and typed characters, and resolves inherited settings after reparenting. A null component setting restores inheritance. An empty set disables that direction. [Nested providers](../tests/fixtures/BrowserProvider.java) can return control to their parent at either end.
- [Accessible text](../tests/fixtures/BrowserText.java) provides caret and selection offsets, character counts, and character, word and sentence navigation. Edits fire `ACCESSIBLE_TEXT_PROPERTY`. Character bounds and character attributes return null. Point lookup returns -1.
- [Accessible actions and values](../tests/fixtures/BrowserActions.java) queue button clicks and expose scrollbar values, adjustment state, checkbox state changes and list selections. A list entry has its own accessible context. [Menu actions](../tests/fixtures/BrowserMenuAccess.java) use the event queue and preserve the menu hierarchy.
- [Applet input](../tests/fixtures/BrowserApplet.java) includes focus events through `AccessibleComponent`, mouse clicks and typed characters. `showStatus` updates the page status line. The first render reconciles sizes requested in `init()` with the browser or iframe viewport.
- [Mouse and key listeners](../tests/compare-awt-input-events.sh) receive events from the display. Removing a listener during a callback affects subsequent dispatches. The browser supplies CSS pixel coordinates and the server timestamps input on receipt.
- `MouseWheelListener` receives component coordinates, extended modifiers,
  unit or block mode, integer rotation and fractional rotation. Pixel
  deltas use 100 CSS pixels per turn and accumulate across animation frames.
- Menu bars support nested menus, separators, disabled items, checkbox
  items, action commands, and adding and removing items. HTML disclosure
  controls expose the menus to the keyboard. Letter and digit shortcuts
  use Ctrl or Meta with optional Shift when the browser delivers the key.
  A component can own one popup opened by `PopupMenu.show` or a browser
  context-menu event on that component. A tear-off menu can be moved and
  reattached within the page. It stays in the same WebSocket session.
- [Window decoration](../tests/fixtures/BrowserWindowState.java) supports plain `Window` instances and undecorated frames and dialogs. `pack()` and first display make the window and attached children displayable. Hiding preserves this state until disposal. Hiding an owner hides its visible child windows and showing it restores those children. Disposal also disposes owned windows recursively. Changes to decorations on a displayable window throw `IllegalComponentStateException`. Undecorated windows accept uniform opacity through `setOpacity`. Browser rendering rounds opacity to six decimal places. Native window shapes and per-pixel translucency remain unsupported.
- Modal and modeless `Dialog` windows use the HTML dialog element. During
  modal `setVisible(true)`, the server processes input only for the dialog
  and resumes the caller after dismissal. Window listeners can handle
  opening, a close request, and disposal. Without a listener, a close
  request disposes the window. `pack()` delegates sizing to the browser.
  Modality types and native window resizing are outside this subset.

- [Text fields and areas](../tests/fixtures/BrowserControls.java) synchronize editable state, selection direction and caret position in UTF-16 units. Selection changes alone do not fire `TextEvent`. Text areas support insertion, appending and range replacement.
- [Input method events](../tests/compare-awt-ime.sh) support explicit dispatch, listener registration, caret hits and committed character counts in both modes. [Browser editors](../tests/fixtures/BrowserInput.java) deliver composition updates separately from text edits. Input requests expose snapshots of selected and committed plain text and the current insertion offset. Each window or Applet shares a context with its children. Native IME selection, reconversion and screen coordinate queries throw `UnsupportedOperationException`.
- [Component styles](../tests/compare-awt-styles.sh) inherit fonts, colors and cursors from the current parent. Setting a property to null restores inheritance. [Visible components](../tests/fixtures/BrowserStyles.java) query the browser for text advances, ascent, descent and the 256 Latin-1 character widths.
- [Local clipboards](../tests/compare-awt-clipboard.sh) support string selection, transfer flavors, ownership changes and flavor listeners in both modes. Notifications run synchronously in headless mode. Native clipboard and selection access throw `HeadlessException` in headless mode and `UnsupportedOperationException` in browser sessions.
- [Drag and drop](../tests/fixtures/BrowserTransfer.java) supports local transfers, cancellation and external plain text drops. Local transfer objects remain on the server. External file drops and native flavor maps are unsupported.

The Rust migration still lacks custom painting on general containers, native peer sizing,
complete window focus handling, full accessibility and event APIs,
and native input method control. Use `tests/compare-browser.sh --widgets` to run the interactive widget scenarios separately.

## Headless AWT

The Java SE table counts headless declarations. Browser AWT is a separate
compatibility target. The [shared AWT test](../tests/fixtures/BrowserPaintWheel.java)
uses separate CLI and Web AWT builds for gradients, HSB colors, font
selection, measurement and mixed-style text rendering, integer rectangle operations, image readiness,
image priority, reversed image regions, area copies, XOR and screen queries.

- [Integer rectangles](../tests/compare-awt-rectangle.sh) support translation, growth, containment and unions at the limits of signed 32-bit coordinates.
- [Font creation](../tests/compare-font-collection.sh) accepts font files and streams. TrueType collections share their input bytes. The software environment exposes Java logical families and DejaVu families. Font preferences do not change this fixed catalog. Registration belongs to the current Wasm instance.
- [Font properties](../tests/compare-font-properties.sh) include decoding, style and size derivation, transforms and text attributes. `Font.getTransform()` combines the explicit matrix with `TextAttribute.WIDTH` and up to seven levels of superscript or subscript. String bounds, line metrics, glyph vectors and `TextLayout` use the derived font transform. [Mixed-style text](../tests/compare-font-styled-runs.sh) preserves width and baseline shifts for each font run. Integer advances use font hints when available. [Software text rendering](../tests/compare-graphics-text.sh) applies the transform to glyph outlines. Rotated runs in mixed-style layouts and HTML control styling do not yet apply all font transforms. [Text measurement](../tests/compare-font-measure.sh) accepts strings, character arrays and character iterators. Font fallback, localized names and transformed metrics can differ from a desktop JVM.
- [Text decorations](../tests/fixtures/FontStyledRunsProbe.java) support strikethrough, the six underline styles and input method underlines. The renderer uses each run’s foreground paint and recomputes visual spans after justification. Outlines include these lines. Black-box bounds cover glyph ink only. Device pixel alignment can differ under transforms or antialiasing. Dotted and dashed lines use a solid fallback when a single span would require more than 65,536 repetitions.
- [Text measurement and wrapping](../tests/compare-font-measurer.sh) use `TextMeasurer` and `LineBreakMeasurer`. [Styled runs](../tests/compare-font-styled-runs.sh) preserve font, foreground and background changes across line breaks and subranges. Backgrounds follow each run’s visual spans, ascent and descent. `TextAttribute.SWAP_COLORS` uses the current graphics paint when the foreground is missing. With no explicit background it chooses black or white text according to the resulting background brightness. The headless and browser runtimes honor optional OpenType kerning and standard ligatures on fonts with `TextAttribute.KERNING_ON` and `TextAttribute.LIGATURES_ON` in `TextLayout`, `Font.layoutGlyphVector` and `Font.getStringBounds`. `Font.createGlyphVector` keeps the direct glyph mapping. `TextAttribute.TRACKING` adjusts the advance of each resulting glyph in ems after metrics rounding. Values outside the range from −1 through 10 are ignored. `Graphics2D.drawString` uses the same layout for fonts with these attributes. Shaping splits at style boundaries, which can affect joining and ligatures. Complex bidirectional carets and justification can differ from OpenJDK. [Numeric shaping](../tests/compare-numeric-shaper.sh) supports contextual ranges.
- [Glyph vector equality](../tests/compare-glyph-vector.sh) compares both positions and transform matrices. OpenJDK 25.0.2 threw `ArrayIndexOutOfBoundsException` when comparing a pair of two-glyph vectors with a scale on the first glyph. The comparison uses six glyphs on both runtimes and tests the short case separately on JavaWC.
- [Image regions](../tests/compare-graphics-region.sh) support reversed source and destination axes and a background color. [Image operations](../tests/compare-graphics-image-ops.sh) accept transformed and rendered images. A general `RenderedImage` can require a full raster copy. [Image priority](../tests/compare-image-priority.sh) is a stored hint for the software renderer.
- [Area copies](../tests/compare-graphics-copy-area.sh) handle overlapping rectangles. [XOR mode](../tests/compare-graphics-xor.sh) operates on RGB values. Exact behavior on indexed and translucent surfaces remains unverified.
- [Multi-stop paints](../tests/compare-awt-gradient.sh) support linear and radial paint contexts, all three cycle methods, sRGB and linear RGB, transformed bounds and off-center focus. The rasterizer samples in gradient space. Pixel rounding can differ near stop boundaries. [`Graphics2D.setPaint`](../tests/compare-graphics-paint.sh) installs gradients, textures and custom paints for server-side and headless drawing. The renderer requests one raster per horizontal span and reads it from (0, 0). Custom contexts receive the image bounds as device bounds. For lines, paths, polygons and text, the image bounds also serve as approximate user bounds.
- [`FontMetrics`](../tests/compare-font-metrics.sh) uses the software font backend. String and maximum character bounds delegate to the font with the supplied graphics context. The maximum advance uses the full server-side face, including for HTML controls.
- [`MediaTracker`](../tests/compare-media-tracker.sh) tracks image readiness, errors and removal by ID. A wait for pending asynchronous work from a custom provider throws `UnsupportedOperationException`.
- [`Toolkit`](../tests/compare-awt-toolkit.sh) supports image loading, caching and font queries. Image preparation is synchronous. Property lookup covers common English key names with a caller-supplied fallback.
- [`Graphics2D.hit`](../tests/compare-graphics-shapes.sh) tests a device-space rectangle against a transformed path independently of the drawing clip. With `onStroke` enabled, it applies the current stroke in user space first. The same comparison covers `drawPolygon(Polygon)`, `fillPolygon(Polygon)` and raised and recessed rectangles drawn with `draw3DRect` and `fill3DRect`.
- [`Polygon`](../tests/compare-awt-polygon.sh) supports mutable vertex arrays, bounds, containment, intersections and transformed paths. A path iterator captures the vertices when created.
- [`GradientPaint` and `TexturePaint`](../tests/compare-awt-paint.sh) expose paint contexts for two-color gradients and repeated image tiles. The contexts produce packed ARGB rasters. Texture sampling uses nearest neighbors regardless of interpolation hints.
- [`AlphaComposite`](../tests/compare-alpha-composite.sh) exposes all 12 Porter-Duff rules through `CompositeContext.compose`. Conversion through 8-bit ARGB can introduce rounding differences for premultiplied and custom color models. [`Graphics2D.setComposite`](../tests/compare-graphics-composite.sh) applies the same rules to shapes, text and images. `Graphics.setPaintMode()` restores `SrcOver`. `clearRect` uses the background independently of the composite. Installing a custom `Composite` throws `UnsupportedOperationException`.
- [`SystemColor`](../tests/compare-system-color.sh) exposes the 26 headless palette colors. Native palette changes and its specialized serialization format are unsupported.
- [`JobAttributes`](../tests/compare-job-attributes.sh) and [`PageAttributes`](../tests/compare-page-attributes.sh) support their nested attribute constants, range and resolution validation, copying, and locale-dependent paper defaults.
- [`BasicStroke`](../tests/compare-basic-stroke.sh) constructs solid and dashed outlines. [`Graphics2D.setStroke`](../tests/compare-graphics-stroke.sh) applies these outlines and custom `Stroke` implementations in user coordinates before transformation, clipping and painting. The default stroke and zero-width strokes use the thin-line renderer. Zero-width strokes ignore dash, cap and join settings. The software stroker approximates curves and round caps with polygons. Outlines exceeding its complexity limit throw `UnsupportedOperationException`.
- [`Color.createContext`](../tests/compare-awt-contexts.sh) returns a solid ARGB paint context. Applications can supply their own `Composite`, `CompositeContext`, `PrintGraphics` and `PrintJob` implementations. This does not add a native print dialog or automatic installation of custom composites on `Graphics2D`.
- Headless execution exposes `Applet.AccessibleApplet` for type checks and reflection. Constructing an applet still raises `HeadlessException`. The browser creates the live accessible context with role `FRAME` and state `ACTIVE`. `Applet.newAudioClip` returns a silent clip.
- [Identity ICC chains](../tests/compare-color-convert-op.sh) use source-over compositing when both endpoints and every intermediate profile refer to the same object. Indexed output uses the final requested color space for an intermediate image and clips the draw to the supplied destination. [Attached rasters](../tests/compare-attached-raster.sh) use their color model and data elements for rectangular painting. Custom byte layouts whose pixel stride exceeds the size of the compatible one-pixel buffer can raise `RasterFormatException` during graphics creation.
- `ICC_Profile.getInstance(int)` provides metadata for the five standard color spaces. The runtime shares profile objects with their `ICC_ColorSpace` instances. The built-in gray and RGB profiles expose media white points, gamma or tone curves, and RGB matrices based on the OpenJDK 25 profiles. Other JDK distributions can ship different profiles. The four ICC_ColorSpace conversion methods reuse the Rust matrix and tone curve code. Each of the OpenJDK 21 and 25 reference runs covered 396 component values with a maximum difference of 5 unsigned 16-bit units. Identity transforms matched exactly in those runs. The bundled PhotoYCC profile uses separate mAB and lut16 pipelines. The [additional 108 components](../tests/compare-icc-color-space.sh) differed by at most 6 unsigned 16-bit units on both JDKs. The [8-bit image and raster samples](../tests/compare-photo-ycc.sh) matched exactly. Profile reads recognize the bundled binary data with the OpenJDK 21 and 25 platform signatures. Stream reads limit the declared size to 16 MiB. File operations use the Java file stream permissions. The profile reader accepts edits to supported tags on the bundled layouts. Java 25 rejects changes to built-in singletons. [Edited RGB matrices and tone curves](../tests/compare-icc-transform.sh) affect conversions through explicit `ICC_ColorSpace` instances, including component and direct color models. The Java 21 and 25 targets reproduce the reference JDKs’ `NullPointerException` when writing packed ARGB into a byte component model with a noncanonical ICC gray space. The unsigned short gray path uses the model’s linear luminance weights. [`ColorConvertOp`](../tests/compare-icc-operator.sh) snapshots the supplied RGB and gray profile matrices and curves once per filter call. It preserves the selected profile when creating the destination image and reuses the transform for each scanline. For two-profile 8-bit RGBA conversions, Rust reproduces the reference JDKs’ fixed-point alpha division and rounds the output curve before premultiplication. Rebuilt tag order and header timestamps can differ from OpenJDK.
- [Paragraph direction and justification](../tests/compare-font-direction.sh) support `TextAttribute.RUN_DIRECTION`, signed `BIDI_EMBEDDING` levels and the `JUSTIFICATION` ratio. Layout applies `NUMERIC_SHAPING` to a private copy of the text. For right-to-left paragraphs, visible advance excludes whitespace at the visual left edge. [Justification](../tests/compare-font-justify.sh) distributes spacing by font size, prioritizes Java whitespace, and excludes trailing logical whitespace. Without adjustable spaces it uses the interior sides of BMP Han ideographs, Hangul syllables and CJK compatibility ideographs. The caret position bisects the resulting gap. Custom glyph justification priorities and script-specific limits remain incomplete.
- `TextLayout.CaretPolicy` selects the strong caret from two hits using their bidirectional levels. Horizontal layouts derive baseline offsets from the first text font or, for an all-graphic line, the first graphic. Each query returns a fresh array. [Visual caret navigation](../tests/compare-font-layout.sh) uses bidirectional runs for left and right movement and for `getVisualOtherHit`. Offset-based movement applies the caret policy both before and after moving. The horizontal layout uses glyph advances to skip zero-width stops. Vertical layout is unavailable.
- `GraphicAttribute` supports custom subclasses, bounds, outlines and justification information. `ImageGraphicAttribute` draws an image relative to its origin. `ShapeGraphicAttribute` fills or strokes a shape, using its original bounds for layout. Drawing uses the existing `Graphics2D` shape support. [Inline graphics](../tests/compare-font-replacement.sh) use `TextAttribute.CHAR_REPLACEMENT` in a map or attributed iterator. Each replaced UTF-16 unit contributes its own advance, bounds, outline and draw callback. Text measurement and line breaking use the replacement width. The [browser drawing example](../tests/fixtures/BrowserPaintWheel.java) also checks repeated shape replacements in headless mode.
- `TransformAttribute` copies affine transforms on construction and retrieval. A null or identity transform compares equal to `TransformAttribute.IDENTITY`. Its custom Java serialization format is unavailable.
- `GlyphMetrics` stores horizontal or vertical advances, side bearings, glyph type and an independent copy of the supplied bounds. [Horizontal glyph vectors](../tests/compare-font-glyphs.sh) return physical glyph metrics and validate glyph indices. Per-glyph justification information is null.
- `GlyphVector` supports reading glyph codes, character indices and positions in bulk, including the final position after the last glyph. `GlyphJustificationInfo` validates and stores grow and shrink limits. The built-in layout currently applies its own spacing rules.
- `RectangularShape` exposes the frame, extrema and center. Rectangles support point and region tests, outcodes, expansion, and intersection and union with separate or shared destinations. `Rectangle2D.intersectsLine` accepts four coordinates or a `Line2D`. Built-in rectangles support cloning, equality and hashing.
- `RoundRectangle2D.Float` and `RoundRectangle2D.Double` support mutable frames and arc diameters, containment, intersection and transformed paths. Geometry calculations clamp the absolute arc diameters to the frame. The getters retain the supplied values.
- `Ellipse2D.Float` and `Ellipse2D.Double` support point and rectangle tests, bounds, cloning, cubic path segments and flattened path iteration. `FlatteningPathIterator` subdivides quadratic and cubic curves as the iterator advances, respecting the requested flatness and recursion limit.
- `Line2D.Float` and `Line2D.Double` support mutable endpoints, orientation, intersection, distance to the segment or infinite line, bounds, cloning and transformed path iteration.
- [`ConvolveOp`](../tests/compare-convolve-op.sh) supports zero-filled and unchanged edges, translated rasters and standard image layouts. It reproduces the signed 16-bit grayscale behavior observed on Linux OpenJDK 21 and 25. Accumulation uses double precision, so arbitrary fractional coefficients can round differently from native fixed-point kernels. Default byte-indexed destinations use ordered dithering, including for opaque image transfers. Cross-color-space conversion remains incomplete. Bitmask palettes expand to 32-bit ARGB even when OpenJDK would select a custom 25-bit model.
- `ByteLookupTable` and `ShortLookupTable` apply one table to all components or one table per component. A two-dimensional constructor copies the outer array and shares each row. `lookupPixel` supports in-place updates. `LookupOp` applies these tables to rasters and buffered images.
- `Kernel` stores a copy of the supplied coefficients. Standalone `DataBuffer` implementations support byte, signed and unsigned short, integer, float and double samples. They can allocate banks or wrap existing arrays with per-bank offsets. `getBankData()` copies the outer array and shares the sample arrays. Convolution filters remain unavailable.
- `SampleModel` supports scalar, pixel, region and single-band reads and writes through a supplied `DataBuffer` using integer, float or double values. The `getDataElements` and `setDataElements` overloads use byte, short or integer arrays for pixels and regions. A single-pixel packed model transfers the entire storage element even when only some bands are selected. Model equality and hashing use the public layout. Coordinates are relative to the model. For a translated raster subtract its sample model translation from the raster coordinates.
- Built-in color models can create compatible sample models and independent writable rasters. `SampleModel.createDataBuffer()` allocates independent storage with the selected layout and stride. For standard byte RGB and RGBA layouts, these factories use increasing band offsets even when the original image stores BGR or ABGR.
- `BufferedImage.getAlphaRaster()` and `ColorModel.getAlphaRaster` expose a writable view of a separate alpha band, including on subimages. Opaque and indexed images return `null` even when a palette entry is transparent. Built-in color models check the transfer type, band count and layout in `isCompatibleSampleModel`. The raster check also considers component precision or palette capacity.
- `Raster.getDataBuffer()` shares storage with the image, its subimages and translated rasters for the 13 standard `BufferedImage` types. `BufferedImage.getData()` creates an independent copy. Integer buffers expose their live `int[]`. For image-backed byte and unsigned short buffers, use `getElem` and `setElem`. Direct array access throws `UnsupportedOperationException` because the runtime packs these samples into integer cells. Custom codec layouts with reordered channels are unsupported.
- `createChild` and `createWritableChild` support rectangular views with independent origins. For standard images, pass `null` to keep the original layout or an array of band indices to select and reorder channels. Nested views share the original storage. `createSubsetSampleModel` and `createCompatibleSampleModel` preserve the selected channel order. Packed images still transfer a whole pixel through `getDataElements` and `setDataElements`. The four `createCompatibleWritableRaster` overloads allocate independent storage.
- `WritableRaster.setRect` and `BufferedImage.setData` clip sample copies to the destination. For byte-interleaved BGR and ABGR copies with unordered channels, clipping the left or top edge reduces the extent but keeps the original source origin, matching OpenJDK 25. The raster overload of `setDataElements` requires the whole source to fit. `BufferedImage.getData(Rectangle)` preserves the requested coordinates. A subimage’s no-argument `getData()` preserves its parent sample model and copies only the visible pixels. `copyData(null)` returns the same kind of independent snapshot.
- `getPixels` and `setPixels` transfer logical bands in scanline order. `getSamples` and `setSamples` transfer one band. These region operations support `int[]`, `float[]` and `double[]`. The rectangular overloads of `getDataElements` and `setDataElements` use the raster's transfer format (`byte[]`, `short[]` or `int[]`). For example, an integer ARGB image transfers one packed integer per pixel through `getDataElements` and four samples per pixel through `getPixels`.
- Swing and its subpackages are excluded, including headless Swing.
- Java 9 and later expose the 30 public `java.awt.desktop` types as headless stubs.
  Event constructors and concrete methods declared by the package, including
  enum `values()` and `valueOf(String)`, throw `UnsupportedOperationException`.
  Enum constants can be referenced and applications can implement callbacks.
  The runtime does not deliver desktop events. The separate `java.awt.Desktop`
  class is outside this package. Java 8 has no `java.awt.desktop` package.
- Excluded interactive AWT packages include `java.awt.datatransfer`, `java.awt.dnd`, `java.awt.event`, `java.awt.im`, and `java.awt.im.spi`, along with windows, controls, GUI layout, keyboard and pointer control, screen automation, and onscreen buffer strategies.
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

- Printer discovery uses `--ipp-uri` (`ipp://` or `ipps://`) to select a single destination. Omitting the option exposes no printers. Print dialogs, remote printer enumeration, and desktop printer drivers are unsupported.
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

## JAR and WAR loading

- Packaged Spring Boot launchers require each nested ZIP to be stored without compression in the outer archive (deflated libraries remain available only as outer archive resources), require an explicit ZIP directory entry for the application classes directory (otherwise its files are available only by their full outer archive paths), and use `classpath.idx` only for exploded deployments.
- For Spring Boot loader classes (`LaunchedClassLoader`, `JarUrlClassLoader`, `LaunchedURLClassLoader`), JavaWC handles resource lookup through its linked archive tables and does not implement all methods declared by those classes.
- Ordinary WARs load only files with a lowercase `.jar` suffix directly inside `WEB-INF/lib/`, and a plain `.war` uses the web layout even with `--entry`.
- Malformed headers and sections in the application manifest cause compilation to fail, as can malformed class files and unsupported runtime APIs.
- A custom system loader may [supply the launcher agent](../tests/compare-alternate-agent.sh) even when its class file is absent from the linked class path. The runtime searches the returned class for a declared `agentmain(String, Instrumentation)` before trying `agentmain(String)`. A failed invocation aborts startup. Loading new class bytes requires Wasmtime.
- `Launcher-Agent-Class` is ignored for Java 8 targets, module launches, and ordinary servlet WAR deployments.
- `Instrumentation` transformers do not receive class bytes; JavaWC reports no redefinition, retransformation, or native-prefix capabilities, and class or module eligibility queries do not grant them.
- `Instrumentation.getAllLoadedClasses()` and `getInitiatedClasses(loader)` retain class mirrors for the deployment's lifetime and cannot reproduce HotSpot's internal class inventory, class unloading, or every implicit resolution performed during JVM verification.
- `Instrumentation.getObjectSize()` estimates shallow size using a 12-byte instance header, 16-byte array header, 4-byte references, and 8-byte alignment; estimates for Rust-backed types, runtime-defined classes, and VM-specific layouts can differ from HotSpot.
- JavaWC omits the JVM's native instrumentation diagnostics and some reflection frames.
- `appendToSystemClassLoaderSearch` and `appendToBootstrapClassLoaderSearch` cannot compile new classes at runtime in native output (Wasmtime is required, with external JARs supplied via `--allow-dir`), and appending a JAR does not replace a class already resolved from the deployment or retry a failed verification.
- When a dependent class is defined from embedded linkage data because an appended bootstrap JAR changed a direct supertype, public class resource lookups still return the generated class stubs.
- With no initial bootstrap class path, `appendToBootstrapClassLoaderSearch` additions do not publish ordinary resources through the Java class loader API.
- Package and class conflicts involving bootstrap additions or nested application classes need further verification, and modifying named modules remains unsupported.
- Numeric `jdk.util.jar.version` values are clamped to the range from 8 through the selected Java target. With multi-release lookup enabled, an effective version above 8 searches down to and including `META-INF/versions/8/`. Version 8 uses base entries directly. Compiled Wasm artifacts record the supplied JAR settings at compile time, so passing properties when launching an existing Wasm cannot relink its classes.
- For `PropertiesLauncher`, an archive manifest cannot select an absolute external JAR—archive-supplied search paths stay under the launcher home, and absolute external paths must be supplied explicitly at compile time on direct runs.
- The [PropertiesLauncher wrapper](../tests/compare-boot-wrapper.sh) is selected at compile time from `loader.classLoader` or the `Loader-ClassLoader` manifest attribute. JavaWC tries declared constructors in order of `(ClassLoader)`, `(URL[], ClassLoader)` with an empty array, then `()`. The wrapper becomes the thread context loader before the main class lookup.
- For `PropertiesLauncher`, the target release and explicitly supplied configuration properties (`loader.home`, `loader.config.name`, `loader.config.location`, `loader.path`, `loader.main`, `loader.classLoader`, `loader.args`, and `loader.system`) are embedded at compile time as defaults in the Wasm artifact; a runtime `-D` overrides the property default without changing the linked classes, and older artifacts must be recompiled to retain these defaults.
- The runtime does not read the host environment implicitly when resolving `loader.args`; it checks only `-Dloader.args` and explicit environment entries named `loader.args`, `loader_args`, and `LOADER_ARGS`.
- Compiled Wasm artifacts embed local resources and compile-time launch choices (entry class, archive paths, and configuration selected via `-D` and `--allow-env`); private files and secrets must be kept out of these inputs.
- Embedded Boot resources use a virtual `/deployment` path in `jar:nested:` URLs and external dependencies use virtual `@external/` origins in the Wasm rather than the original archive path.
- For Spring Core 7.1.0, the first Wasmtime compilation can take several minutes and use several GiB of memory.

## Run an application from a binary archive

JavaWC always returns `null` from `System.getSecurityManager()`, including
for Java 8, 11 and 17.
Setting `java.security.policy` does not import permissions into the CLI.

- Select the system class loader with `-Djava.system.class.loader=CLASS` on the archive input. Conversion checks for a valid loader class and a constructor accepting a `ClassLoader`.
- The system loader and Boot wrapper can [define an alternate main class](../tests/compare-alternate-main.sh) under the configured binary name. The runtime shares the current thread and context loader across Wasm images and dispatches the method on the returned class. For class-path JARs and PropertiesLauncher wrappers, the loader can supply a class absent from the archive or replace a class without a main method. Module launches still require a linked entry point.
- For [Java 25 entry classes defined at runtime](../tests/compare-loader-main-hierarchy.sh), the ordinary launcher searches superclasses and interfaces. A private or non-void `main(String[])` permits a fallback to `main()`. An inherited static entry point initializes the launch class before invocation.
- For Java 25 [instance entry points](../tests/compare-inherited-main.sh), the launcher checks for an abstract class, a non-static member class and a missing or private zero-argument constructor in that order. Diagnostics name the class or interface declaring `main`, including when a custom system loader defines the launch class.
- The ordinary launcher reports initialization and constructor failures directly. It removes one reflection wrapper from constructor and main exceptions, preserving any wrapper thrown by application code. Exceptions escaping main reach the thread or default uncaught exception handler even when a runtime-defined class registered the handler in another Wasm module.
- `java.class.path`: set to the artifact path passed to `javawc-cli run`, which is the Wasm path when running a compiled command.
- Manifest `Main-Class` requirement: JAR inputs (except explicit display entries, nested libraries, and WARs) require a manifest with a non-blank `Main-Class` before compiling or running, even when `--entry` is used or on Spring Boot JARs with only `Start-Class`.
- Launch diagnostics: launch failures for ordinary JARs report only the English messages of the selected OpenJDK profile.
- Compile-time rejection: malformed classfiles, an unsupported entry class version, unsupported runtime APIs, and platform APIs with no runtime declaration can fail compilation.
- `LinkedTransferQueue` snapshots waiter identities for traversal. Iterator removal unlinks that specific entry from the original queue and wakes a blocked producer. Concurrent additions after iterator creation are invisible to that iterator.
- `SubmissionPublisher` dispatches subscriber tasks through the configured executor. Its shared monitor can serialize callbacks across subscribers. Interrupt handling during a blocked `submit` and cancellation timing for `consume` futures have not been compared with OpenJDK.
- [`ClassFile.verify`](../tests/compare-classfile-verify.sh) accepts bytes, paths and parsed models. It checks constant pool references, duplicate interfaces and members, member names, constant value types and conflicting attributes. A parsed model can report several errors in one pass. Each attribute table tracks repeated names using the same rules as `AttributeMapper.allowMultiple()`. The model retains the order of duplicate entries. The verifier measures standard attribute payloads within their declared bounds. It checks the type of each `ConstantValue` and the local variable capacity of each `Code` attribute, including duplicates. The first occurrence supplies the decoded model for non-repeatable attributes. Later bodies can still contain undetected semantic errors, such as invalid nested references. Truncated payloads may fail during parsing. For classfile versions 51 and later it also checks method bytecode and stack maps. The API skips bridge method bodies during verification. The class loader still verifies them. The runtime caches diagnostics on the model and creates fresh Java errors on each call. Reference checks use known runtime superclasses. Custom hierarchy resolvers, unresolved external classes, legacy frame inference and some structural checks remain unsupported. Diagnostic wording differs from OpenJDK.
- `java.lang.classfile` supports reading a class from a path, hierarchy resolvers and constant pool entries. `ClassFile.withOptions` inherits settings by option kind. The last option of each kind wins. `DROP_DEBUG` suppresses local variable and generic local variable elements. `DROP_LINE_NUMBERS` suppresses line elements independently. Both preserve raw code attributes. Other generation policies remain incomplete. See [the comparison cases](../tests/compare-lang-runtime.sh).
- Malformed classfile resources: when defects prevent a valid virtual declaration, the exposed resource contains at most the first eight header bytes, so defining that shortened resource can report truncation even when loading the original class reports a more specific error.
- Directory symbolic links: when scanning manifest `Class-Path` directories (and Spring Boot `loader.path`), the compiler skips symbolic links with broken targets, targets outside the class path root, or links back to an ancestor.
- AOT native code cache (Linux): running an archive directly still converts it to Wasm, and runtime-generated Wasm modules are still regenerated to compute the lookup key before reusing cached `.cwasm` files; the cache directory must be kept private and outside guest mounts.

### Wasm scripts

Only immutable numeric globals from the import module `bindings` are
accepted. Each name is read from the evaluation context, with engine
bindings taking priority over global bindings. Use `Integer`, `Long`,
`Float` and `Double` for `i32`, `i64`, `f32` and `f64` respectively.
A function returns `null`, one boxed value or an `Object[]` in result order.
Missing functions throw `NoSuchMethodException`. Compilation, linking
and execution failures throw `ScriptException` with a cause.

Scripts have no WASI or host function imports. Each instance has up to
16 MiB of linear memory, one table of up to 16,384 entries and 10 million
Wasmtime fuel units shared by startup and all calls. Source and binary
modules are limited to 1 MiB each. These limits do not cover compiler
memory or the combined size of all instances.

### Strings and streams

- `System.in`: servlet deployments without a standard input see EOF; the raw input descriptor reports zero available bytes and reads on demand, so availability estimates count only already-buffered bytes.
- Standard file descriptors: closing a descriptor affects only the guest, and standard streams are non-seekable even when the host redirects them to a regular file.
- `ObjectInputStream`: application-defined serialization hooks are in progress.
- `ObjectInputFilter`: changes through `System.setProperty` do not affect the startup `jdk.serialFilterFactory` value, and filter checks do not provide full JDK filtering for untrusted streams.

### ZIP and JAR processing

- Duplicate signed class entries: compilation rejects a modified earlier copy when binding duplicate classes, even if the selected copy still matches the signed digest.
- `.class` resource lookups: return virtual class files without method bodies.

### Character encodings

- JavaWC intentionally excludes the X11-only `x-COMPOUND_TEXT` charset and its aliases. For Java 8, `Charset.availableCharsets()` lists 170 entries compared with 171 on the tested Linux OpenJDK 8. The tested Java 11, 17, 21 and 25 releases each list 173 in both implementations.
- `x-JISAutoDetect`: the Windows choice of `windows-31j` is unverified on Windows.
- Binary path: framework startup, dynamic class definition, and the rest of the Java standard library are in progress.
- Java 21 preview string templates support custom `Processor` implementations and `Processor.of`. The sealed `Processor.Linkage` interface permits only `FormatProcessor`. Direct calls to `FormatProcessor.linkage` use the formatter conversions supported by the runtime.
- Lambda diagnostics: hidden class identifiers in diagnostics are local to the compiled image and can repeat across attempts.
- Serializable lambdas (`altMetafactory`): the capturing class must be available to the linker, and captured objects must have supported serialization layouts.
- `ConstantBootstraps.primitiveClass`: does not reproduce an OpenJDK 25.0.2 initialization cycle failure in `PrimitiveClassDescImpl` on a cold call.
- [`MethodType.fromMethodDescriptorString()`](../tests/fixtures/MethodTypeDescriptorProbe.java) distinguishes malformed descriptors, unknown primitive tags and invalid argument or return types. Java 25 reports a signature error for arrays of `void` and arrays exceeding 255 dimensions. Java 21 throws `IllegalArgumentException` without a detail message in those cases. The descriptor comparison covers OpenJDK 21 and 25. The [factory comparison](../tests/fixtures/MethodTypeFactoryProbe.java) also checks slot counts and validation order on OpenJDK 25.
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
- Java 25 [ScopedValue keys](../tests/compare-scoped-keys.sh) use OpenJDK's hash sequence and `java.lang.ScopedValue.cacheSize` settings. Each Java thread lazily caches bindings in two candidate slots per key. JavaWC prefers an empty primary slot and otherwise replaces the secondary slot. Entering and leaving a scope invalidates affected slots, including on exceptional exit. [Invalid integer text](../tests/fixtures/ScopedValueInitProbe.java) causes an initial `ExceptionInInitializerError` and subsequent `NoClassDefFoundError` with the saved cause. Recompile archives that share thread or scoped value objects with runtime-defined classes to use the updated layouts.
- [Thread-local callbacks](../tests/fixtures/CrossImageThreadLocalProbe.java) retain their defining Wasm module when a different module reads the value, initializes a supplied key, or copies an inheritable value at thread construction. Recompile archives to include the original module grants for these callbacks.
- The archive and dynamically defined classes [share the thread queue](../tests/compare-cross-image-thread.sh) within a Wasmtime store. A thread can run a task and uncaught exception handler created in another Wasm module. When a reflective callback joins a child, the scheduler runs ready threads inside that callback until the wait ends. Nested Rust callbacks must return in stack order, so waits that depend on resuming an outer callback first can still stall. Recompile existing archives to use the shared scheduler.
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
- Older Wasm modules calling `split-string` use the same UTF-16 matching and splitting rules as `Pattern.split`. The legacy import carries no target release, so it uses Java 25 character tables and returns null for an invalid expression.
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
- Servlet HTTP/2 server push is out of scope. Requests and HTTP request wrappers return `null` from `newPushBuilder()`. The Java HTTP client can still receive server pushes.

### JSP compilation

- **Build-time compilation**: Only a subset of JSP is translated at build time; updating a page requires rebuilding the WAR, `ServletContext.addJspFile(name, path)` does not trigger JSP translation, and `jsp_precompile` is treated as an ordinary query parameter that never suppresses rendering or requests recompilation.
- **JSP declarations, scriptlets, and tag files**: Java declarations, recursive tag file expansion, and scripting inside tag files or tag bodies are unsupported; scriptlets are listed as unsupported overall (when present, intervening EL expressions and JSP actions separate Java scriptlet blocks), and EL, JSP buffering, and the Pages API have partial coverage.
- **Static includes**: Limited to 64 nested files and 16 MiB of expanded input per page.
- **TLD resolution and tag translation** — The translator resolves libraries and functions locally without fetching TLD URIs. It applies the standard `ScriptFreeTLV` and `PermittedTaglibsTLV` checks at build time. It does not execute arbitrary Java validators. In JSP documents it recognizes JSP elements by namespace URI, including aliases that Jasper 11.0.27 missed in [three test cases](../tests/compare-jsp-tlv.py). `JspIdConsumer.setJspId` uses a `javawc`-specific identifier format.
- **`PageContext` and `pageContext` EL object**: Java `PageContext` support remains incomplete; only selected Servlet properties are resolved through `pageContext`, and the EL `pageContext` resolver attribute has a page-local identity with no Jasper methods.
- **`PageContext.getELContext()`**: Standalone applications supplying their own `PageContext` do not yet receive the live maps used by `ImplicitObjectELResolver`, strict lookup uses an English exception message, and on generated pages `getFunctionMapper()` resolves unknown names to `null` initially before becoming `null` after a regular inline EL expression is evaluated.

<a id="jsp-runtime-factory"></a>

- **JSP runtime factory and runtime EL**. Standalone archives start without a default `JspFactory`. The built-in `ELProcessor` parses expressions at runtime. `ExpressionFactory` supports value and method expressions. Provider selection through properties remains unavailable. See [the EL comparison cases](../tests/compare-el.sh).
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
- **JSTL SQL** — The [transaction](../tests/fixtures/sqlTransaction.jsp) and [data source](../tests/fixtures/sqlSource.jsp) comparisons cover dynamic isolation levels, JDBC URLs, and comma-delimited connection settings after a failed JNDI lookup. An application-provided `InitialContextFactory` can supply a named `DataSource` under `java:comp/env`. The tests cover successful lookup, a null binding, and a wrong type at either lookup step. Provisioning a container-managed data source from the deployment descriptor remains outside this coverage.
- **JSTL XML**: For `x:forEach step="2"`, `javawc` visits the first and third nodes as specified by Jakarta Tags, whereas Tags 3.0.1 on Tomcat visits the second and third; XML filters using the SAX reader supplied to the JAXP identity transformer are pending comparison.
- **`fmt:requestEncoding`**: Calls after reading parameters are ineffective per the Servlet contract, whereas Tomcat 11.0.27 changes the reported encoding name after form parsing while retaining decoded values; unsupported encodings raise the Servlet exception directly without a JSP exception wrapper.
- **JSTL Functions (`fn:*`)**: General EL coercion and invalid argument exceptions remain incomplete, and calls are limited to 64 expression levels including the leaf argument.
- **Built-in Servlet server and connections**: Accepts cleartext HTTP only, and on persistent connections JavaWC closes the connection immediately after a short fixed-length response body instead of keeping it open (unlike Tomcat 11).
- **Default error pages and async listener failure**: Default HTML error page formatting differs from Tomcat, and request attribute listener failure handling differs from Tomcat 9.0.118 on idle requests with an unhandled asynchronous error, where Tomcat 9.0.118 closes the connection.
- **`HttpServletRequest` headers and locales**: The Wasmtime server exposes header names in lowercase. For `getLocale()` / `getLocales()`, older WAR images importing `servlet-request-locales` must be recompiled to change their fixed locale limit, `Accept-Language` scripts such as `Hant` are stored as legacy variants by default, and the `org.apache.tomcat.util.http.parser.StandardAcceptLanguageParser` flag to use `Locale.forLanguageTag` is read once at deployment startup.
- **`Locale.LanguageRange.parse` and ISO tables**: `LanguageRange.parse` reads keys and input ranges through collection snapshots (so custom collections distinguishing iteration from `toArray()` can observe a different access pattern), built-in alias tables track OpenJDK 8u472-b08, 11.0.29+7, 17.0.17+10, 21.0.2+13, and 25.0.2 (so other patch levels may differ), ISO tables use fixed-width data from OpenJDK 25 (with `AN`/`ANT` added for Java 8), and `Locale.IsoCountryCode` uses a single enum class so reflection on constant-specific subclasses differs from OpenJDK.
- **Servlet form parsing and dispatch queries**: URL-encoded parameter parsing accepts up to 1,000 parameters and 2 MiB of form data; dispatch query parsing encodes literal characters in the target query using the request charset before decoding percent escapes, whereas with no charset set Tomcat 11 uses ISO-8859-1 for encoding and UTF-8 for decoding (where a literal `é` can fail while `%C3%A9` succeeds).
- **Multipart upload locations**: A relative multipart location selects an existing directory beneath `ServletContext.TEMPDIR`, and an absolute guest location requires a matching WASI preopen.
- **Servlet lifecycle and dispatchers**. For `addServlet` with a supplied instance, `@PreDestroy` callbacks run only for declaring classes whose lifecycle metadata the container already processed for a managed instance. Path-based dispatcher lookup returns `null` during servlet startup and shutdown. Named lookup is available during startup.
- **Programmatically registered context listeners**. JavaWC applies Servlet 6 read access to every descriptor version, including `javax.servlet` applications. Listeners can read the effective major and minor versions, class loader, session timeout, default and effective session tracking modes, JSP configuration descriptor, and request and response character encodings. Tomcat 9 and 10.0 reject these nine queries. JavaWC still rejects servlet and filter registration queries, session cookie configuration access, and restricted registration and configuration changes with `UnsupportedOperationException`.
- **Embedded WAR resources, static files, and recompilation**: WAR `WEB-INF/classes` and library `META-INF/resources/` expose virtual class declarations (including a digest identifying the linked implementation) across `ServletContext` and class loader lookups, `ServletContext.getRealPath()` returns `null` for embedded files, MIME lookup checks `web.xml` mappings, the target OpenJDK extension table and [Web fallbacks](../src/wasm/archive_runtime/web/mime_types.rs) in that order. Static file content types are stored at compile time. The Web fallbacks do not affect `URLConnection`. Timestamp-only `If-Range` requests always receive the full file instead of a partial response (because ZIP timestamps can be reused across deployments), and older compiled WAR artifacts must be recompiled for missing-static-resource filter routing, asynchronous/error default-servlet redispatch, empty-path dispatcher `IllegalArgumentException` checks, and updated static-file content types.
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

- Legacy Java EE (`javax.*`) references resolve to `jakarta.*` equivalents by default; disabling this with `--disable-javax-to-jakarta` requires the original API classes to be available.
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
- [HTTP stream interruption](../tests/compare-http-subscriber-interrupt.sh) uses Flow for `BodyHandlers.ofInputStream()` in both `send` and `sendAsync`, as well as for `BodySubscribers.ofInputStream()` and `ofLines()`. A read interrupted while taking the next list of buffers cancels the subscription and restores the interrupt flag. For direct HTTP/1.1 streams, a subsequent read reports the cancellation cause and either the byte count for fixed-length and close-delimited bodies or the current chunk parser state. [HTTP/2 stream cancellation](../tests/fixtures/Http2StreamInterruptProbe.java) resets the affected stream and allows connection reuse. On a subsequent read Java 25 reports the cancelled stream ID, while the Java 21 profile leaves the cause unset. Comparisons cover OpenJDK 21 and 25 with HTTP/1.1, h2c and HTTP/2 over TLS.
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
- **HTTP/1.1 case variants of `HEAD`** preserve the method spelling and yield an empty body. If the transport expects unread body bytes for a method such as `HeAd`, JavaWC closes that connection and may reuse fewer connections than OpenJDK.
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
- By default, `javax.json` references resolve to `jakarta.json` (unless `--disable-javax-to-jakarta` is used); with this mapping enabled, `javax.json.provider` and `javax.json.JsonConfig.keyStrategy` act as fallbacks when the corresponding `jakarta.json` setting is absent.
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
- For XSD references, JavaWC consults `LSResourceResolver` first. Automatic retrieval requires both JAXP external schema access and guest permissions. Remote JARs are excluded. The `EntityResolver2` adapter does not retrieve missing DTDs. Entity limits remain in force.
- JavaWC accepts valid [DOM ID output and StAX subtrees](ISSUES_OpenJDK.md#validation-dom-stax) that the tested OpenJDK releases reject.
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
- Kerberos keytabs: only a subset of Kerberos configuration (`[libdefaults]` settings `default_keytab_name` and `allow_weak_crypto`, explicit file paths, and `user.home/krb5.keytab`) is supported. Explicit configuration and keytab paths always resolve within WASI guest mounts. When no explicit configuration or guest `java.home` configuration is present, a guest mount covering `/etc/krb5.conf` takes precedence. Unix hosts supply that one system file only when the path is unmapped. This does not expose host keytabs or configuration includes.
- `KeyTab.getKeys`: retains no key cache and reads the current file on each call; if reading or parsing fails, it returns an empty result even after a prior successful read, intentionally differing from the Java 25 fallback recommendation (updates must be installed by atomically replacing the file).
- OpenSSL build requirement: building the CLI requires development headers and libraries for OpenSSL 1.1.1 or later.
- `javax.crypto.Cipher` and `SecretKeyFactory`: built-in cipher support is limited to AES (ECB and CBC with `NoPadding` or `PKCS5Padding`; CTR, CFB, CFB8, OFB, and GCM with `NoPadding`) and explicitly constructed `NullCipher`; application providers can supply additional `CipherSpi` implementations. Built-in `SecretKeyFactory` support (DES, DESede, PBE, PBKDF2) does not imply cipher support.
- `EncryptedPrivateKeyInfo` handles numeric algorithm identifiers. Each base-128 subidentifier, including the combined first two arcs, must fit a signed 32-bit integer. The [OID comparison](../tests/fixtures/EncryptedOidProbe.java) covers multi-byte subidentifiers and malformed DER.
- `KeyPairGenerator` and `KeyFactory` use the built-in OpenSSL algorithms by default. Select a guest service explicitly with a provider object or a registered provider name. Automatic failover between providers is incomplete.
- `KeyStore.Builder` accepts an initialized store or a file on a WASI guest mount. File factories recognize JKS and PKCS#12. Builders load on first use and cache the store or the failure. PKCS#12 persistence of secret-key entries remains unavailable.
- Application providers can implement `AlgorithmParametersSpi` and `AlgorithmParameterGeneratorSpi`. The built-in SUN DSA and SunJCE Diffie-Hellman services use OpenSSL for parameter generation and DER encoding. Other parameter generators require an application provider.
- DH and DSA parameter generation and DSA key generation use OpenSSL randomness even when the caller supplies a `SecureRandom`. OpenSSL chooses the seed length independently of `DSAGenParameterSpec.getSeedLength()`. The DSA key generator checks caller-supplied domains with OpenSSL before use. Platform provider policies may restrict which sizes and domains are accepted.
- X.509 certificate selection includes public key encodings, algorithm OIDs, extended key usage, private key validity and policies. Subject alternative names, name constraints and path-to-name checks remain incomplete.
- Application PKIX checkers run from issuer to target after OpenSSL validation. An application checker cannot override a critical extension rejected by OpenSSL. The revocation checker API is incomplete.
- `KeyAgreement` selects a provider at lookup time. SunJCE implements two-party DH. SunEC implements ECDH and, from Java 11, XDH, X25519 and X448. These services use platform OpenSSL with runtime key handles. They accept the parameters supplied by the keys. Explicit parameter overrides, intermediate DH phases and deferred selection by key are unsupported. The string overload of `generateSecret` supports `TlsPremasterSecret` and, on Java 25, `Generic`.
- JSSE handshake listeners: run synchronously in the guest.
- Native `KeyManagerFactory`: requires a key store and password; loading multiple key stores through `KeyStoreBuilderParameters` is not yet supported.
- <a id="tls-trust"></a>`SSLContext`: built-in client and server engines support only TLS 1.2 and 1.3; enabled and supported cipher suites reflect the platform OpenSSL provider, and default trust verification (`SSLContext.getDefault()`, `getInstance("Default")`, or a `null` trust manager array) uses the host's trust configuration. JavaWC ships no CA bundle.
  - Windows uses the current user's certificate chain engine and SSL policy, including inherited machine roots. macOS uses Security.framework with the SSL policy for the peer's role. Both restrict network retrieval during chain building. OpenSSL checks the approved path and applies the configured endpoint checks. An OS rejection ends verification.
  - Linux and other hosts use OpenSSL's default CA file and directory. A nonempty host `SSL_CERT_FILE` or `SSL_CERT_DIR` selects OpenSSL's configured paths on all platforms. Explicit application trust managers and trust anchors take precedence.
  - `getAcceptedIssuers()` lists Windows ROOT certificates, macOS anchor certificates or loaded OpenSSL certificates. This list need not reflect every local policy decision. JavaWC does not automatically load a host JDK's `cacerts`.
- `HttpClient` `SSLParameters`: omits the signature scheme and named group arrays.
- `AlgorithmConstraints` callbacks in compiled archives: older Wasm artifacts must be recompiled to export and enable the constraint callbacks for `HttpClient` and TLS key/certificate checks.
- `AlgorithmConstraints` for TLS: signature key type checks pass `null`; certificate signatures other than RSASSA-PSS pass `null` parameters; hybrid key shares are outside the `SSLEngine` ephemeral key share check; and TLS 1.2 DHE clients compare the peer's modulus and generator against allowed groups before publishing a new session, which can reject a peer that OpenJDK accepts when advertised parameters are filtered while all public keys are allowed.
- `AlgorithmConstraints` on constrained `SSLSocket` (TLS 1.2 sockets and TLS client connections) and `HttpClient`: the key check runs after OpenSSL finishes negotiation and before publishing the session or sending application data, so the remote peer may observe a completed handshake followed by a closed connection.
- `CertPathTrustManagerParameters` PKIX builder: candidate path search stops after 100,000 search steps, and callback counts and candidate ordering can differ from OpenJDK.
- TLS 1.2 server certificate signature check: with OpenSSL 3.0.13, a javawc server rejects a handshake where an OpenJDK 25 client offers only RSA-PSS SHA-256 against a self-signed `SHA384withRSA` certificate, whereas an OpenJDK server/client accepts it.
- `SNIHostName.createSNIMatcher`: uses the shared Java pattern engine for case-insensitive whole-name matching, including internationalized names. Legacy modules without a target release use Java 25 character tables.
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
- The guest `java.home` defaults to `/home/javawc/.config/javawc`. The default grants no filesystem access and leaves the existing Preferences storage location unchanged. Explicit lookups using it (such as Kerberos configuration or fallback system preferences, which may create `.systemPrefs`) remain restricted to ordinary WASI preopen grants.
- `FileSystem.getFileStores()` exposes one store per distinct WASI preopen mount and is empty when no directories are preopened.
- Default-provider permission and capacity queries, `Path.toRealPath`, `Files.getFileStore`, `Files.getOwner`/`setOwner`, `PosixFileAttributes`/`PosixFileAttributeView`, `DosFileAttributeView`, `UserDefinedFileAttributeView`, `Files.move`, and `Files.copy` are limited to Linux hosts within WASI preopens; `DosFileAttributeView` requires host filesystem support for `user.DOSATTRIB` extended attributes, and `Files.setOwner` requires write access to the preopen and host OS permission.
- On Linux, the default provider returns `null` for `AclFileAttributeView` and the file store reports no ACL support; ACL views require a custom provider.
- `WatchService` and `Path.register` use inotify on Linux and periodic directory snapshots elsewhere. Both use WASI preopens. Polling can miss changes between scans and edits that preserve the modification timestamp. Windows uses a two-second interval. Other polling hosts default to ten seconds on profiles 8 and 11 and two seconds on later profiles. Profiles through 17 honor sensitivity hints on those hosts. Empty Java waits yield in 1 ms intervals. On profile 25 only newly compiled Wasm reads `jdk.nio.file.WatchService.maxEventsPerPoll` on first key registration, while previously compiled Wasm retains the default limit of `512` events before reporting `OVERFLOW`.
- [FileSystem.getPathMatcher()](../src/runtime_cli/archive/filesystem/matcher.rs) uses the shared Java pattern engine for `regex:` and translates `glob:` separately before matching.
- The read-only JRT provider (Java 11+) resolves paths only against the application's virtual resource table (`/modules/...`, even on Java 11) without searching the host JDK or loading another runtime image from `java.home`; virtual resources have no host image timestamps or compressed image entries (timestamps use the Unix epoch, `compressedSize` is `0`, and file keys use canonical virtual names).
- `FileSystem.getUserPrincipalLookupService()`, `Files.getOwner`, and POSIX group resolution do not query the host account database; named principals (unlike numeric IDs and `OWNER@`, `GROUP@`, `EVERYONE@`) resolve only from the guest's `/etc/passwd` and `/etc/group` within WASI mounts, falling back to numeric IDs when unmapped, and previously compiled Wasm using the original owner and group imports lacks the `file-principal-set` distinction between unmapped IDs and permission errors.
- ZipFS uses the archive directory for scratch space. Both output streams and writable seekable channels move to disk above 10 MiB per entry. Set `useTempFile=true` to use disk from the start. Unlike OpenJDK's memory-backed seekable channels, large seekable writes also require temporary storage. JavaWC unlinks the scratch file before writing entry data. Sealing a large entry can require space for both uncompressed and compressed contents. A denied scratch operation fails the write.
- ZipFS honors `accessMode=readOnly` and `accessMode=readWrite` on the Java 25 profile. A read-only mount cannot request creation. Older profiles ignore this option. The Java 8 profile accepts `READ` with `WRITE` or `APPEND` as later versions do.
- With `enablePosixFileAttributes`, ZipFS stores owner and group changes in memory until the mount closes. Updating both keeps the directory listing intact, including [a directory with one child](ISSUES_OpenJDK.md#zip-principal-listing). Neither operation changes the host file's owner or group.
- ZipFS accepts local ZIP and JAR files under WASI directory permissions. Remote JARs remain unsupported. New archives require exclusive creation. Updating an existing archive on close requires room for a temporary file and permission to replace the original in its directory. Multi-release views remain read-only. On the Java 8 profile, JavaWC omits the diagnostic stack trace for invalid `encoding` options, permits seeking on entry channels and uses the newer URI round trip for archive paths containing spaces.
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
- `java.util.logging` file handlers append and rotate within WASI preopened directories.
  `LogManager` reads an explicit `java.util.logging.config.file` first. Otherwise it
  looks under the guest's `java.home` for `lib/logging.properties` on Java 8 or
  `conf/logging.properties` on later versions. An absent override selects the
  built-in settings. An empty file replaces them. Invalid logger levels are ignored
  without OpenJDK’s diagnostic on standard error. Custom log managers and some
  configuration properties remain unsupported.
- Command-line argument parsing (Java 21 and 25 tool launcher): argument files expand through WASI preopened directories.
- `ResourceBundle` reloading: the embedded archive retains the contents selected at compile time.
- `ResourceBundleControlProvider` (Java 8): loading Java 8 installed extensions remains unsupported.
- `ResourceBundle` cache: concurrent or recursive candidate construction runs under the cooperative scheduler; concurrent publication across multiple CPUs remains unverified.
- `ResourceBundle` does not ship JDK-internal bundles, including those accessible
  from the class path in OpenJDK 8. For Java 11 and later, the [internal bundle
  comparison](../tests/compare-internal-bundles.sh) covers failed lookups of eight
  families, including the release-specific cause and negative cache behavior.
- `Properties`: the separate object-stream format is in progress.
- `Map.of`, `Map.ofEntries`, and `Map.copyOf`: Java object serialization is in progress.
- Array identity hashes: can collide for arrays of the same length.

## jdk.unsupported

- `com.sun.nio.file`: Only Windows accepts recursive `FILE_TREE` registration in newly compiled archives. Directory scans skip traversal through child symlinks.
- `sun.misc.Signal`: uses Linux guest signal numbers and cooperative scheduling (one guest daemon per handled `raise`), and does not send or intercept host OS signals, coalesce pending signals, or model all of HotSpot's reserved signals.
- `Unsafe` layout and memory model: layout constants describe a 64-bit guest with compressed references; non-aligned numeric views use little-endian byte offsets into primitive array storage; instance and static field offsets are opaque tokens scoped to the singleton; fences rely on cooperative guest scheduling (cross-thread memory ordering is not established).
- `Unsafe.shouldBeInitialized` (Java 8, 11, 17, 21): only tracks guest initialization state for linked application classes and returns `false` for primitives, arrays, and runtime types without guest initialization state.
- `Unsafe` off-heap memory (`allocateMemory`, `reallocateMemory`, `freeMemory`): operates on WasmGC byte arrays limited to signed 32-bit lengths, checks guest addresses against live allocations before use, does not expose host pointers, and does not treat mapped regions or direct buffers outside the arena registry as general-purpose `Unsafe` addresses.
- `Unsafe.invokeCleaner`: when detaching an owning direct buffer, outstanding views retain their storage until collection and immediate OS unmapping is not guaranteed.
- `Unsafe.allocateInstance`: availability for runtime-defined and platform classes depends on linked metadata (missing class indices follow the instantiation failure path).
- `sun.reflect.ReflectionFactory.newConstructorForSerialization`: only supports linked application classes; runtime-defined classes and platform classes beyond `Object` are outside this path.
- `sun.reflect.ReflectionFactory.defaultReadObjectForSerialization` and `defaultWriteObjectForSerialization` (Java 25 target): do not cover runtime-defined or platform classes.
