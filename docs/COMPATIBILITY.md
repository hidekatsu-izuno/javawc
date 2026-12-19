# JavaWC compatibility notes

See the [quick start](../README.md) for build and launch instructions.
The examples below use paths relative to the repository root.

When an older JDK rejects an input and a later JDK processes it successfully
with the same API, javawc may also accept that input for older targets.
This policy does not apply when both releases succeed with different results.
See the [OpenJDK observations](ISSUES_OpenJDK.md) for reproducible examples.

## API inventories

Preview APIs are outside the compatibility target while they are in preview.
The inventory checks the reference JDK's `PreviewFeature` metadata. Java 25
includes the final `java.lang.foreign` API, the `FileChannel.map` overload
using an arena, and `ScopedValue`. This policy does not change the compiler's
preview language options or the platform module descriptors.

The Java 25 profile shares WasmGC arrays with `MemorySegment.ofArray`
for byte, char, short, int, float, long and double. The segment and Java
array see each other's writes immediately. Heap alignment is limited by
the array element width and the byte offset of the view. Only byte arrays
can produce a heap `ByteBuffer` through `asByteBuffer`.
`MemorySegment.ofBuffer` accepts buffers backed by those same seven
array types. It also captures the remaining window of a heap
or direct `ByteBuffer`, including slices and read-only buffers. Its char,
short, int, long, float and double views use byte offsets and scale the
remaining element count by the element width. Changes to the buffer
position after conversion leave the window unchanged. A slice retains its
original scope. Separate segments over the same array have distinct but
equal scopes. Read-only views hide the array and reject writes.

All eight primitive value layouts support indexed and byte-offset access,
byte order, alignment and carrier queries. The default order is little-endian
on Wasm. For wider values on a byte array, use an unaligned layout such as
`JAVA_INT_UNALIGNED` or set `withByteAlignment(1)`. An aligned layout can
fail even at offset zero because a byte array guarantees only byte alignment.
`toArray` copies values into a new array. Bulk copies between segments can
swap byte order, including when source and destination overlap. Array
copies support byte, short, char, int, float, long and double carriers.
Boolean values are available through individual reads and writes.

`getString`, `setString` and `allocateFrom(String)` default to UTF-8.
The charset overloads also accept US-ASCII, ISO-8859-1, UTF-16 and UTF-32
including their explicit byte orders. The terminator is a zero code unit
of the selected width. If the text fits but its terminator does not,
`setString` can leave the text in the segment before raising an exception.

`SegmentAllocator.slicingAllocator` advances a cursor after each successful
allocation, including any required padding. `prefixAllocator` starts each
allocation at the same offset and returns the original writable segment
as its allocator. Both retain the original segment's scope.

Value, padding, sequence, struct and union layouts carry optional names
and alignment.
Value layout equality includes the name, carrier, byte order and alignment.
`scale` checks negative offsets and indices and reports arithmetic overflow.
Sequences can be resized, flattened and reshaped. Zero-length sequences have
zero byte size, including when used as an element in another sequence.

Struct layouts require explicit padding before misaligned members. They
use the sum of member sizes without rounding up the end of the struct.
Union members share offset zero and the largest member determines the size.
Both retain an immutable snapshot of the member list. The minimum alignment
is the largest member alignment. Repeated allocation requires a stride
that preserves alignment, even for a count of zero or one.

`MemoryLayout.byteOffset` follows groups by name or index and sequences by
fixed index. `select` follows groups and open sequence elements. Range and
dereference elements can be constructed, but neither operation accepts
them. Layout hash values may differ across runtimes. Equal layouts have
equal hashes within one runtime.

`MemoryLayout.scaleHandle` delegates to `scale`. The offset and slice
handles snapshot the path when constructed. Each open sequence or range
adds one long argument, ordered from the outermost sequence inward.
`byteOffsetHandle` checks each coordinate against its range before adding
the final displacement to the base with overflow checking. `sliceHandle`
checks the size and alignment of the entire enclosing layout first and
returns a shared slice of the selected layout. OpenJDK 25 accepts up to
125 dynamic coordinates for an offset handle and 124 for a slice handle.
Neither handle accepts a dereference step.

`MemorySegment.spliterator` and `elements` validate element size, alignment
and exact divisibility before traversal. Each element is a slice of the
original segment. Writes through an element update the original storage
and read-only status and scope are preserved. Before traversal, a split
returns the first half and retains the larger half for odd counts. As on
OpenJDK 25, the size estimate stays at the partition count after elements
are consumed. A failing `tryAdvance` consumes one element. A failing
`forEachRemaining` exhausts the partition.

The four-argument `FileChannel.map` binds a file region to the supplied
arena. A segment, its slices and their byte buffers share the NIO mapping.
Closing the channel leaves the mapping usable. Explicit arena close invalidates
access through those views and releases the file region during cleanup.
Automatic arenas rely on garbage collection. The existing NIO limit of
`Integer.MAX_VALUE` bytes applies to each mapping.
`MemorySegment.ofBuffer` also accepts a mapped byte buffer and uses its
current position and limit. As on OpenJDK 25, passing a typed view of a
mapped byte buffer preserves the storage and scope but yields a native
segment whose `isMapped()` returns false. File controls on that segment
throw `UnsupportedOperationException`. Run `tests/compare-foreign-mapping.sh` to
compare the Java 25 output and the resulting file bytes.

For unmapped segments, `isLoaded`, `load`, `unload` and `force` throw
`UnsupportedOperationException` even if the segment's scope is closed.

`FunctionDescriptor` takes an immutable snapshot of the argument layouts.
Inserting arguments or changing the return layout produces a new descriptor.
Top-level padding is rejected, including for the return value. Padding
inside a struct or sequence is allowed. `toMethodType` maps value layouts
to their carriers, groups and sequences to `MemorySegment`, and an
absent return layout to `void`. The 255-slot JVM parameter limit applies
during conversion. A descriptor does not grant access to native symbols.

The [guest linker comparison](../tests/fixtures/ForeignLinkerProbe.java)
uses the 64-bit Linux layout profile, including C, JNI and fixed-width
types. `Linker.Option` models variadic indices, critical calls and the
`errno` capture layout. Guest `SymbolLookup` implementations can chain
lookups and use `findOrThrow`. The default and class-loader lookups have
no host symbols. Native library loading, downcalls and upcall stubs are
unavailable. Run `tools/low-load bash tests/compare-runtime.sh --foreign-linker`.

`ValueLayout.ADDRESS` and `ADDRESS_UNALIGNED` encode 64-bit guest addresses.
`MemorySegment.ofAddress` produces a zero-length segment. A load without a
target layout also has length zero. With a target layout, the runtime checks
alignment on load and uses the declared size for the view. The storing
scope retains references to allocations written through its address setters.
Slices and buffers sharing that scope can resolve offsets into those
allocations. Copying the numeric bytes to an unrelated scope does not
transfer the reference. An ordinary address load only resolves targets
retained by that scope.

Address views report the global scope. JavaWC additionally checks the
lifetime and thread of the original allocation on access. Unmapped targets
(including null pointers) can report a length but reject data access.
Target views are limited to the signed 32-bit WasmGC array size range.
The address probe checks these extra guards only inside JavaWC.

`MemorySegment.reinterpret` changes a view's size or assigns it to another
arena. A slice can grow up to the end of the underlying allocation. The new
view preserves read-only status. Access checks cover both the original
allocation and the new scope. A raw guest address can be reinterpreted
within live allocations from confined, shared and global arenas. Closing an
arena removes its allocations from this lookup. Automatic arenas and direct
buffers are excluded from numeric lookup to avoid keeping them alive.
Existing views of their backing arrays can still be resized.

Explicit close runs registered cleanup callbacks with a writable global
view. A confined arena releases its first resource before the remaining
stack. A shared arena drains its entire stack in reverse order. Later
runtime exceptions are suppressed on the first failure. Automatic arenas
do not run cleanup callbacks at garbage collection time.

`Arena` allocates zeroed WasmGC byte arrays with distinct, aligned guest
addresses. A direct buffer and its segment views share those bytes, the
address and the scope. The runtime checks the owner of confined arenas and
rejects data access after close. Closing a scope invalidates its views.
WasmGC reclaims the storage when references become unreachable. Allocations
are limited by WasmGC array sizes and the runtime heap. Guest addresses
cannot be passed to a host native library as pointers.
Layout variable handles and foreign calls remain unsupported in this path.

Run `tests/compare-foreign-segment.sh` on JDK 25 for the segment, range,
buffer and layout comparisons. The `--profiles` option checks class
availability across all five targets. `tests/compare-foreign-archives.sh`
checks a binary resource read through an application-defined decoder.
Passing a Spring Boot loader JAR adds executable JAR and WAR tests with
the decoder and data in a nested dependency. The decoder loads
`sun.misc.Unsafe` through its class loader and checks the Java 25 classfile
header of the corresponding resource. It then reads the application's
confined arena slice through numeric guest addresses and copies it into
a primitive array for comparison with `MemorySegment.copy`.
The resource starts with a
count followed by a sequence of records. Each record contains a union of a
big-endian integer and four bytes. The decoder uses `select` and `byteOffset`
to find the field and checks its position against `scale`. The comparison
also reads each record through a slice handle, checking both the record
index and the nested byte index against offset handles. The application
converts a `FunctionDescriptor` to a method type for `Lookup.findVirtual`
and compares `invokeExact` with an ordinary interface call. It also sums
the records through `elements` and compares the total with the individual
decoder calls. It copies the
records into an integer array through a slicing allocator and reads back
a UTF-8 label from the same arena. The test moves the source
archive away before launching the generated Wasm. The application copies
the records into a confined arena, reloads the data through a typed address
and borrows the same storage for a shorter-lived request. Its cleanup
callback reads the updated first record while the owner is still open. The
test checks both buffer views after their respective scopes close.

Run `tests/compare-foreign-archives.sh --multi-release` to package a Java 8
stream decoder and the Java 25 layout decoder in one JAR. By default the
reference JVM selects the JAR view via `jdk.util.jar.version`. Pass five
Java executable paths after the option, in order from 8 through 11, 17, 21
and 25, to compare each Wasm target with the corresponding JVM.

`tests/compare-http-arena-buffers.sh` uses a loopback server to compare
synchronous and asynchronous HTTP requests sourced from a read-only
direct buffer in a shared arena. It mutates the original segment between
requests to check that both sides see the same storage. A second shared
arena owns a reinterpreted view during an asynchronous POST. Its cleanup
reads the payload, and closing the view leaves the original buffer usable.
Another asynchronous POST uses four-byte slices from `elements`. The first
boundary crosses a UTF-8 character, and a write to the source after request
construction is visible in the transmitted body.

With JDK 25, run `bash tests/compare-java-se.sh missing.tsv` to print the
[Java SE declaration inventory](JAVA_SE_25.md) and save missing declarations.
Run `bash tests/compare-jakarta-api.sh` with the API JARs listed in
[the script](../tests/compare-jakarta-api.sh) in your local Maven repository.
The [Jakarta results](PLAN.md#jakarta-ee-core-profile-11) cover Servlet,
Annotations, Inject and JSON-P. Add `--packages` to group results by package and include
CDI 4.1, its language model, Validation, Tags and the
[additional Jakarta APIs](../tests/jakarta-extension-jars.sh).
Run `tools/low-load bash tests/compare-jakarta-extensions.sh` to compare
JAAS subject identity, password array ownership and clearing, message policy
arrays and exceptions, key and certificate callbacks, application-defined
client and server authentication modules, factory selection, and selected
Transactions, XML Binding and WebSocket annotation defaults with OpenJDK.
The Jakarta probe JARs contain only application code.

Use `tools/low-load bash tests/compare-jakarta-extensions.sh --websocket`
for client configuration, close reasons, send results and service discovery.
Use `tools/low-load bash tests/compare-websocket-server.sh` for server
configuration and annotation defaults. The built-in configurator negotiates
subprotocols and extensions and creates endpoints. The runtime does not
supply a client transport provider or upgrade servlet connections to WebSocket.

Use `tools/low-load bash tests/check-transaction.sh` to exercise the local
coordinator through JNDI, including suspend, resume, synchronization and
rollback with a single XA resource. The probe checks in-progress status
during completion, rollback codes, heuristic outcomes, resource cleanup and
the final status passed to synchronizations. The standalone Transactions API
jar does not provide a coordinator.
Distributed recovery and automatic interception of `@Transactional` methods
remain unsupported.

Use `tools/low-load bash tests/compare-jakarta-extensions.sh --rest` to
compare RESTful Web Services 4.0 annotation lookup, HTTP method metadata,
media type defaults and `RuntimeType`. The CLI also resolves the legacy
`javax.ws.rs.Path` name. See [REST resource dispatch](#rest-resource-dispatch) for WAR support.

`AuthConfigFactory.getFactory()` returns the explicitly installed factory or
loads the class named by the Java security property `authconfigprovider.factory`
using the current thread's context class loader. With neither setting it returns
`null`. The application factory owns provider registrations and listener
notifications. Automatic Servlet authentication module dispatch is pending.
Run `tools/low-load python3 tests/update-api-support.py` to update
the [README counts](../README.md#api-support) and the Java SE inventory.
Behavioral tests are listed by topic below.

## Tomcat context settings

When compiling a WAR, JavaWC reads the outer archive's UTF-8
`META-INF/context.xml` with fastxml. Recompile after changing this file.
The following example converts relative redirects to absolute URLs and
sets a container-level cookie name.

```xml
<Context useRelativeRedirects="false" sessionCookieName="SITEID">
  <Parameter name="region" value="west" override="false"/>
</Context>
```

* `useRelativeRedirects` defaults to true. With false, `sendRedirect`
  resolves relative locations against the request origin and path.
  HTTP/1.0 always requires an absolute location.
* `sessionCookieName`, `sessionCookieDomain` and `sessionCookiePath` take
  precedence over application cookie settings. `sessionCookiePathUsesTrailingSlash`
  adds a trailing slash. `cookies="false"` disables session cookie tracking.
  `useHttpOnly="true"` forces HttpOnly. An explicit application request for
  HttpOnly is preserved when the container setting is false.
* `Parameter` supplies a Servlet context initialization parameter. The
  application value wins unless the element sets `override="false"`.

This is a subset of [Tomcat Context configuration](https://tomcat.apache.org/tomcat-11.0-doc/config/context.html).
Other root attributes have no effect. JavaWC ignores `WatchedResource` and
rejects unsupported child elements such as `Valve` or `Resource` at compile
time. External Tomcat configuration files and Spring Boot property binding
are outside this mechanism. Use `serve --context-path` to mount the WAR.
Run `tools/low-load bash tests/compare-tomcat-context.sh` to check the
same WAR on Tomcat and JavaWC.

## REST resource dispatch

For a WAR with annotation discovery enabled, JavaWC recognizes a single
`@ApplicationPath` subclass of `Application` using the default resource set.
The compiler maps public `@Path` classes to generated servlet methods before
Wasm linkage. The application needs no Jersey dependency. Each request
creates a fresh resource. For both resources and `@BeanParam` beans the
compiler chooses the public constructor with the most parameters for which
every argument has an injection source. Ties follow classfile order. A
public no-argument constructor is eligible when no longer constructor
qualifies.

Resource discovery includes inherited public instance methods and interface
default methods. A REST annotation on an override or any of its parameters
disables annotation inheritance for the entire method. Otherwise the compiler
looks for method and parameter annotations on superclasses first, then
interfaces. For generic overrides and covariant return types, it follows
recognized compiler-generated bridges to match the parent declaration and
binds arguments against the concrete method. The bridge itself does not
register another route. Class-level annotations come from the resource itself.

Supported paths are literal segments with an optional final `{name}`.
Resource methods can bind `@PathParam`, `@QueryParam`, `@HeaderParam`,
`@CookieParam` and `@FormParam` to strings, all eight primitives and their
boxed types. Missing arguments use `@DefaultValue` when present, otherwise
the Java zero value or null. Present empty strings go through conversion.

Generated servlet code binds constructor arguments, then populates public
mutable instance fields and annotated public setters on resources and
`@BeanParam` beans, including members declared on public superclasses.
Resource validation runs after injection. Nested
beans use the same conversions and defaults as scalar arguments. Add
`@Valid` to cascade validation to the populated bean. Cycles and combinations
of nested form inputs with a raw body fail during WAR compilation.
Non-public injection points are unsupported.

Query lookup reads the URI independently of form fields. For
`application/x-www-form-urlencoded` bodies the runtime uses the Servlet
parser and its size limits. REST form decoding defaults to UTF-8 when
the request specifies no charset. Scalar binding takes the first value.
Cookie lookup preserves percent escapes. Multipart REST binding, collection
parameters and combining form parameters with a raw entity are pending.

For other public types the compiler looks for a declared public static
`valueOf(String)` or `fromString(String)` returning exactly that type, then a
public constructor taking a string. Enums prefer `fromString` over `valueOf`.
This works for classes in the WAR and runtime types such as `java.util.UUID`.
Conversion failures return 404 for path and query inputs or 400 for headers, cookies and form fields.
Custom `ParamConverterProvider` implementations are pending.

A resource can declare one unannotated entity parameter. The compiler checks
`@Consumes` against the request media type before constructing the
resource. It supports exact types, subtype wildcards and arrays of types.
A missing Content-Type defaults to `application/octet-stream`. An
incompatible request receives status 415.

String bodies use the Servlet character encoding with a UTF-8 fallback.
Byte arrays use the binary streams directly. Both consume the request body
once, before parameter lookup, and materialize it in memory. The default
response types for strings and byte arrays are `text/plain` and
`application/octet-stream`. A null result or void method returns status 204.

JavaWC matches the request's Accept fields against the method's
`@Produces` list or the resource class default. It checks client quality
(`q`), server quality (`qs`) and specificity before invoking the resource.
If no concrete response type can be selected, the request receives status
406. A subtype wildcard such as `text/*` needs a concrete subtype from
the client. A quality of zero excludes a representation, including when
a less specific wildcard matches it ([RFC 9110 §12.5.1](https://www.rfc-editor.org/rfc/rfc9110.html#section-12.5.1)).
Selection currently compares the type and subtype. Media parameters
such as profiles are not used to distinguish candidates.

JSON-P request and response types include `JsonObject`, `JsonArray`,
`JsonStructure` and `JsonValue`. Generated methods use the runtime's
`JsonReader` and `JsonWriter` on Servlet streams, with `application/json`
as the default response type. Both the Jakarta and legacy Java EE package
names use the same JSON-P implementation.

For methods sharing a path and HTTP verb, JavaWC considers the request
Content-Type first. If no method consumes it, the response is 415. If none
of the remaining methods can produce an acceptable response, the response
is 406. Among eligible methods an exact input type takes precedence over a
wildcard. JavaWC compares response preferences for equally specific inputs.
It binds arguments and reads the body only for the selected method.
Duplicate input and output type sets cause a compilation error.

[REST validation](../tests/compare-rest-validation.sh) uses the deployment
validator for constrained resources. Resource and parameter violations
return 400 before the method runs. Return value violations produce 500 before
writing the response, including when the method returns null. The generated
servlet caches method metadata for executable checks. It detects constraints
declared on parent fields, overridden methods and inherited interfaces.
Generic interface checks use the forwarding method emitted by javac to
identify the specialization. The route still needs REST binding annotations
on the concrete method. For directly annotated routes, a method-level
`@ValidateOnExecution` takes precedence over its class. Setting the XML
default executable types to `NONE` allows annotation overrides. Setting
`enabled="false"` disables executable checks even with an explicit `ALL`.
Resource bean validation still runs. Inherited `@ValidateOnExecution`
declarations and conflict handling remain incomplete.

Custom application selection, providers, custom entity readers,
CDI resource construction, exception mapping and the REST client are pending.
The compiler rejects discovered `@Provider` classes for these routes so it
cannot silently omit a request filter. Unsupported methods and error bodies
use Servlet behavior. Run `tools/low-load bash tests/compare-rest.sh` to
check explicit HTTP expectations and compare shared cases with Jersey on
OpenJDK. The [Jakarta REST 4.0 specification](https://jakarta.ee/specifications/restful-ws/4.0/jakarta-restful-ws-spec-4.0.html)
defines the compatibility target. The test uses Maven for reference libraries
and packages only application classes in each WAR.

## Topics

- [Browser display](#browser-display)
- [Headless AWT](#headless-awt)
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
  - [Dependency injection and CDI](#dependency-injection-and-cdi)
  - [HTTP clients](#http-clients)
- [JSON Processing and XML in binary archives](#json-processing-and-xml-in-binary-archives)
- [Cryptography and TLS in binary archives](#cryptography-and-tls-in-binary-archives)
- [JDBC](#jdbc)
- [JAR resources](#jar-resources)
- [Files in WASI mounts](#files-in-wasi-mounts)
- [Java compiler APIs](#java-compiler-apis)
- [Formatting and localization](#formatting-and-localization)

## RMI

The Java SE inventory includes the entire `java.rmi` module. Local code can
use the `Remote` marker, `UID`, `ObjID`, `VMID` and `Lease`. The [identity
test](../tests/fixtures/RmiIdentityProbe.java) covers explicit UID and ObjID
reads and writes. [RMI exceptions](../tests/fixtures/RmiExceptionProbe.java)
include the mutable `detail` fields of `RemoteException` and
`ServerCloneException`. Changing the field updates both the reported cause
and the nested message. Calling `initCause` on these types is rejected.

Applications can supply [implementations](../tests/fixtures/RmiContractProbe.java)
of `Registry`, `RegistryHandler`, `DGC`, `Unreferenced` and the RMI socket factory
interfaces. Applications can also implement `ServerRef` to supply their own
export and client-host operations. These calls use ordinary Java dispatch.
The runtime does not start a registry or a distributed collector.

[`RMIClassLoader`](../tests/fixtures/RmiClassLoaderProbe.java) validates
codebase URLs locally. Its default provider tries the supplied loader first,
then the current thread's context loader. It does not initialize classes
during lookup or download classes from the codebase. The default annotation
uses `java.rmi.server.codebase` and is null for primitive arrays. When an
application-defined `URLClassLoader` supplies a nonempty search path,
the annotation uses the external forms of those URLs in their original
order, separated by spaces.

[Provider selection](../tests/fixtures/RmiProviderProbe.java) honors the
`java.rmi.server.RMIClassLoaderSpi` property, including the value `default`.
With no property, a service declared by the application can supply the SPI.
The selected provider is cached separately from the default implementation.

[Explicit stubs](../tests/fixtures/RmiReferenceProbe.java) can extend
`RemoteStub` and supply a `RemoteRef`. `RemoteObject` delegates equality,
hashing and text formatting to that reference. Without a reference it uses
object identity. `RemoteObject.toStub` recognizes both explicit stubs and
proxies backed by `RemoteObjectInvocationHandler`. It throws
`NoSuchObjectException` for other unexported objects.

[Dynamic RMI stubs](../tests/fixtures/RmiInvocationProbe.java) handle
`equals`, `hashCode` and `toString` locally. For remote methods the handler
passes the proxy, method, arguments and JRMP method hash to an
application-supplied `RemoteRef`. It checks the proxy method's declared exceptions before
wrapping an unexpected checked exception in `UnexpectedException`.
No network connection is opened by the handler itself.

[Local exports](../tests/fixtures/RmiUnicastProbe.java) track object identity
within a runtime. The compiler retains [generated stubs](../tests/fixtures/RmiStaticStubProbe.java)
found on the archive class path. Export looks for the `_Stub` class of the
most derived class that directly declares a remote interface and invokes
its public `RemoteRef` constructor. The one-argument `exportObject` requires
a generated stub. Other overloads use a dynamic proxy if the stub is absent
or `java.rmi.server.ignoreStubClasses` was true at first export. All export
overloads share the initial setting.

Before creating a dynamic proxy, the runtime checks the public
methods of every remote interface declared by the server or its superclasses.
This includes inherited methods, default methods and static methods declared
on the interface. Each method must allow `RemoteException` or a superclass
in its throws clause. An invalid declaration raises `ExportException` with
an `IllegalArgumentException` cause and leaves no export behind.

Generated stubs and dynamic proxies share the local `RemoteRef` implementation.
Without a skeleton, the [method dispatch table](../tests/fixtures/RmiDispatchProbe.java) maps
the JRMP method hash to a public declaration on an exported interface.
Overloads have distinct hashes. An unknown hash produces a `ServerException`
with an `UnmarshalException` cause before the implementation runs.
Direct calls with incompatible client and server signatures do not emulate
the full JRMP byte stream.
[Unexporting](../tests/fixtures/RmiRevocationProbe.java) invalidates that
reference permanently. A subsequent export creates a new stub. Graceful
unexport returns false during a call. Forced unexport lets the current call
finish and rejects subsequent calls with `NoSuchObjectException`.

[Local calls](../tests/fixtures/RmiValueProbe.java) use one object stream for
reference arguments and a separate stream for the result. This preserves
aliases across arguments and isolates mutable values from the caller.
The direct method table path passes primitive parameters without a stream. Exported implementations become
stubs even inside fields and arrays. Each request and response keeps its
own list of stubs, with only an index written to its private stream.
An unexported serializable implementation is copied by value.
[Per-export filters](../tests/fixtures/RmiCallFilterProbe.java) apply to
incoming serialized arguments, including resolved stubs. Filters can also
observe the internal `javawc.internal.RmiCallToken` descriptor. Class names
and byte counts in these filters can differ from those in JRMP streams.
Server methods that throw `RemoteException` or `Error` produce
`ServerException` or `ServerError`, respectively.

Exceptions thrown by server methods travel through a separate response
stream. The client receives a copy of the exception, its causes and
serializable fields. Aliases within the graph survive the transfer.
The server stack stops at the invocation adapter. Only the top-level
exception receives the client stack. When `sun.rmi.server.suppressStackTraces`
is true at first export, the server clears the outgoing exception's stack
and each cause's stack before serialization. Suppressed exceptions keep
their stacks. The client still appends its own frames once to the top-level
exception. A replacement from `readResolve`
that is not an exception raises `UnmarshalException`.

[Legacy stubs](../tests/fixtures/RmiSkeletonProbe.java) can use
`RemoteRef.newCall`, `invoke(RemoteCall)` and `done`. A matching public
`_Skel` class in the archive receives the target, call, operation number and
interface hash. The stub and skeleton exchange primitive and object data
through separate request and response streams. Stack capture stops at the
skeleton adapter for both thrown exceptions and exceptions written to
`getResultStream(false)`. An operation requiring a
missing skeleton raises a `ServerException` caused by `UnmarshalException`.
When a skeleton is present, the newer `invoke(Remote, Method, Object[], long)`
overload passes operation number `-1` and the method hash to that skeleton.
The client method declaration determines how to write primitive and
reference arguments and how to read the return value. The skeleton handles
unknown hashes itself.

[External application calls](../tests/compare-rmi-external-call.sh) use a
JDK dynamic proxy with remote interfaces packaged in the client archive.
`Registry.lookup` and `Naming.lookup` resolve the ordered interface list,
endpoint and object ID. The client accepts up to 256 distinct interfaces.
The linker retains single-interface proxies. Wasmtime creates other proxy
classes on demand and reuses them for the same loader and interface order.
Changing the order yields a different proxy class. Repeated lookups of the
same reference produce equal proxies. The server implementation can run in
a separate OpenJDK process.

Calls use the JRMP method hash. Arguments share one Java object stream,
preserving aliases across parameters and cycles within serializable values.
The client writes a null codebase for each class descriptor. The response
uses a separate object stream with the runtime's normal class resolution.
Tests cover primitive values, strings, null, void, arrays, application data
classes and a checked exception with a cause. The client appends its stack
to the top-level exception and preserves the causes of `ServerException` and
`ServerError`. A nonserializable argument raises `MarshalException` before
the request reaches the service.

The [external call test](../tests/compare-rmi-external-call.sh) passes a
second OpenJDK service proxy directly and inside a serializable object and
array. The server calls that service and returns the object. The client can
invoke the returned proxy at its original endpoint. References use
`UnicastRef` or `UnicastRef2`. A `UnicastRef2` endpoint can specify the
standard `SslRMIClientSocketFactory` or use the default transport.
For [dynamic proxies, static stubs and registry handles](../tests/compare-rmi-service-factory.sh)
the endpoint can also carry an application-defined, serializable
`RMIClientSocketFactory` from the client archive. The runtime checks the
factory class name and any generated stub name before decoding the
original stream. This preserves shared objects in the factory's fields.
Reference equality considers the factory class and its `equals` method.
A registry stub must carry the well-known registry object ID.
The [custom reference test](../tests/compare-rmi-reference.sh) compares the
serialized bytes of a stub whose `RemoteRef.getRefClass` returns an empty
name. OpenJDK and javawc read each other's streams and preserve the shared
reference.

[Client-side distributed garbage collection](../tests/compare-rmi-lease.sh)
covers TCP, the JDK `SslRMIClientSocketFactory` and application-defined client socket factories.
Registry lookups of dynamic proxies and generated stubs register the remote
object with a JRMP `dirty` call. Once the client has a lease handle, it
sends a `DGCAck` for each lookup to the registry using the registry's socket
factory. The registry and service can use different ports and transports.
Service responses retain nested references
until the entire result stream has been decoded. The runtime then registers
the references before returning control to the caller. When the response
requests acknowledgement and the references have lease handles, the client
sends `DGCAck` with the response UID to the original service endpoint.
This lets OpenJDK release temporary references held during transmission.
Recompile older client archives to enable this response handling.
With standard TCP and TLS, duplicate lookups share the lease for a host, port, transport and object ID. A Tokio
task renews the lease at half the granted duration, subject to a 50 ms
minimum interval. When WasmGC releases the last owner, the task sends
a best-effort `clean` call. If the client exits first, the server can
reclaim the reference when its lease expires.

For TLS, the first lease request uses a socket created by the standard
factory. Background renewals and release use new connections with the
OpenSSL context, endpoint verification and protocol settings captured at
registration. Changes to the default context do not affect an existing
lease. The comparison requires client certificates for TLS 1.2 and 1.3.

For application-defined factories the client uses JRMP StreamProtocol on
the socket returned by `createSocket`. Each connection gets a distinct
VMID so that releasing one route cannot cancel another route's lease.
Renewals run at least every 30 seconds while the stream is healthy. If it
fails, the background task marks the lease inactive and closes the stream.
The next invocation on the same stub calls the Java factory to acquire a
fresh lease. During idle periods the background task cannot re-enter the
factory, so the server may collect a reference before the next call.
Recompile the archive to enable this check. The comparison
advertises a different loopback address from the actual listening socket
and checks collection of both the original service and a returned child.

Server-side distributed collection remains pending.
Locally exported application services cannot yet receive incoming JRMP calls. Downloading stub classes from a remote
codebase and remote JMX also remain pending.

[Local registries](../tests/fixtures/RmiRegistryProbe.java) share bindings by
port within a runtime. A handle from `LocateRegistry.getRegistry` resolves
the port at call time. Registry handles and `Naming` substitute the current
stub for an exported service during binding and lookup. A direct call on
the registry implementation keeps the supplied value.
`Naming` accepts relative names and hierarchical RMI
URLs and decodes percent escapes in the name.

[Hosted registries](../tests/compare-rmi-registry-host.sh) listen on IPv4
loopback. Port zero requests an OS-assigned port. An occupied port raises
`ExportException`. Unexporting releases the listener before returning.
Recompile existing archives to enable the listener. While the application
is running, OpenJDK clients can list, look up, bind, replace and remove
registry handles. Incoming bindings accept the standard registry stub
with plain TCP or the JDK TLS client factory. The listener checks the
wire descriptors without loading client classes. Local and incoming
mutations share the same name table. The next local operation applies
pending changes to the WasmGC binding map. Earlier read-only registry
archives need recompilation to accept incoming writes. The listener
supports SingleOpProtocol and StreamProtocol with a 60-second connection
limit. Application service bindings from external clients, application service lookups, custom server
socket factories and server-side TLS are pending. The listener does not
keep the CLI alive after the application exits.

[External registry operations](../tests/compare-rmi-external-list.sh) use a
single JRMP call over TCP when no local registry matches. `Registry` and
`Naming` can list names, remove bindings, and look up, bind or replace
references to other registries and dynamic proxies for external services.
The [service binding test](../tests/compare-rmi-external-call.sh) registers a
proxy received in a return value under a new name, then replaces it with
another service. It also checks the order of remote interfaces after
rebinding a multi-interface proxy. A returned registry handle retains the
remote host and port. Missing names and duplicate bindings raise
`NotBoundException` and `AlreadyBoundException` with the requested name.

The client recognizes JDK `RegistryImpl_Stub` references using `UnicastRef`
or `UnicastRef2` with a null codebase. A reference can specify the default
transport, the JDK TLS factory or a serializable client factory from the
archive.
[Generated service stubs](../tests/compare-rmi-external-stub.sh) can also
be looked up, invoked via `RemoteRef.invoke`, bound and rebound. The client
JAR must supply the matching `_Stub` class and remote interface. The wire
descriptor must extend `RemoteStub` directly and have no persistent fields.
An absent stub or mismatched serialVersionUID raises `UnmarshalException`.
A registry handle created with a serializable factory or obtained by lookup
retains its factory when bound to another registry. The transport used to
update a name is independent of the transport stored in that binding.
Local exports and handles with nonserializable factories cannot be bound
externally.
The client reads names in modified UTF-8, including long strings. Responses
are limited to 16 MiB and lists to 100,000 names. The connect timeout is
5 seconds and the exchange timeout is 10 seconds.

[`RemoteServer`](../tests/fixtures/RmiServerProbe.java) supports both
protected constructors. During [local dispatch](../tests/fixtures/RmiClientHostProbe.java),
`getClientHost()` returns `127.0.0.1` on the serving thread, including while
reading arguments and writing the response. A nested callback restores the
outer call on return or exception. Child threads start outside the call.
Outside a remote call, `getClientHost()` throws
`ServerNotActiveException`. The call log sends complete lines to the JUL
logger `sun.rmi.server.call` and honors `java.rmi.server.logCalls` on first
log access. The runtime uses its own date format for the output prefix.
Creating an `RMISecurityManager` leaves `System.getSecurityManager()` null.

[`LogStream`](../tests/fixtures/RmiLogStreamProbe.java) shares streams by
name. A new stream inherits the current default output. Each LF sends the
buffered bytes to the current destination with a date, log name and thread
name. An I/O failure sets the stream's error flag and discards that line.

[`RMISocketFactory`](../tests/fixtures/RmiSocketFactoryProbe.java) supplies a
default TCP factory. An application can install a non-null replacement once
and change or clear its `RMIFailureHandler`. Factory lookup opens no sockets.
Explicit calls to `createSocket` and `createServerSocket` use the normal
socket implementation unless the application supplies its own.

For [external registry calls](../tests/compare-rmi-external-list.sh), the
client factory passed to `LocateRegistry.getRegistry` takes precedence over
the installed `RMISocketFactory`. The client opens a connection lazily and
closes it after each single-operation JRMP exchange. The factory must return
a connected runtime TCP or TLS socket. Overrides providing independent
Java input and output streams are unsupported. Service calls on references
returned by lookup use their own endpoint. Recompile existing Wasm modules
that import registry or service operations to use the updated socket parameters.

`SslRMIClientSocketFactory` and `SslRMIServerSocketFactory` use the runtime's
OpenSSL sockets. The listener is an `SSLServerSocket`. By default the client
uses HTTPS endpoint identification on all targets, including older JDK
updates with different defaults. The system property
`jdk.rmi.ssl.client.enableEndpointIdentification` controls this behavior.
The [socket comparison](../tests/compare-ssl-rmi.sh) covers explicit local
connections, cipher suites, protocols and the client authentication setting.
The [handshake test](../tests/compare-ssl-rmi-handshake.sh) checks TLS 1.2
and 1.3 with separate client and server certificates, peer identities, data
transfer in both directions and rejection of clients without certificates.
It pairs JavaWC and OpenJDK in both roles and also runs JavaWC at both ends.
The [TLS registry comparison](../tests/compare-rmi-tls-registry.sh) uses
`SslRMIClientSocketFactory` for all five JRMP registry operations against
an OpenJDK registry requiring client certificates. A separate plain TCP
registry also returns references to that registry and a TLS service.
The client switches a binding from a TLS registry to a plain registry and
back, then calls the service, passes its proxy as an argument, invokes the
returned proxy and rebinds it under another name. Each connection uses the
factory from its own reference.
The [client serialization test](../tests/fixtures/SslRmiWireProbe.java)
runs separately with `bash tests/compare-runtime.sh --ssl-rmi-wire` and
does not open sockets.

[`MarshalledObject`](../tests/fixtures/RmiMarshalledProbe.java) captures the
serialized data at construction and reads it through a fresh stream on each
`get()`. On Java 9 and later the inner stream inherits the enclosing input
stream's [deserialization filter](../tests/fixtures/RmiMarshalledFilterProbe.java).
Classes must be available locally. Remote codebase loading and replacement of
exported objects with stubs are unsupported. The runtime accepts eight-byte
`VMID` addresses. Run `bash tests/compare-runtime.sh --rmi-wire` to exchange
serialized objects with the reference JVM in both directions.

### Local JMX and OpenTelemetry

[RMI connector clients](../tests/compare-jmx-connector-client.sh) can supply an
`RMIServer` directly. The connector reads credentials when connecting,
prefers connect-time overrides and publishes open and close events to
local listeners. Closing an already removed remote object succeeds. Other
I/O failures propagate after the close notification. A subsequent `close()`
retries cleanup while the connection remains unavailable for requests.
The connection view forwards operations to the returned
`RMIConnection`, wrapping parameters in `MarshalledObject` where required.
URL discovery, automatic client polling and reconnection remain unavailable.

[Server-side notification retrieval](../tests/compare-jmx-rmi-buffer.sh)
supports listener IDs, marshalled filters, removal and sequence-based replay
through `RMIConnection.fetchNotifications`. Each connection retains up to
1,000 events from subscribed sources. The maximum batch size counts source
events, so a single event may produce several targeted notifications.
The buffer is not shared across connections. Configurable capacity and
capture before the first subscription remain unsupported.

[Server forwarders](../tests/compare-jmx-rmi-forwarder.sh) wrap the previously
installed MBean server in order. New connections use the outermost forwarder.
Connection initialization does not yet combine the server's class loader
repository with the supplied default loader as OpenJDK does.

The [client proxy comparison](../tests/fixtures/JmxClientProbe.java) covers
local MBean calls and composite data, including arrays of enums and nested
interfaces with null elements. [Open value conversion](../tests/compare-jmx-open-values.sh)
checks generic return types even for null values and empty collections.
Unsupported parameterized types and sorted collections with non-comparable
keys or elements raise `OpenDataException`. MXBean conversion of nested application
types and exception translation remain incomplete. The
[RMI comparison](../tests/compare-jmx-rmi.sh) exercises direct connections
and forwarding through a supplied remote reference. The connector filters
hidden attributes and checks whether the full object graph of each attribute
can be serialized before exposing it. These tests do not cover
a remote registry, cross-process stub serialization or network transport.

[`JMXServiceURL`](../tests/fixtures/JmxServiceURLProbe.java) parses and
formats service addresses locally, including bracketed IPv6 addresses and
numeric scope IDs. Named network interfaces, serialized service URLs and
built-in remote transports remain unsupported.

[Remote JMX values](../tests/fixtures/JmxRemoteProbe.java) include
`JMXPrincipal`, connection notifications, targeted notifications, notification
results and the provider and server error exceptions. Applications can
implement `JMXAddressable` and `JMXAuthenticator`. These operations run locally.
Notification results copy nonempty arrays on input and output while retaining
the notification objects and listener IDs.

[Application-defined connectors](../tests/fixtures/JmxConnectorProbe.java)
can supply a `JMXConnectorProvider` and a `JMXConnector`. The connector server
MBean and server forwarder interfaces are available. Starting with Java 23,
the [default Subject overload](../tests/fixtures/JmxDelegationProbe.java)
forwards a null subject to the no-argument method and rejects a non-null
subject with `UnsupportedOperationException`. Earlier targets require the
application to implement the overload.

[`JMXConnectorFactory`](../tests/fixtures/JmxConnectorFactoryProbe.java)
checks explicit protocol packages before service descriptors. It passes an
unmodifiable copy to a package provider and the original map to `connect`.
Java 8 ends service discovery when a provider returns null. Later targets try
the next provider. When a parent defines the selected provider, the factory
passes a child of the requested loader in the copied environment.

[Connector servers](../tests/fixtures/JmxConnectorServerProbe.java) use the
same provider search with `ServerProvider` and `JMXConnectorServerProvider`.
Application-defined servers can track connection IDs, send notifications,
handle registration callbacks and create clients for an active endpoint.
`SubjectDelegationPermission` supports basic permission name matching.
The test covers both direct callbacks and registration through an MBean
server. The built-in RMI transport remains pending.

[MBean creation](../tests/compare-jmx-creation.sh) resolves a public constructor
through the server's class loader repository or a named loader. Both local
and in-process RMI calls use the same registration path. The comparison
covers primitive and reference parameters, constructor exceptions, duplicate
names, and the domain list after successive removals.

`MBeanServerFactory` supports creation, lookup and release. Each local server
registers its delegate. The platform server also exposes selected Memory
attributes backed by the same `MemoryMXBean` used by `ManagementFactory`.
[The lifecycle test](../tests/fixtures/JmxFactoryProbe.java) checks both access paths.
Each server has a [class loader repository](../tests/fixtures/JmxLoadingProbe.java).
Search follows the bootstrap and system loaders, then registered class loaders
in registration order. Private loaders remain accessible by object name.
The default repositories search servers retained by the factory. Class loading
uses the archive's class resolution rules and does not initialize the class.
[Standard MBeans](../tests/fixtures/JmxStandardProbe.java) can expose a public
`FooMBean` interface on `Foo` or inherit it through a superclass. The compiler
generates calls for attributes and operations, including overloads selected
by signature. Registration callbacks and listeners use the original object.
Public constructor signatures are taken from the concrete archive class
without retaining unused constructor bodies. [Reflection-based metadata](../tests/fixtures/JmxReflectionProbe.java)
supports constructors, operations and attributes, including validation of
getter and setter signatures. [Descriptor tests](../tests/fixtures/JmxDescriptorProbe.java)
cover explicit metadata descriptors, the shared empty descriptor, immutable
field lookup and update errors. Standard MBeans expose the management
interface name, MXBean flag and metadata immutability flag. [Descriptor value tests](../tests/fixtures/JmxDescriptorValueProbe.java)
cover case-insensitive field names, nested arrays, cached hashes, formatting,
union conflicts and reuse of immutable inputs. Annotation-derived fields and
MXBean type conversion remain incomplete.

[StandardMBean and StandardEmitterMBean](../tests/compare-jmx-wrapper.sh)
support an explicit management interface, implementation replacement,
metadata hooks and notification forwarding. When the supplied emitter cannot
send a notification, the cast error identifies its implementation class.
Passing null to the protected
`getImpact` hook returns `MBeanOperationInfo.UNKNOWN`. Explicit interface selection
relies on class references visible in the deployment. [MBeanServerBuilder](../tests/compare-jmx-delegate.sh)
accepts an outer server and a delegate. The delegate reports JavaWC implementation
metadata and uses the runtime's server ID format.

[Local queries](../tests/compare-jmx-query.sh) bind the active server to the
calling thread while evaluating predicates and attribute expressions.
Remote expression serialization and formatting of compound expressions
remain incomplete. [JMX permissions](../tests/compare-jmx-permission.sh)
represent permission values and implication relationships. They grant
no additional access to host resources.

[Open MBean comparisons](../tests/fixtures/JmxOpenProbe.java) cover validation
of nested implementation arrays and covariant arrays passed to
`CompositeDataSupport` and `TabularDataSupport`. Run
`tools/low-load bash tests/compare-runtime.sh --jmx-open` for this group.

[AttributeList](../tests/compare-jmx-attribute-list.sh) checks existing
elements when a typed view is requested. [Metadata comparisons](../tests/compare-jmx-metadata.sh)
cover equality, hash codes, string rendering and `@DescriptorKey` conversion.
Class and enum arrays become string arrays. Nested annotations and nonempty
arrays of annotations raise `IllegalArgumentException`. JavaWC recomputes the
`MBeanInfo` hash on each call. [Field access](../tests/compare-jmx-fields.sh)
covers the shared wildcard object name and writes to inherited feature fields.
[Deserialization](../tests/compare-jmx-deserialize.sh) selects the loader
from the registered bean, repository or named loader. The comparison
covers stream initialization and primitive reads. Object graphs use the
runtime's existing `ObjectInputStream` implementation.

Local servers support [DynamicMBean registration, attribute access, invocation
and queries](../tests/fixtures/JmxDynamicServerProbe.java). The notification tests
cover [notification fields](../tests/fixtures/JmxNotificationProbe.java) and
[listener registration, filtering and removal](../tests/fixtures/JmxServerListenerProbe.java).
[Local JMX timers](../tests/fixtures/JmxTimerProbe.java) use the guest
`java.util.Timer` scheduler and JMX listeners. Direct calls through `Timer`
and `TimerMBean` support one-shot, fixed-delay and fixed-rate notifications,
including expiration while stopped. Local MBean servers also support registering
and controlling timers. Remote delivery remains unsupported.

[Object streams](../tests/fixtures/JmxWireProbe.java) support the default
serialized forms of `ObjectName`, `Attribute` and `Notification`. The
`--jmx-wire` option of `tests/compare-runtime.sh` checks property order,
canonical names, shared sources and circular user data against OpenJDK.

[Runtime class selection](../tests/compare-runtime-priority.sh) uses the
binary name, target Java release and enabled features. Direct calls,
reflection and [Servlet discovery](../tests/compare-runtime-priority-servlet.sh)
ignore shadowed application definitions, including annotations on them.
For example, an application can supply `javax.xml.catalog.CatalogFeatures`
on Java 8. On Java 9 and later the runtime supplies it. The reserved
`java.*` namespace remains unavailable for application definitions.

By default, OpenTelemetry classes come from the application. The archive
option `--enable-opentelemetry` gives each implemented API class priority over
an application class with the same binary name. Other classes in the same
package or nested JAR remain available. This selection applies to direct
calls and reflection. Use `--disable-opentelemetry` to override a configured
default.

The runtime supplies a subset of the OpenTelemetry Java API. It supports
`GlobalOpenTelemetry`, thread-local `Context` and `Scope`, and non-recording
spans. [Context wrappers](../tests/fixtures/otel/TelemetryFunctionProbe.java)
cover `Runnable`, `Callable`, `Supplier`, `Function`, `BiFunction`, `Consumer`
and `BiConsumer`. They restore the calling thread's context on return or
exception. The default tracer retains the parent span context.
It creates no new trace IDs and starts no SDK or exporter.

The default text map propagator leaves the carrier unchanged. With
`OpenTelemetry.propagating(ContextPropagators.create(W3CTraceContextPropagator.getInstance()))`,
applications can inject and extract `traceparent` and `tracestate` through Java
setters and getters. Invalid parents leave the supplied context unchanged.
A malformed state or one longer than 32,768 UTF-16 code units is discarded
without dropping a valid parent. State propagation supports the built-in
`TraceState` implementation.

`Baggage` and spans use separate context keys. A baggage builder captures
a sorted snapshot at each `build()`. The W3C baggage propagator reads
multiple header lines through `TextMapGetter.getAll`. It applies the
64-entry and 8,192-byte limits across the header values and preserves
entry metadata. Use `TextMapPropagator.composite(trace, baggage)` to run
both propagators in order. The default configuration sends neither header.

The built-in `AttributesBuilder` replaces entries by name. For example, after
writing a string over a long named `x`, the string key retrieves the new value
and the long key returns `null`. Each `build()` snapshots the mapping in key
order. Array values follow the Java API's sharing rules. Reference varargs
retain the supplied array, while primitive varargs are boxed into a new array.
Both lists support element replacement.

[Structured values](../tests/fixtures/otel/TelemetryValueProbe.java) can be
used as log bodies and as span or log attributes. `Value.of(List)` exposes
a read-only view of the supplied list. The varargs, map and byte array
overloads take snapshots. A binary value returns a fresh read-only
`ByteBuffer` on each call to `getValue()`. Its text form uses Base64.
Nested values use JSON syntax and preserve the order of repeated keys in
a `KeyValue` sequence. An empty value renders as an empty string on its
own and as `null` inside a container.

The bundled API supplies non-recording meters, synchronous and
observable instruments, loggers, log record builders and the severity enum.
Recording a measurement or emitting a log sends no data. Observable callbacks
are neither retained nor invoked. Closing their handles is safe to repeat.
The runtime has no active Rust SDK or OTLP exporter yet.

[The comparison](../tests/compare-otel.sh) uses `JAVAWC_OTEL_CLASSPATH` pointing
to the API, context and common jars from OpenTelemetry Java 1.68.0. These jars
are used only for javac and the reference JVM. The test compiles each probe
as a separate application JAR without the OpenTelemetry classes. It compares
standard output. A null getter or a malformed percent escape in a baggage
value can also trigger a warning on the reference JVM's standard error.
JavaWC currently returns the fallback context or skips the malformed entry
without issuing that diagnostic.

## Browser display

For a plain JAR, `compile --main-class=demo.BrowserMain` selects a public
class declaring `public static void main(String[])`. Alternatively,
`compile --applet-class=demo.BrowserApplet` selects a public concrete
Applet with a public no-argument constructor. These options are mutually
exclusive. They can also appear in the `compile` array of `jwc.config.json`.
The compiler includes the selected entry and UI support in a core Wasm
file. Keep the default compilation path for Servlet and Spring Boot archives.
Module paths and split JARs are unsupported for display entries.

- `run` sets `java.awt.headless=true` for a display entry. Main receives
  command-line arguments. Applet construction throws `HeadlessException`.
- `serve` sets `java.awt.headless=false` and listens at `127.0.0.1:8080`
  by default. Use `--listen HOST:PORT` to change the address. The server
  accepts one active WebSocket session. Opening the page starts a fresh
  instance with empty main arguments or calls `init` and `start` on a new
  Applet. Closing its connection calls `stop` and `destroy` after the current
  callback returns. The browser listener has no login or TLS. Use it only
  on a trusted local machine with applications you trust.

A browser session hosts an Applet or application with one or more Frames.
The compiler maps supported GUI classes to JavaWC peers. Reflection can expose these implementation
classes. Recompile the JAR to use new controls and events.

| AWT | Browser behavior |
| --- | --- |
| Frame, Panel, Label, Button | Frames share one page. Each has a titled section, a close button and its own menu bar. Component insertion and removal update the DOM. |
| PopupMenu | Attach the menu with `Component.add`, then call `show` from a listener. Right-button release reports `MouseEvent.isPopupTrigger()`. Escape dismisses the browser popover. |
| MenuBar, Menu, MenuItem, CheckboxMenuItem | Native disclosure controls, buttons, separators and checkboxes. Submenus support Tab, Space, Enter and Escape. MenuShortcut handles letters and digits with Ctrl or Meta and optional Shift when the browser delivers the shortcut. |
| Dialog | Modal and modeless HTML dialogs with a title, a close button and Java callbacks. |
| TextField, TextArea | Single or multiline input, read-only state, up to 8192 UTF-16 code units per edit. Edits reach Java on change or Enter in a TextField. |
| Checkbox, CheckboxGroup | Checkboxes and mutually exclusive radio buttons. |
| Choice, List | Native select controls with optional multiple selection for List. Enter or double-click activates a list item. |
| Scrollbar | Horizontal or vertical range input. The upper bound is the maximum minus the visible amount. |
| ScrollPane | A single child in a browser scroll area. Java can change the position and listen for adjustment events. Use explicit sizes for the viewport and content. Scrollbar thickness and browser layout metrics can affect the actual range. |
| CardLayout | Show a card by name or navigate by index with first, last, next and previous. Inactive cards are hidden and ignore input. |
| GridBagLayout | CSS grid with explicit and relative coordinates, spans, REMAINDER, weights, minimum track sizes, insets, internal padding, fill and directional anchors. Each axis supports up to 4096 tracks. |
| FlowLayout, BorderLayout, GridLayout, null layout | CSS flex, grid or explicit positioning. Browser metrics can differ from AWT. |
| Canvas, Applet, custom Component | The guest paints into a BufferedImage. The server sends a PNG to an HTML canvas. Each dimension is limited to 4096 pixels. The initial Applet size is 640 by 480. |

GridBagLayout copies each set of constraints, including its Insets. The
browser measures native controls when the guest updates the display.
Use `applyComponentOrientation` to change the writing direction of a
container and its descendants. Logical GridBag anchors follow the direction,
while WEST and EAST stay on their physical sides. When preferred sizes
exceed the available area, the layout uses minimum sizes and distributes
extra space according to the weights. A grid can overflow a container
smaller than its minimum size.

For baseline anchors, the browser measures the text baseline of native
controls. A custom `getBaseline` receives the preferred size plus internal
padding. The prototype aligns components in the first row of their span.
Java's baseline resize policies are not implemented.

After each display update, the browser reports the resolved grid to Java.
Input listeners can query the most recently reported column widths and
row heights with `getLayoutDimensions()`, the distributed weights with
`getLayoutWeights()` and the grid origin with `getLayoutOrigin()`.
`location(x, y)` maps a point in the grid container to a column and row,
including right-to-left column order. Before the first report, both axes
are empty and both point queries return (0, 0). Changes made in a listener
become measurable after the browser renders the next update.

Visible child components report their bounds in whole CSS pixels relative
to their parent’s content area after each display update. Java can read
these values through `getBounds()`, `getLocation()`, `getSize()` and the
individual coordinate and size getters. Explicit sizes and positions remain
separate layout inputs. Hidden children keep their last bounds. Top-level
windows retain their Java coordinates and sizes. For hit testing,
`getComponentAt` selects a direct child and `findComponentAt` descends
through visible containers. These queries use local component coordinates.

`ComponentListener` and `ComponentAdapter` receive move, resize, show
and hide events through the guest event queue. A bounds change posts
resize before move when both change. Repeating the same bounds or
visibility produces no additional events. The browser reports child
bounds after layout. The guest dispatches these events after the last
batch and sends listener updates without waiting for user input. Changing
a component’s own visibility triggers show or hide. Hiding an ancestor
does not change the child’s own visibility flag.

`ContainerListener` and `ContainerAdapter` receive synchronous events
after the child list and parent reference change. Moving a child between
containers reports removal before addition. `removeAll()` reports each
child separately. `isAncestorOf` checks the parent chain.

Controls expose explicit accessible names and descriptions. Custom drawing
does not expose the semantics of individual shapes. Key and focus listeners
make drawing surfaces tabbable. The prototype delivers action, item, text,
adjustment, mouse, motion, key and focus callbacks. Key codes and modifier
masks approximate AWT. Event consumption cannot cancel browser defaults.
Frames and dialogs receive opening, closing and disposal notifications.
Frames also receive activation changes. Frame shortcuts follow the active
section. `toFront()` and `toBack()` change activation within the page.
Independent OS windows, stacking and dragging are unavailable.
`requestFocusInWindow()` schedules browser focus on the next display update.
The browser ultimately decides whether to grant focus.
`setFocusable(false)` excludes a component from Tab navigation and rejects
focus requests. Browser focus changes update `Component.hasFocus()`,
`Window.getFocusOwner()` and the current `KeyboardFocusManager`. A
`FocusEvent` identifies the opposite component when the browser provides
a mapped control. Temporary focus changes are treated as permanent.
Ordinary Tab navigation follows the HTML controls. For an explicit
`FocusTraversalPolicy` on a focus cycle root, Tab and Shift+Tab ask Java
for the next or previous component. The browser applies the request
after the callback. Clearing the policy on a frame restores the default
order. `transferFocus()`, `transferFocusBackward()` and the corresponding
`KeyboardFocusManager` methods also work from Java. The built-in policy
walks the component tree in container order and skips hidden, disabled
and non-focusable controls. An application that disables traversal keys
or installs a cyclic policy should provide a keyboard route out of it.

The close button and Escape in a modal dialog send `windowClosing`.
Register a listener that calls `dispose()` or `setVisible(false)` to close it.
A modal `setVisible(true)` runs a nested event loop until the dialog is
hidden or disposed. Modeless dialogs return immediately. Disconnecting
the browser ends the session even if a listener ignores the close event.

`EventQueue.invokeLater` runs queued work after startup and between input
callbacks. All callbacks run sequentially in the guest. A long-running
callback blocks display updates. Separate dispatch threads, animation
timers, custom traversal key sets, focus traversal policy providers, file dialogs, screen devices, Applet
networking and parameters, audio playback, Swing and native GUI windows
remain unsupported.

Run `tools/low-load bash tests/compare-browser.sh` with a JDK supporting
`--release 8` and Python's `websocket-client` package. The test uses
[BrowserMain](../tests/fixtures/BrowserMain.java),
[BrowserControls](../tests/fixtures/BrowserControls.java),
[BrowserMenus](../tests/fixtures/BrowserMenus.java),
[BrowserFrames](../tests/fixtures/BrowserFrames.java),
[BrowserCards](../tests/fixtures/BrowserCards.java),
[BrowserGridBag](../tests/fixtures/BrowserGridBag.java),
[BrowserDirection](../tests/fixtures/BrowserDirection.java),
[BrowserComponentEvents](../tests/fixtures/BrowserComponentEvents.java),
[BrowserFocus](../tests/fixtures/BrowserFocus.java) and
[BrowserApplet](../tests/fixtures/BrowserApplet.java). Set
`JAVAWC_CHROMIUM` to a Chromium executable and make `playwright-core`
available to Node.js to include [DOM checks](../tests/fixtures/browser_dom.cjs).

## Headless AWT

`Applet` checks `GraphicsEnvironment.isHeadless()` in its constructor.
When headless, both direct and subclass construction throw
`HeadlessException`. Reflective construction through `Constructor.newInstance`
wraps it in `InvocationTargetException`. `Beans.instantiate` reports a
`ClassNotFoundException` with the constructor failure as its cause.
No `AppletInitializer` callbacks run on failed construction.

The applet interfaces remain available for linking. The default headless
runtime has no display peer. The static `Applet.newAudioClip` factory returns
a silent clip. `Panel` and `Container` preserve the type hierarchy only.
Run `tools/low-load bash tests/compare-runtime.sh --headless-applet`
to compare the headless behavior with OpenJDK.

Swing and its subpackages remain excluded, including headless Swing.

The headless runtime excludes desktop integration (`java.awt.desktop`),
clipboard and data transfer (`java.awt.datatransfer`), drag and drop
(`java.awt.dnd`), UI event handling (`java.awt.event`) and input methods
(`java.awt.im`, including `java.awt.im.spi`). Windows, controls, GUI layout,
keyboard and pointer control, screen automation and onscreen buffer
strategies are outside the target too.

Offscreen drawing, color, geometry, fonts, raster processing, ImageIO,
JavaBeans and server-side print output remain in scope. The
[declaration inventory](JAVA_SE_25.md) keeps image and font methods on
`Toolkit` and excludes its desktop operations. It also excludes full-screen
control, display mode changes and window translucency. A type used in a signature or
a package listed in JDK module metadata does not imply runtime support.

Run `bash tests/compare-runtime.sh --headless-awt` to compare headless mode,
color conversions and buffered images with OpenJDK.

Headless AWT applications can query the graphics environment and its
headless status. Display-dependent screen and window bounds queries raise
`HeadlessException` with the selected Java release's message.

`ImageIO` uses `skia-rs-codec` for PNG, JPEG, WBMP and fallback BMP decoding. It writes
PNG, opaque JPEG, BMP and binary WBMP from `BufferedImage`,
including subimages. The `gif` codec reads individual frames and writes
single-frame GIFs. It treats alpha values below 255 as transparent and
reduces truecolor input to at most 256 palette entries. The GIF writer
accepts `LZW` (also `lzw` on Java 8). Its progressive mode selects sequential
(`MODE_DISABLED`) or interlaced (`MODE_DEFAULT`) output. With a null
write parameter or `MODE_COPY_FROM_METADATA`, the writer checks the
`IIOImage` metadata for a native or extra GIF tree first. It uses
`ImageDescriptor.interlaceFlag` from that tree or a scan count greater
than one from the standard `Compression/NumProgressiveScans` node.
Explicit modes take precedence. With no image metadata or explicit mode,
heights 2 through 4 use sequential rows to avoid losing pixels in OpenJDK
readers. Other heights use interlacing. The GIF writer passes supported palette
indices and byte-gray samples directly to LZW. On read, the local color
table takes precedence over the global one. The result retains the
transparent index. Tables of 2, 4, 8 and 16 colors use a
`TYPE_BYTE_BINARY` image with 1, 2, 4 and 4 bits per sample respectively.
Larger tables use `TYPE_BYTE_INDEXED`. Unused slots are padded with black.
`tests/compare-image-indexed.sh --gif` checks both kinds of table and
the indices after writing a subimage. Other GIF metadata may change.

For GIF reads starting at pass zero, the decoder stops after the requested
passes. Unread rows retain their previous samples in an existing image
and use palette index zero in a new image. A positive start pass still
reads all rows in javawc, while OpenJDK leaves them untouched.
Full reads preserve every row of interlaced images. [A short GIF probe](../tests/fixtures/ImageInterlacedGifProbe.java)
identifies missing or reordered rows in OpenJDK for heights 2 through 4.
See the [GIF exchange test](../tests/compare-image-gif.sh).
The Java 11, 17, 21 and 25 profiles
also support classic TIFF through a Rust adapter. It reads individual
pages from strips or tiles with unsigned 8- or 16-bit grayscale samples,
8-bit RGB or RGBA components, or 1-, 2-, 4- or 8-bit palette indices. Input supports raw,
PackBits, Deflate, TIFF LZW and JPEG blocks with local or shared tables. Edge tiles are cropped to the image
bounds for new images. Binary images retain one bit per sample. Indexed
images keep their sample depth and indices. ColorMap components are
converted from 16 to 8 bits on input and scaled back by 257 on output.
`tests/compare-image-indexed.sh --tiff` checks custom color maps. The
[palette comparison](../tests/fixtures/ImageTiffPaletteProbe.java) covers
strip and tile input, translated subimages and subsampled tile output.
Default output uses a single uncompressed strip. The [single-band probe](../tests/fixtures/ImageTiffGrayProbe.java)
checks grayscale, binary and indexed samples, including subimages,
source band selection and subsampling. Among single-band types, JPEG
compression accepts 8-bit gray and rejects 16-bit gray, binary and
indexed input with `IIOException`. A JPEG-compressed
TIFF read into a 16-bit destination retains the 8-bit values.
Explicit TIFF writers support strips or
tiles with raw, PackBits, LZW, ZLib or Deflate data. Tile dimensions round
to the nearest positive multiple of 16. For opaque RGB output the JPEG
option uses YCbCr 4:2:0 subsampling. By default each strip or tile is
self-contained. To share tables, pass an `IIOImage` with metadata from
`TIFFDirectory.getAsMetadata()` containing `JPEGTables` (tag 347).
An empty field requests tables generated for the selected quality.
The writer accepts a pair of 8-bit quantization tables (IDs 0 and 1)
and a complete set of DC and AC Huffman tables for both IDs. When the
Huffman codes differ, the runtime recodes the scan without changing the
quantized coefficients. For one-bit images, CCITT RLE,
T.4 and T.6 are supported in both directions. Explicit CCITT encoding
requires a binary source and uses WhiteIsZero. T.4 output alternates
one- and two-dimensional rows. The reader also accepts one-dimensional
T.4, aligned end-of-line markers and reversed bit order. The optional
uncompressed fax extension remains unsupported.
BigTIFF and metadata round trips are
outside this path. Run `tests/compare-image-tiff.sh` to
exchange images with OpenJDK. The parameter and table APIs are separate
from the default encoders used by `ImageIO.write`.
The format name, MIME type
and suffix lists reflect the codecs available for each direction.
The byte stream overloads leave caller-owned streams open.
When no built-in reader recognizes the signature, `ImageIO.read(ImageInputStream)`
returns null with the original byte and bit positions and earlier marks intact.
Once a reader is selected, it closes the input on success, a decoding error
or a subsequent read error. The [custom stream test](../tests/fixtures/ImageCustomStreamProbe.java)
also covers short reads and writing PNG to an application-defined stream.
An IOException during format detection counts as a failed probe. On a PNG
write error, ImageIO still flushes the stream. A flush failure takes precedence
over the write exception.
For [partial writes](../tests/fixtures/ImagePartialWriteProbe.java), GIF wraps
stream errors in `IIOException` for the header, graphic control extension and
image descriptor, and propagates the original exception for image data.
TIFF transfers the encoded byte array in one pass. OpenJDK seeks between
directory entries and tag values. On failure, the stream position and the
bytes already written can therefore differ. For example, a stream rejecting
writes at positions 54 and above stops at 54 in javawc and 160 in OpenJDK
25 for the test's 32×32 RGB image.
`ImageIO.write` flushes an explicit `ImageOutputStream` and leaves it open. Cache use defaults to
enabled. With an explicit `ImageIO.setCacheDirectory`, stream operations
stage encoded bytes in temporary files under a preopened directory. Disabling
the cache or leaving the directory unset keeps those bytes in memory.
The file overloads use the runtime's preopened directories directly.
Array reads on `FileImageInputStream` and `FileImageOutputStream` delegate
the requested range to `RandomAccessFile` without reading ahead.
`FileImageOutputStream` flushes pending bits before passing a byte range
to `RandomAccessFile.write`, including empty or invalid ranges.
The URL overload reads through Java
`URL.openStream()`, so it also accepts resources bundled inside an archive.
The adapter buffers the complete input, limits decoded images to 67,108,864
pixels. It stores WBMP as a binary raster. For nonanimated grayscale PNG
without a transparent color key, the `png` decoder preserves samples at
1, 2, 4, 8 and 16 bits. Packed grayscale images expose `TYPE_BYTE_BINARY`
with 2, 4 or 16 colors. Byte and ushort gray rasters retain their native
precision. [Grayscale PNG output](../tests/fixtures/GrayPngWriterProbe.java)
streams rows directly from the raster, including translated subimages
and subsampled regions. Run `tests/compare-image-io.sh --gray` to exchange
these files with OpenJDK.

For a grayscale PNG with a transparency key, Java 8 ignores the key.
On Java 11 and later the default destination is a two-band `TYPE_CUSTOM`
image. The reader compares the key with the rescaled gray sample. A PNG
with explicit gray and alpha samples retains both bands at 8 or 16 bits
per component on all supported releases. PNG output preserves the samples
of both bands, including subimages. Run
`tests/compare-image-readers.sh --gray-key` to check [the reader and round trips](../tests/fixtures/ImageGrayKeyProbe.java).

For the default 256-color `TYPE_BYTE_INDEXED` palette, PNG input and output
retain the raster indices. PNG input also recognizes an opaque 256-step
gray ramp as an indexed image. The same `--gray` comparison covers all palette
entries, subimages and subsampling. A supplied single-band destination can
also receive indices from other palettes.

New images retain custom PNG palettes at 1, 2, 4 and 8 bits and custom
BMP palettes at 1, 4 and 8 bits. The raster holds indices, including
distinct indices for identical colors. Subimages share the original
`IndexColorModel`. PNG preserves palette transparency. BMP palette entries
are opaque. [The indexed image comparison](../tests/compare-image-indexed.sh)
checks both readers, cropped and subsampled reads, edits and file exchange
with OpenJDK. It includes partial Adam7 reads and interlaced writes with
source band zero selected. Recompile older Wasm applications to use
custom palettes.

Explicit PNG writers use Adam7 for `MODE_DEFAULT` and sequential output
for `MODE_DISABLED` or `MODE_COPY_FROM_METADATA` without metadata. Java 11
and later profiles expose Deflate compression controls. Run
`tests/compare-image-io.sh --passes` for the [pass selection and
compression comparison](../tests/fixtures/ImagePngPassProbe.java).
The RGBA8 conversion used by other decoders can lose palette indices,
higher bit depths and metadata.
`ImageIO` includes reader and writer names, MIME types and suffixes from
providers registered manually or through `META-INF/services`. The
[plugin comparison](../tests/compare-image-plugins.sh) covers removal,
rescanning and both convenience overloads of an explicit `ImageWriter`.
Reader and writer lookup by name, suffix or MIME type includes registered
providers. Each iterator creates matching plug-ins on `next()`. Automatic
selection restores the stream position after probing a reader and checks
the image type with each matching writer provider.
[ServiceRegistry ordering](../tests/fixtures/ImageSpiProbe.java) supports
multiple constraints, reversal and removal. Ordered iteration skips cycles
and their dependents before filtering. Deregistration clears the provider’s
constraints. This includes ordering custom input stream providers against
the built-in input stream provider. [Codec ordering](../tests/fixtures/ImageCodecOrderProbe.java)
also applies to built-in readers and writers. Explicit preferences affect
lookup and convenience reads and writes. Removing a provider removes its
aliases unless another registered provider still advertises them. The order
of unconstrained providers can differ from OpenJDK.

[Custom RenderedImage implementations](../tests/fixtures/ImageRenderedProbe.java)
can supply standard sample and color models. The built-in writers reuse an
exactly matching single tile or request the assembled raster with `getData()`.
Source regions are translated into raster coordinates before subsampling.
The comparison uses a zero-origin copy of the visible pixels to avoid
[OpenJDK's translated GIF failure](ISSUES_OpenJDK.md#rendered-origin).
For TIFF, `ImageReader.readAsRenderedImage` retains the compressed input and
[decodes tiles or strips on demand](../tests/fixtures/ImageTiffLazyProbe.java).
The reader still buffers the compressed file in memory. Image and tile dimensions
use complete subsampling periods. Destination offsets affect the returned raster
without changing the displayed dimensions. `getTile` and `getData(Rectangle)`
return rasters at the requested origin. Other built-in codecs decode eagerly.
These tests do not cover arbitrary custom color and sample models.
[Stream and file comparison](../tests/compare-image-io.sh)
· [Archive resource comparison](../tests/fixtures/ImageIoResourceProbe.java)
· [BMP and WBMP comparison](../tests/fixtures/ImageIoBitmapProbe.java)
· [Cache settings and cleanup](../tests/fixtures/ImageIoCacheProbe.java)

`IIOParam`, `ImageReadParam` and `ImageWriteParam` store and validate
regions, subsampling, band selections, destinations and compression options
in WasmGC. The BMP and JPEG subclasses expose top-down output, progressive
mode, quality settings and JPEG tables as applicable. The
[parameter comparison](../tests/compare-image-params.sh) checks defensive
copies and invalid combinations. These objects are independent of the
`ImageIO.read` and `ImageIO.write` convenience methods. Explicit writers use the
source region, subsampling periods and offsets, BMP row order, JPEG quality and TIFF
tiling and compression settings. The PNG writer applies `setSourceBands`
to raster samples in the requested order. It reads selected pixels directly,
including translated subimages, and retains 16-bit grayscale and alpha
samples. Run `tests/compare-image-io.sh --bands` for the
[band selection probe](../tests/fixtures/ImagePngBandsProbe.java).
The [writer region probe](../tests/fixtures/ImageWriterRegionProbe.java)
compares PNG, BMP and TIFF pixels with the source and checks the effect of JPEG
quality on encoded size. The [JPEG comparison](../tests/compare-image-jpeg.sh)
checks sequential and progressive output with and without optimized Huffman
tables. The [external table probe](../tests/fixtures/JpegExternalTablesProbe.java)
exchanges abbreviated JPEG files using `setEncodeTables` and `setDecodeTables`.
RGB output uses two quantization tables in copy-from-metadata mode.
External 8-bit and 16-bit tables support divisors from 1 to 32767 in
both directions. For DC divisors above 2048, the writer compensates for
the encoder's limit on blocks whose component samples are all zero. Sequential output uses SOF1 when
any divisor exceeds 255.
Explicit quality overrides these values. Progressive and optimized outputs
retain their generated Huffman tables. Sequential output with optimization
disabled uses the supplied DC and AC tables for IDs 0 and 1.
The JPEG writer reads standard `BufferedImage` types 1–10 directly,
including the stride and offset of subimages. It avoids the full-image
`getRGB` array for these types. Premultiplied ARGB and ABGR follow their
respective child raster conversion and exception behavior. A single
selected channel produces grayscale. Three channels from RGB can be
reordered, and three selected from ARGB are treated as YCbCr.
[Four-component JPEG input](../tests/fixtures/ImageJpegCmykProbe.java)
preserves CMYK samples, including YCCK conversion, in a custom opaque
image. Raster access exposes the four ink levels. RGB access uses the
simple CMYK conversion for unprofiled images. The Java 8 target accepts
these images like OpenJDK 11 and later. The comparison excludes ICC
color correction and four-component output.

The [destination type probe](../tests/fixtures/ImageDestinationProbe.java)
compares direct reads and all 13 standard destination types for JPEG, GIF,
PNG, BMP, WBMP and, from Java 11, TIFF. For YCbCr JPEG, a request for
`TYPE_BYTE_GRAY` reads the Y component before RGB conversion. The same request
for a directly encoded RGB JPEG throws `IllegalArgumentException`. The
reader honors the Adobe APP14 transform when component IDs suggest a
different color space. For indexed
GIF and PNG with a different opaque palette of the same depth, the Java 8
profile uses the requested standard palette. Later profiles reject the
request. With no explicit type, the source palette is retained.

The [band probe](../tests/fixtures/ImageJpegBandsProbe.java) checks
one- and three-component JPEG input, source ordering, destination band
validation, subsampling, translated destinations and exception classes.
Grayscale input defaults to `TYPE_BYTE_GRAY` with the original samples.
Reading a grayscale JPEG into an existing `TYPE_BYTE_GRAY` image also
copies the gray samples directly, including for a JPEG embedded in a BMP.
Explicit band reads into 565, 555 and binary destinations keep the low
bits of decoded samples. For 565 and 555 output, single-channel extraction
uses the source bit width. Full permutations use each output slot’s width.
If a green sample exceeds 31 and moves to a five-bit slot, javawc keeps
the source widths for that pixel. OpenJDK 25 produced inconsistent values
for this case with green set to 32.

`ImageIO.read` returns the first image. [Explicit readers](../tests/compare-image-sequences.sh)
can count and seek to individual GIF frames, concatenated JPEG images and
classic TIFF pages. The reader indexes compressed offsets on the first
search or nonzero index request. GIF frames are returned individually
without compositing. [Region reads](../tests/compare-image-readers.sh)
support source regions, subsampling, destination offsets and clipping to an
existing destination. They retain compressed data until input replacement,
reset or disposal. PNG band selection and partial Adam7 reads decode by row.
Other region reads may allocate a full intermediate raster.
For 8-bit truecolor PNG, explicit readers accept RGB, BGR and 3-byte BGR
destinations for RGB input, and ARGB and 4-byte ABGR for RGBA input.
An RGB transparency key also enables 4-byte ABGR on Java 11 and later,
including images where no pixel matches the key. Java 8 ignores the key.
Recompile older Java 8 Wasm modules for this behavior in explicit readers.
For grayscale PNG a requested destination type must match the input's
sample depth and palette. The default binary specifier has only two colors. With an existing single-band destination the reader scales
samples to its bit depth and writes the raster directly.
Explicit PNG readers apply `setSourceBands` and `setDestinationBands` to
raster samples, preserving other components in supplied destinations.
Selecting just red from RGB works on Java 8. The Java 11, 17, 21 and 25
profiles currently reproduce OpenJDK’s `IIOException` for this request.
The cause is not reproduced and this compatibility choice is pending.
Run `tests/compare-image-readers.sh --bands` for the
[PNG reader probe](../tests/fixtures/ImagePngReadBandsProbe.java).
For interlaced PNG, partial `setSourceProgressivePasses` reads consume
the shared Deflate stream through the last requested Adam7 pass. The reader
discards earlier passes and transfers selected pixels in blocks of up to
4,096 pixels. Unselected pixels in a supplied destination are preserved.
Noninterlaced PNG, BMP, WBMP and TIFF ignore the requested pass range.
[Reader comparisons](../tests/fixtures/ImageReaderRegionProbe.java) cover
one pass starting at 0, 1 or 7. Other destination type requests,
two-component JPEG output, TIFF writes with fewer bands and progressive reads for JPEG and
GIF remain incomplete.

The BMP reader handles 40-, 108- and 124-byte Windows headers with 1-, 4-
and 8-bit palettes, 8-bit gray, 16-bit RGB555
or RGB565, 24-bit BGR and 32-bit RGB or BGR. It also handles 12-byte
core headers for 1-, 4-, 8- and 24-bit images. The 52- and 56-byte
extensions are accepted on all profiles, including Java 8. Supported alpha
masks on 32-bit sources preserve ARGB. The writer preserves the
supported sample depths through 24 bits and emits 24-bit BGR for opaque
32-bit RGB and BGR sources. Run `tests/compare-image-readers.sh --bmp-raster`
for the [BMP exchange test](../tests/fixtures/ImageBmpRasterProbe.java).
It covers both row orders, cropped views, subsampling and existing rasters.

RLE4 and RLE8 reads use a single scanline buffer and skip expansion of
unselected rows. Java 8 targets follow the later JDKs for valid streams
that 8u514 rejects. Set `JAVAWC_BMP_REFERENCE_JAVA` to a Java 11 or newer
executable to select the reference for these cases and the extended headers.
The default is the Java executable next to `javac`. Embedded PNG and JPEG
payloads use the corresponding reader when the format and dimensions
match the BMP header.

For uncompressed 24-bit BMP input the reader uses both band lists together.
A new image follows the source band order. Nonstandard permutations
report `TYPE_CUSTOM` and retain their byte offsets in the pixel-interleaved
sample model. The reader samples ordinary uncompressed BGR rows directly,
including partial band reads. A supplied `TYPE_3BYTE_BGR`
image receives the original bytes for a full read and uses BGR offsets
for a partial read. Run `tests/compare-image-readers.sh --bmp-bands`
for the [BMP probe](../tests/fixtures/ImageBmpBandsProbe.java).

When reading a 24-bit uncompressed BMP into an existing image of a different
standard type, javawc converts colors to the destination format. A partial
read leaves pixels outside the destination region unchanged. In the same
cases, [OpenJDK 8, 11, 17, 21 and 25 can throw or misplace color components](ISSUES_OpenJDK.md#bmp-destination).
For example, a full read into `TYPE_INT_RGB` throws `NullPointerException`
on the JDKs tested, and `TYPE_4BYTE_ABGR` can receive incorrect colors.
`tests/compare-image-readers.sh --bmp-destination` checks full and partial
reads against a normal JDK decode followed by `BufferedImage.setRGB`.

The [sample model probe](../tests/fixtures/ImageSampleModelProbe.java)
(`--sample-model`) checks layout metadata for the 13 standard
`BufferedImage` types, translated children, subimages and raster copies.
This covers getters on models returned by the runtime. Direct construction
of sample models and their `DataBuffer` operations remain incomplete.
For 1-, 4-, 8-, 16- and 32-bit BMPs, a new image validates the source
subset against the original color model when both band lists are set.
Existing images of the same type retain the original sample order.
The raster comparison checks the pixels and exception classes for these cases.
Repeated reads of indexed BMPs on Java 8 targets follow the later JDKs.
A partial read after a full read returns the selected samples even when
the reader still uses the same input. [OpenJDK 8 can return only zero
indices in this case](ISSUES_OpenJDK.md#bmp-repeat).
For indexed BMP output, javawc can also write a subsampled view with
source band `[0]` explicitly selected. OpenJDK 8, 11, 17, 21 and 25 throw
`IllegalArgumentException` for this selection. Run
`tests/compare-image-indexed.sh --bmp-band` to compare the two results.
Embedded color profiles, other cross-type transfers,
out-of-range offsets in partial reads
and BMP write bands remain incomplete.

The GIF writer accepts an omitted source band list or `[0]` and rejects
other lists with `IllegalArgumentException`. GIF reads and WBMP reads and
writes ignore the band lists. TIFF reads support selecting and reordering
8-bit RGB and RGBA components. Reading RGB into a supplied RGBA image
preserves its alpha. The TIFF writer supports full band permutations
for RGB and RGBA images of standard types 1–7. It reads raster samples
directly from subimages and records associated alpha in ExtraSamples.
Default reads of 8-bit RGB and RGBA TIFFs report `TYPE_CUSTOM` with
band offsets [0, 1, 2] or [0, 1, 2, 3]. Associated alpha stays premultiplied.
Earlier Wasm modules using the palette-only imports retain their original
default types. Unsupported explicit destination types now raise
`IIOException` for those modules too.
The [TIFF band probe](../tests/fixtures/ImageTiffBandsProbe.java) covers
uncompressed strips and Deflate tiles with subsampling. The [destination probe](../tests/fixtures/ImageTiffDestinationProbe.java)
checks transfers into existing subimages. The reader copies associated
alpha samples directly and scales 1-, 2-, 4- and 8-bit palette indices
to the destination sample depth. A binary destination rejects palettes
wider than one bit. A larger destination can receive edge tile padding.
Default reads keep the original image dimensions. Run `tests/compare-image-readers.sh --codec-bands` for
the [format-specific checks](../tests/fixtures/ImageCodecBandsProbe.java).

The Java 11, 17, 21 and 25 profiles provide all seven standard TIFF tag sets.
The compiler uses [176 tag definitions](../src/runtime_data/tiff-tags.tsv)
from OpenJDK 25 and emits the sets referenced by the application.
[`tests/compare-tiff.sh`](../tests/compare-tiff.sh) checks the tag definitions,
custom sets, value names, and numeric and string conversions for all 13
`TIFFField` data types. `TIFFImageReadParam` stores the allowed sets and the
unknown-tag policy. `TIFFDirectory` indexes fields by tag number and supports
nested directories. Run `tests/compare-tiff.sh --directory` to check the
[read parameters and directory operations](../tests/fixtures/TiffDirectoryProbe.java),
including replacement, ordering, removal and cloning. Both probes match
OpenJDK 11, 17, 21 and 25.
The [metadata tree comparison](../tests/fixtures/TiffNodeProbe.java)
(`bash tests/compare-tiff.sh --node`) covers conversion between
`TIFFField` and DOM nodes for all 13 field types. `TIFFDirectory.getAsMetadata()`
takes a snapshot of directory membership and shares ordinary fields.
`createFromMetadata` returns the backing directory for this implementation
and accepts application metadata with native TIFF trees, including the
extra format list. Nested directories resolve the seven built-in tag sets
independently. A failed native tree parse leaves the target unchanged.
Invalid roots, children and unrelated SDK types retain the offending DOM
node. Missing tag set classes and missing factories are reported as
`RuntimeException` with a `ClassNotFoundException` or `NoSuchMethodException`
cause, respectively. The TIFF reader for metadata trees uses the SDK class
catalogue. An application-defined tag set is invisible to the bootstrap
loader used by OpenJDK 11, 17, 21 and 25.
Standard tree conversion covers common color, compression, sample,
orientation, text, alpha, dimension, palette and date tags. The
[tree comparison](../tests/fixtures/TiffNodeProbe.java) includes all ten
text keywords. Only the first string from each field is exported. If
BitsPerSample is absent, an Exif IFD pointer implies 8-bit samples,
one for grayscale or three for RGB. An explicit sample depth wins.
Compression
code 6 maps to `Old JPEG` in both metadata directions. The codec does
not decode old-style JPEG blocks. Orientation 0 produces an attribute
with a null value. Unrecognized resolution units suppress both position
nodes. An absent unit defaults to inches. An unrecognized color space
prevents `BlackIsZero=FALSE` from implying grayscale. Palette channels
are reduced from 16 to 8 bits by integer division by 257. Import multiplies
by 257, fills gaps with black and uses the last entry for a repeated index.
The importer rejects palette indices outside 0–65535 before allocating the
color map. Explicit TIFF keywords take precedence over title, description
and author.
The standard tree exposes subimage flags. OpenJDK rejects their reverse
conversion because NewSubfileType requires LONG and the importer uses SHORT.
javawc imports `SubimageInterpretation` as a single LONG in tag 254 for
`ReducedResolution` (1), `SinglePage` (2) and `TransparencyMask` (4).
In a standard `IIOMetadataNode` tree, a single `TransparencyMask`
declaration with `GRAY` restores photometric interpretation 4 unless
`BlackIsZero` is false. The order of Chroma and Document is immaterial.
An earlier mask flag in the destination directory does not affect a new
grayscale merge.
Use the native TIFF tree to retain combinations of flags. The standard
tree exposes only one interpretation, with mask taking priority over
reduced resolution and then single page.
For inch-based `HorizontalPosition` and `VerticalPosition`, javawc follows
OpenJDK 11, 17, 21 and 25 and multiplies the offset by 254. A 0.5-inch
offset therefore appears as 127 mm even though it measures 12.7 mm.
This conversion applies only to position metadata. Application-defined tag set factories
are not invoked. Integration with file codecs remains incomplete.

`BufferedImage` supports pixel and rectangular RGB reads and writes in the
13 predefined image formats, including packed, grayscale, and indexed images.
The image's writable raster exposes the stored band samples and is also
available as its single writable tile. Subimages and translated raster views
share the pixel array and retain their own bounds and raster parent.
The images expose their color-model metadata, component sizes, packed masks,
and palettes. Scalar raster transfers use Java's byte, short, or int
arrays with the format's packed layout or component order.
The predefined models convert between those transfer arrays and ARGB values
and expose the appropriate built-in color-space metadata.
`java.awt.Color` supports predefined colors, sRGB constructors, component
access, transparency, and brighter or darker variants.
Image graphics contexts support rectangular fill and clear operations,
one-pixel lines and rectangle outlines, source-over composition, translation,
independent context copies, and indexed-surface dithering. Rectangle clips
limit drawing and remain in device coordinates when the context is translated.
[Headless AWT comparison](../tests/fixtures/HeadlessEnvironmentProbe.java)
· [BufferedImage comparison](../tests/fixtures/HeadlessImageProbe.java)
· [Writable raster comparison](../tests/fixtures/HeadlessRasterProbe.java)
· [Subimage comparison](../tests/fixtures/HeadlessSubimageProbe.java)
· [Translated raster comparison](../tests/fixtures/HeadlessTranslatedRasterProbe.java)
· [Writable tile comparison](../tests/fixtures/HeadlessWritableTileProbe.java)
· [Color model comparison](../tests/fixtures/HeadlessColorModelProbe.java)
· [Raster data elements comparison](../tests/fixtures/HeadlessRasterDataProbe.java)
· [Color-model pixel comparison](../tests/fixtures/HeadlessColorPixelProbe.java)
· [Color-model transfer comparison](../tests/fixtures/HeadlessColorTransferProbe.java)
· [Color-space comparison](../tests/fixtures/HeadlessColorSpaceProbe.java)
· [AWT color comparison](../tests/fixtures/HeadlessColorProbe.java)
· [Headless graphics comparison](../tests/fixtures/HeadlessGraphicsProbe.java)
· [Graphics clip comparison](../tests/fixtures/HeadlessClipProbe.java)
· [Graphics stroke comparison](../tests/fixtures/HeadlessStrokeProbe.java)

### Fonts and Java2D

`Font.createFont` accepts TrueType, OpenType and Type 1 font streams.
For repeatable rendering, bundle a physical font in the archive and pass
the resource stream to the factory. Logical names currently map to the
DejaVu families in `/usr/share/fonts/truetype/dejavu`. Font discovery on
other platforms, font fallback and transformed glyph rendering are incomplete.

`AffineTransform` keeps six double-precision coefficients in WasmGC.
The Rust runtime composes and inverts matrices. Point and primitive array
operations run in Wasm and handle overlapping source and destination ranges.
`FontRenderContext` copies its transform and preserves the rendering hints.
`Graphics2D.create()` shares immutable transform and hint snapshots until
either context changes them. The device transform applies to shape masks,
glyph outlines and image sampling. The font context uses only the linear
part. Integer translations retain the original pixel loops. The runtime stores
transformed rectangle clips as convex polygons in device space. For other
shapes it reads the application's `PathIterator` once, keeping each contour,
the winding rule and quadratic and cubic controls. A scanline can cover
multiple disjoint spans. Intersections with convex rectangle clips retain
curve segments. Intersections between two arbitrary paths use polygonal
approximations, as does point containment close to a curve.

`getClip()` and `AffineTransform.createTransformedShape` can return an internal
shape with double-precision coordinates. It supports bounds, point containment,
drawing, filling, clipping and iteration with an optional transform and flatness.
`getBounds2D()` uses control points on targets 8, 11 and 17 and curve extrema on
21 and 25. `Rectangle2D.Float` and `Rectangle2D.Double` retain fractional fields.
For axis-aligned fractional rectangle clips, target 8 rounds outwards.
Targets 11 and later select pixels by their centers.
[The path comparison](../tests/fixtures/GraphicsPathProbe.java) checks the
intersection within 0.000001 coordinate units and compares pixels exactly.
The same probe checks integer bounds for 20 rectangular crops of a curved
path. At the identity transform, `getClipBounds()` uses the device path in
double precision. For a nonrectangular clip, `getClip()` makes a snapshot
with float coordinates, as OpenJDK does when cloning into `GeneralPath`.
In the crop from (2,2) to (10,8), both integer enclosures start at x=1
and their widths are 10 and 9 respectively. Arbitrary path intersections
still use flattened segments and can differ near a boundary.
`RenderingHints` validates keys and supports map operations. A weak registry
rejects duplicate live key IDs within a subclass and permits reuse after GC.
[Matrix comparison](../tests/compare-affine.sh)
· [Rendering context comparison](../tests/compare-font-render-context.sh)
· [Hint comparison](../tests/compare-rendering-hints.sh)
· [Hint maps](../tests/compare-rendering-hints-map.sh)
· [Graphics transforms](../tests/compare-graphics-transform.sh)
· [Graphics settings](../tests/compare-graphics-hints.sh)
· [Transformed clipping and strokes](../tests/compare-graphics-clips.sh)

`skrifa` provides font metrics, character mapping and quadratic or cubic
outlines. `harfrust` shapes glyph runs and `unicode-bidi` orders runs in
`TextLayout`. Character offsets are UTF-16 indices. `icu_segmenter` provides
grapheme and line boundaries. The Java 8 layout path preserves the invisible
low-surrogate glyph. The Java 25 path uses the newer invisible glyph code
for join controls. The comparison programs cover [font formats](../tests/compare-font-formats.sh),
[glyph runs](../tests/compare-font-glyphs.sh) and [mixed-direction text](../tests/compare-font-layout.sh).

The CPU rasterizer uses `skia-rs` for text outlines, ovals, arcs, rounded
rectangles and polygon paths.
The image shader supports nearest-neighbor and bilinear scaling, including
negative destination dimensions. Bicubic filtering combines a 4×4 grid of
premultiplied shader samples. Edge coverage, interpolation rounding and
text antialiasing can differ from the JDK. For unscaled copies within the same raster, the
packed ARGB path reads each source pixel in draw order, and RGB, BGR and
three-byte BGR read one row at a time. The byte ABGR and scaled paths use
a snapshot of the source. The runtime passes runs of equal coverage
or color to the image compositor. Existing WasmGC
operations handle rectangular fills, single-pixel lines, clipping, alpha
composition and color conversion. Skia masks are limited to 64 megapixels
per surface. Unhinted text can differ from the JDK's rasterizer at individual
pixels. The [oval sweep](../tests/compare-graphics-ovals.sh) compares
every pixel for integer widths and heights from 1 through 40. When either
dimension exceeds 512, Skia's native oval stroke can differ at the edges.
The [graphics probe](../tests/compare-headless-skia.sh) checks
translated subimage drawing, clipping, alpha, image scaling and reflection,
overlapping copies, polygons, arcs, rounded rectangles and agreement between
text and glyph-vector drawing.

## Headless printing and sound

The runtime reads `JAVAWC_IPP_URI` from the host environment when linking
an application. An unset variable exposes no printers. A configured
`ipp://` or `ipps://` URI selects a single destination. Discovery sends
Get-Printer-Attributes through the WASI HTTP 0.2 host. The same handler
submits IPP Print-Job requests, using HTTP or HTTPS and port 631 by
default. The wire format follows [RFC 8010](https://www.rfc-editor.org/rfc/rfc8010)
and the operations follow [RFC 8011](https://www.rfc-editor.org/rfc/rfc8011).

The supported document formats are a fixed set of byte-array and input-stream
flavors. Printer capabilities can differ. AWT renders each page to PNG
and submits pages separately. The destination must accept PNG. A later
failure can leave earlier pages queued. Job listeners receive submission
events, with completion reported only when the response says the job
has finished. The runtime does not poll queued jobs. Dialogs, remote
printer enumeration and desktop printer drivers are outside this path.

Use `tests/compare-print-values.sh` for document and attribute comparisons.
`tests/compare-ipp-job.sh` and `tests/compare-awt-print.sh` use a local
printer fixture. No physical printer is needed.

The Java Sound reference environment uses OpenJDK 25 with
`-Djava.awt.headless=true` and no audio hardware. The AWT property alone
does not disable Java Sound on a host with mixers. The runtime exposes no
physical playback or recording lines. Software MIDI devices can be
enumerated even when opening an audio line fails. The default receiver
and connected sequencer fail with `MidiUnavailableException`. Use
`MidiSystem.getSequencer(false)` to work with a sequence without an
audio connection. Run
`tests/compare-headless-sound.sh` on a machine with an empty mixer
registry to compare the same JARs on both runtimes. Set
`JAVAWC_JAVA_VERSION` to 8, 11, 17, 21 or 25 to select the class-file
release and javawc target. The reference VM remains OpenJDK 25.
`SoundClip` is tested only for release 25.

The sampled-audio implementation buffers WAV, AU and AIFF files in memory.
Stream adapters convert packed signed and unsigned integer PCM (8, 16,
24, 32 and 64 bits), floating-point PCM (32 and 64 bits) and either byte
order. The general converter uses a single-precision intermediate. It
duplicates mono channels, averages channels for mono output, and truncates
or pads other channel layouts. G.711 A-law and μ-law convert to and from
signed 16-bit PCM. The target queries follow OpenJDK's built-in provider
order, including duplicates and wildcard rates. Application-supplied
conversion providers are still unsupported.

Sample-rate conversion uses OpenJDK's default linear interpolation.
The WasmGC stream keeps 512 source frames and four frames of history
per block. A mark can retain one earlier block. The Rust host mixes
channels before interpolation and writes the result into the caller's
byte array. A resampled stream reports an unspecified frame count and
zero available bytes. Explicit interpolation choices such as cubic and
sinc are unsupported.

MIDI support includes Standard MIDI File parsing and writing. The
disconnected sequencer accepts a sequence or an input stream and supports
loop bounds, tempo changes and explicit tick positioning. Its master clock
is internal and external synchronization is disabled. Its position does
not advance in real time.

The sequencer exposes receivers and transmitters without an audio line.
Applications can connect a transmitter to a receiver, inspect the owning
device and close individual endpoints. The sequencer returns read-only
snapshots of its endpoint lists. A closed synthesizer can allocate a
receiver, but sending to it raises `IllegalStateException`. Recording
incoming events and scheduling delivery to transmitters remain unsupported.

`MidiSystem.getSoundbank` reads SoundFont 2 banks from files, input
streams and URLs. It buffers the whole bank in memory and exposes
metadata, instrument patches, layers and 16-bit PCM samples. The fixture
in `tests/compare-midi-bank.sh` generates its own bank. Other soundbank
formats, 24-bit extensions, synthesis and real-time playback remain
unsupported.

## Inspect a JAR or WAR

```sh
javawc-cli inspect --java-version 25 application.jar
javawc-cli inspect --java-version 17 application.war
javawc-cli inspect --resolve-class-path --java-version 25 application.jar
```

Inspection identifies the archive layout, manifest entry points, application
classes, nested libraries, and their resource files. It reports classfile
versions and applies the selected Java release to multi-release JARs. For
packaged Spring Boot applications, JavaWC searches nested ZIP archives in
`BOOT-INF/lib/` or, for executable WARs, `WEB-INF/lib/` and
`WEB-INF/lib-provided/`. A library may have any filename extension or none.
The packaged launcher needs each nested ZIP stored without compression
in the outer archive. Entries inside that ZIP can still be compressed.
Plain files and deflated libraries remain available as outer archive resources.
The application classes directory must have an explicit ZIP directory entry.
Without it, its files are available only by their full outer archive paths.
The ZIP directory order, including the position of the application classes
directory, determines which class wins when several entries define it.
The launcher uses `classpath.idx` only for exploded deployments.
Ordinary WARs load only files with the lowercase `.jar` suffix directly
inside `WEB-INF/lib/`.

Spring Boot's `JarLauncher` and `WarLauncher` select their respective layouts
even when both directory trees are present. For an ordinary executable JAR,
`WEB-INF/` and `BOOT-INF/` remain resource paths. Their contents do not add
class path roots. A plain `.war` uses the web layout even with `--entry`.
Archives without an explicit main class or WAR extension still use layout
detection. Run `bash tests/compare-runtime.sh --archive-layout` to compare
[resource visibility](../tests/fixtures/ArchiveLayoutProbe.java) with OpenJDK.

JavaWC uses the runtime manifest parser when indexing deployments. Java 8
and 11 look for the exact spelling `META-INF/MANIFEST.MF` first and fall
back to the first case-insensitive match. Java 17, 21 and 25 select the
last matching entry in central-directory order. A final header without
a line terminator is ignored. A bare carriage return terminates a line
from Java 11 onward. Malformed headers and sections in the application
manifest cause compilation to fail.
Run [the manifest comparison](../tests/compare-manifest-selection.sh)
to check the entry point, package attributes and `JarFile.getManifest()`.

For Java 11 and newer targets, executable JARs and Spring Boot launchers
can name an agent in the outer manifest's `Launcher-Agent-Class` attribute.
The system loader resolves the agent on the outer class path. JavaWC calls
the declared public static `agentmain(String, Instrumentation)` or, if that
signature is absent, `agentmain(String)`. It passes an empty option string
before initializing the application entry class. Java 8, module launches
and ordinary servlet WAR deployments ignore the attribute.

The launcher installs the configured system loader before resolving the
agent. An agent sees this loader through the current thread's context and
through static system resource lookups. Boot installs its own context loader
after the agent returns. Changing the system loader property inside the
agent does not replace the installed loader. Set `JAVAWC_TEST_LOADER_AGENT=1`
when running the [plain JAR](../tests/compare-system-loader.sh) or
[Boot](../tests/compare-system-loader-boot.sh) comparison to include the agent.

The instrumentation object tracks transformer registrations and removals
by identity. Registered transformers do not receive class bytes. JavaWC
reports no redefinition, retransformation or native-prefix capabilities.
Class and module eligibility queries do not grant those capabilities.
For a two-argument launcher agent, `getAllLoadedClasses()` returns a fresh
array of class mirrors published in the guest. `getInitiatedClasses(loader)`
includes classes defined by the requested loader and recorded delegations.
Pass `null` to query the bootstrap loader. These queries do not initialize
the classes they return. The registry retains mirrors for the deployment's
lifetime. It cannot reproduce HotSpot's internal class inventory, class
unloading or every implicit resolution performed during JVM verification.
Run [the agent class comparison](../tests/compare-agent-classes.sh) with
a Spring Boot loader JAR to include nested dependencies in JARs and WARs.

The [shallow size comparison](../tests/fixtures/agent-classes/SizeProbe.java)
checks `Instrumentation.getObjectSize` against OpenJDK 11, 17, 21 and 25.
The Java 11 layout starts subclass fields at the next four-byte boundary.
The newer profiles reuse gaps between inherited fields. The runtime estimates
shallow size using a 12-byte instance header,
16-byte array header, four-byte references and eight-byte alignment. Linked
application classes use their declared instance fields and inherited layout.
For runtime definitions, the host follows resolved superclass identities so
different loaders can define the same binary name with different fields.
The host caches the result on the class definition. Estimates for strings,
common exceptions, reference types and selected collections use Java field
layouts, including fields of abstract bases omitted by the Rust implementation.
Array elements use the same widths as `Unsafe.arrayIndexScale`. Estimates for
Rust-backed types, runtime-defined classes and VM-specific layouts can differ
from HotSpot. The estimate excludes memory held by referenced objects.

A custom system loader may implement
`appendToClassPathForInstrumentation(String)`. The agent passes the JAR
path to that instance method, including a private implementation.
[The append comparison](../tests/compare-system-loader-append.sh) uses
`URLClassLoader.addURL` to expose resources and define classes from a
mounted JAR. Class definitions use the existing runtime Wasm compiler.
Closing the loader ends resource discovery and leaves previously defined
classes available.

[The default loader comparison](../tests/compare-agent-search.sh) checks
`appendToSystemClassLoaderSearch` and `appendToBootstrapClassLoaderSearch`
with JARs supplied through `--dir`. Wasmtime can compile a previously
unresolved class from those JARs, initialize it and invoke its methods.
The bootstrap search uses a private path with no parent. Classes defined
there return `null` from `Class.getClassLoader()`. Native output cannot
compile new classes at runtime. Appending a JAR does not replace a class
already resolved from the deployment or retry a failed verification.
The system loader searches the outer archive before appended roots.
[The class identity comparison](../tests/compare-agent-shadow.sh) puts
different implementations of the same binary names in the application
and the appended bootstrap JAR. For unnamed application classes,
`ClassLoader.loadClass`, `Class.forName` and class literals reuse an
existing binding before searching the parent. A first lookup after the
append can therefore select the bootstrap implementation.

When an append operation is reachable, Wasmtime checks the resolved
class before allocating an object, calling its constructor, invoking a
static or virtual method, or reading or writing a field of another
unnamed archive class. The original definition uses the compiled operation.
For a different definition, the runtime resolves the member against that
definition using the caller's constant pool. Both paths evaluate arguments
once. The comparison covers a helper that appends a JAR after the agent
has used some of the application classes.

The comparison also checks `instanceof`, casts, reference array stores,
and class literals for one- and two-dimensional arrays. A reference
array takes its loader from its element class. Looking up an array type
must not load the application's copy of a class already supplied by its
parent.

[The hierarchy comparison](../tests/compare-agent-hierarchy.sh) changes
both the superclass and the interfaces of a class supplied by the bootstrap
loader. Before using a compiled layout, the runtime checks the identities of
its direct supertypes. If one changed, the original loader defines the
dependent class from the linkage data embedded in Wasm, with the archive's
protection domain. This also applies to descendants. Public class resource
lookups still return the generated class stubs.

Verification can bind an interface before the agent appends a JAR.
The comparison distinguishes that case from a default method inherited
through an interface first resolved after the append. It also checks
inherited field and method access, calls to `super`, reference arrays,
and the linkage errors for missing members and a removed interface.

Repeated additions of the same URL do not duplicate resource enumeration.
The platform loader and loaders with a null parent cannot see these system
resources. With no initial bootstrap class path, bootstrap additions do not
publish ordinary resources through the Java class loader API.
Set `JAVAWC_BOOT_TOOLS` to a Spring Boot loader tools JAR to include
executable JAR and WAR comparisons. The tests check that the nested
loader delegates to the system loader and enumerates its own resources
after the outer archive and appended JAR.

[The package comparison](../tests/compare-agent-packages.sh) loads classes
from the deployment and two JARs appended to the default system loader.
All three share that loader's package table. The first definition supplies
the package attributes, including manifest section overrides. A class
from another code source cannot join a sealed package, and a later JAR
cannot seal an existing unsealed package. Both checks apply in either
load order. Duplicate class names in an appended system JAR leave the
original deployment class in place. Conflicts involving bootstrap
additions or nested application classes need further verification.
Modifying named modules remains unsupported.
A failed agent prevents application
startup. JavaWC omits the JVM's native instrumentation diagnostics and
some reflection frames. Run [the launcher agent comparison](../tests/compare-launcher-agent.sh)
with a Spring Boot loader JAR to include executable JAR and WAR layouts.

By default, inspection reads only the supplied archive and its nested
libraries. Use `--resolve-class-path` to follow local manifest dependencies
as compilation does. The report lists units in loader search order. For
each class with multiple candidates, it lists the source units and physical
classfile paths in that order, including any selected multi-release paths.
The report describes archive candidates. The runtime can supply a built-in
implementation or resolve a declaration against a later class body.
Run `bash tests/compare-runtime.sh --inspect-multi-release` with JDK 25
to compare the reported candidates and the class selected at runtime for
all five profiles. The test sets `jdk.util.jar.version` on the reference VM.

[Multi-release launch settings](../tests/compare-jar-view.sh) apply to the
application and its manifest class path. A numeric `jdk.util.jar.version` is
clamped to the range from 8 through the Java target. The target still governs
class file validation and versioned directory rules. The logical resource name
uses the same selection as the class loader. Explicit physical paths under
`META-INF/versions/` remain readable. Java 8 ignores both selection properties.
Version parsing accepts the same decimal digits as `Integer.parseInt`,
including fullwidth digits. In Java 11 and later, `JarFile` uses the startup
values of `jdk.util.jar.version` and `jdk.util.jar.enableMultiRelease`.
Updating either property from application code leaves that selection intact,
including for [JARs opened later by URLClassLoader](../tests/compare-loader-jar-view.sh).

Pass these options when inspecting or compiling the archive, or when running
the archive directly. The compiled command records the supplied JAR settings.
Passing properties when launching an existing Wasm cannot relink its classes.
The [Boot comparison](../tests/compare-boot-versions.sh) accepts `--jar-view`
to cap selection at 17 or `--base-view` to disable standard JAR overlays.
Boot's nested loader still checks for the presence of the manifest attribute
and applies its own version selection when standard overlays are disabled.

The outer JAR launcher trims `Main-Class` and accepts either dots or slashes
between package components. Boot looks up `Start-Class` or `loader.main`
as a binary name. For example, `demo/Main` fails with `ClassNotFoundException`
before application initialization. The manifest resource retains its original bytes.

When the outer archive supplies the matching Boot loader class, the runtime
exposes its class name, modifiers, system loader and code source through
the application loader's class mirror. `Class.forName` resolves the same
mirror. When the packaged classes declare the chain
`LaunchedClassLoader` → `JarUrlClassLoader` → `URLClassLoader`, the WasmGC
type hierarchy includes the intermediate abstract class. Legacy
`LaunchedURLClassLoader` retains its direct `URLClassLoader` parent.
JavaWC handles resource lookup through its linked archive tables. It does
not implement all methods declared by the Boot loader classes. Run the
[launcher name comparison](../tests/compare-boot-entry-names.sh) with
a Spring Boot loader JAR to check these lookups and resource access.

For the Boot 4.2.0 launcher, `JarUrlClassLoader.clearCache()` releases the
runtime's cached references for `nested:` URLs. Existing `JarFile` references
remain usable. A subsequent connection opens a new file and caches it.
`URLClassLoader.getResourceAsStream` tracks the JARs it opens so the loader
can close them. The [loader lifecycle comparison](../tests/compare-boot-loader-close.sh)
checks file identity and resource access before and after both operations
with application classes and a nested library in an executable JAR.

JavaWC starts the selected application class directly. If that class is
absent from the archive class path, the Wasm command raises
`ClassNotFoundException`. If a required application superclass or interface
is missing, class definition fails with `NoClassDefFoundError` and retains
the loader's `ClassNotFoundException` as its cause. For a missing
transitive dependency, the launch trace includes active class definition
frames and any delegation from the Boot loader to the system loader. Malformed class files
and unsupported runtime APIs can still fail compilation.

JavaWC inspects the packaged Spring Boot launcher to select a declared
method. Loaders 2.7.18 and 3.5.0 require `main(String[])`. Loader 4.2.0 also tries `main()` if
the first lookup fails. JavaWC uses this fallback when it cannot identify
the launcher. The selected method must be static.
Private methods are eligible and return values are discarded. Before
initialization, the launcher resolves the erased parameter, return and
exception types of every method declared by `Start-Class`, including
private methods. It skips constructors and inherited declarations. A
missing type raises `NoClassDefFoundError` with the defining loader's
`ClassNotFoundException` as its cause. If no entry method matches, the
Wasm command raises `NoSuchMethodException` before initialization. If it selects an instance method, the command initializes
the class and then raises `NullPointerException` for the null receiver.
Neither failure is wrapped in `InvocationTargetException`.
Run [the entry point comparison](../tests/compare-boot-main.sh) with a loader
JAR to compare these cases against OpenJDK.

When a Boot entry method throws, the uncaught exception handler receives
an `InvocationTargetException` whose target and cause are the original
throwable. A failure while initializing `Start-Class` reaches the handler
without that wrapper. When the packaged launcher classes are available,
JavaWC reads their call sites and line tables to reconstruct the Boot
frames in exception traces. The JDK reflection frames depend on the target
profile and the launch phase. These locations can vary across JDK updates.
The runtime uses the metadata embedded in the Wasm artifact.
Run [`bash tests/compare-boot-failure.sh /path/to/spring-boot-loader.jar`](../tests/compare-boot-failure.sh)
to compare handler output and exit status for JarLauncher, WarLauncher and
PropertiesLauncher with OpenJDK 17, 21 or 25 and Spring Boot Loader 4.2.0.
Run [the trace comparison](../tests/compare-boot-traces.sh) with a 2.7.18,
3.5.0 or 4.2.0 loader JAR to check initialization, failed class lookups,
uncaught exceptions and entry point selection. It moves the original JAR
or WAR away before running the Wasm. Set `JAVAWC_REFERENCE_JAVA` to the
reference Java executable and keep JDK 25's `jar` and `javac` on `PATH`.

JavaWC models parent-first
delegation for the outer archive, including multi-release classes. The
system loader searches that archive first, then local JARs and directories
from its manifest `Class-Path`, following transitive references in order.
These definitions take precedence over application classes and nested
libraries. The system loader cannot resolve classes available only to the
application loader. Classes in the same package under different
defining loaders cannot use package-private members across that boundary.

For `PropertiesLauncher`, compilation and direct execution look for
`loader.properties` under `loader.home` (the working directory by default),
then on the launcher's class path at the root and finally under
`BOOT-INF/classes/`. For each classpath location, the outer JAR comes first,
followed by its manifest `Class-Path` entries, including transitive local JARs
and directories. This search happens before the child loader path is built,
so a parent configuration can select both `loader.path` and `loader.main`.
[Compare parent settings](../tests/compare-boot-parent-config.sh) by passing
the Spring Boot loader JAR as the first argument. Plain inspection
reads only the archive. Use `inspect --resolve-class-path` for local files.
When the outer JAR declares `Multi-Release: true`, classpath configuration
uses the highest applicable version under `META-INF/versions/` for the
selected Java target. This also applies to `BOOT-INF/classes/loader.properties`
and explicit `classpath:` locations. The compiler uses the selected file
when resolving the entry point, dependencies and default arguments.
[Compare versioned settings](../tests/compare-boot-versioned-config.sh) with
the Spring Boot loader JAR as the first argument.
`Loader-Config-Name` changes the base name and `Loader-Config-Location`
can select an explicit file or a `classpath:` resource. The selected file's `loader.main`, `loader.args`
and `loader.path` override `Start-Class`, `Loader-Args` and `Loader-Path`.
Default arguments precede arguments passed after `--`. The runtime expands
property references and nested defaults such as `${region:${fallback:local}}`.
For `${region:local}`, the launcher first looks up the complete key
`region:local`, then `region`, and finally uses `local` as a default.
This order applies to entry points, dependency paths and runtime arguments.
Spring Boot resolves all entries in the selected properties file before
checking `loader.system`. A cycle in an unused property also fails startup.

An explicit `-Dloader.config.location` or `LOADER_CONFIG_LOCATION` can name
a local JAR entry such as `jar:file:///opt/app/config.jar!/prod.properties`.
The launcher decodes the setting before the JAR URL paths. A plain URL reads
the base entry. The `#runtime` fragment or forced multi-release mode selects
a versioned entry subject to the configured ceiling and enablement flag.
The compiler embeds the selected properties, so the configuration archive
can be removed after compilation. Plain `inspect` leaves external files
unopened. An archive manifest cannot select an absolute external JAR.
[Compare external configuration JARs](../tests/compare-boot-jar-config.sh)
with the Spring Boot loader JAR as the first argument.

Before selecting the properties file, JavaWC resolves placeholders in
`loader.home`, `loader.config.name` and `loader.config.location` using
launch properties and explicit environment entries. The launcher shares
the runtime's Java specification and class file versions, VM identity and
separator defaults. For example, `Loader-Config-Name: profile-${java.specification.version}`
selects `profile-21.properties` for Java 21. The Wasm command retains the
target release when expanding arguments at runtime. Run
[`tests/compare-boot-profile.sh`](../tests/compare-boot-profile.sh) with the
Spring Boot loader JAR to compare direct and compiled launches.

Once the home is
known, each launcher attribute in `META-INF/MANIFEST.MF` under that
directory takes precedence over the corresponding attribute in the
executable JAR. For example, the home manifest can select an external
`Start-Class` and `Loader-Path` while inheriting `Loader-Args` from the JAR.
Properties from the selected configuration file take precedence over
both manifests. Plain `inspect` ignores the home manifest.
[Compare home settings](../tests/compare-boot-home.sh) using the Spring Boot
loader JAR as the first argument.

Both `loader.path` and `loader.config.location` accept local `file:` URLs.
For example, `file:loose+classes,file:lib/app%2C%20core.jar` selects the
directory `loose classes` and the JAR `lib/app, core.jar`. Use `%2B` for a
literal plus sign in a URL. Plain filesystem paths keep their original
spelling. [Compare file URLs](../tests/compare-boot-file-paths.sh) by passing
the Spring Boot loader JAR as the script's first argument.

In `loader.path`, `/` selects all nested JARs and ZIPs in central directory
order without scanning the host filesystem. An empty setting, a leading
empty element and `./` also select the archive root. Trailing empty elements
are discarded. A list containing only commas defaults to `lib`. The special
entry `.` searches `loader.home` before the nested archives.

For each relative directory in `loader.path`, JavaWC searches the external
directory under `loader.home` and its JARs and ZIPs, then the corresponding
directory and libraries inside the executable archive. These entries precede
the default Boot path. Overlapping entries contribute each URL once.
Distinct file URLs that reach the same JAR or directory through symbolic
links or interior dot segments retain their positions in resource enumeration.
For a symlink to a JAR, the loader resolves relative manifest dependencies
beside the link. The archive cache shares the JAR bytes across aliases.
[Compare URL aliases](../tests/compare-boot-aliases.sh) with the Spring Boot
loader JAR as the first argument.

For a relative archive name such as `extras/a.jar`, PropertiesLauncher
first looks under `loader.home`. If the file exists, the launcher searches
that archive and its nested libraries. Otherwise the name acts as a prefix
inside the executable JAR and can also select `extras/a.jar.backup.jar`.
A separate `extras/` entry can still select the embedded libraries.
Distinct container URLs such as `store/pack.jar` and `store/./pack.jar`
each contribute their own nested libraries. Repeating a prefix under the
same URL preserves the first occurrence of each member.

A path such as `tools.jar!/lib` selects the `lib/` directory and the JARs
and ZIPs below it in central directory order. Overlapping paths share the
first occurrence of each nested URL. `tools.jar!/` searches nested libraries
before the root of the archive. A relative `tools.jar` searches the root
first. Direct runs can also use `jar:file:/path/to/tools.jar!/lib/`.
Store nested libraries uncompressed so the Boot loader can open them.
The directory view of `tools.jar!/lib/` inherits the manifest of `tools.jar`.
If that archive has no manifest, `JarFile.getManifest()` returns null.
For a library under `lib/`, the same method returns the library's own
manifest, while `isMultiRelease()` reflects `tools.jar`. JavaWC embeds
the directory manifests in Wasm and shares identical bytes across views.
For a multi-release `tools.jar`, both `tools.jar` and `tools.jar!/` open
the root with the JDK runtime version. Directories and nested libraries
expose the base version through `JarFile.getVersion()`.
[Compare nested paths](../tests/compare-boot-nested-paths.sh) using the Spring
Boot loader JAR as the first argument.

External directory searches visit subdirectories depth first, comparing
sibling names in Java UTF-16 order. With `loader.path=plugins,plugins/pack.jar`,
the directory search contributes the URL of `pack.jar` once. Naming that
JAR explicitly also exposes its nested libraries after the directory search.
A later `plugins/pack.jar!/lib` can add loose resources from `lib/` without
repeating those libraries. Boot treats `plugins/pack.jar` and
`plugins/pack.jar!/` as distinct URLs. When both appear, resource
enumeration can return the same member twice.
[Compare directory search order](../tests/compare-boot-directory.sh) using
the Spring Boot loader JAR as the first argument.

During deployment analysis, loaders that resolve the same local JAR share
its bytes and ZIP index. Each loader keeps its own search order and read
position. Stored libraries inside an external JAR use checked slices of the
same bytes. Run `bash tests/measure-boot-index.sh` on Linux with GNU time to
measure peak RSS for `inspect --resolve-class-path` with overlapping paths.

The deployment index also shares ZIP metadata and backing bytes between
identical JARs at different paths. The compiler compares external files and
nested JARs against previously indexed JARs of the same size in 16 KiB
chunks. An exact match reuses the existing bytes without first allocating
a complete second copy. The compiler reads through the end of each nested
member to check its integrity. Each URL retains its own lookup
position and stream cursors. Run `bash tests/measure-archive-copies.sh` on
Linux with GNU time to compare one and six copies of a 16 MiB dependency.
[Compare duplicate JARs and CRC collisions](../tests/compare-archive-copies.sh)
with the Boot loader JAR as the first argument.

For a given Java release, identical JARs also share the parsed manifest,
the selected class path entries and the physical version entries.
Directory views retain their own prefix-relative index. Use
`bash tests/measure-archive-copies.sh --entries` to measure indexing
with many small entries in a single JAR and repeated WAR dependencies.

When different URLs point to byte-identical dependencies, the compiler
builds their virtual JAR once. The Wasm resource section stores one copy of
each block reference table. Within a resource lookup the compiler reuses
the payload range for the same member of these JARs, including virtual
classfiles. Each URL retains its module, access rules and loader position.
Streams have independent cursors. Split deployments process each member
per origin to track module ownership. Run
`bash tests/compare-boot-shared-jar.sh /path/to/spring-boot-loader.jar`
to compare six copies with OpenJDK and check the emitted tables.

Each external JAR's manifest `Class-Path` adds local dependencies immediately
after the referring JAR in the child loader's search order. Paths are relative
to that JAR. The child loader follows transitive references once per URL,
independently of the parent loader. Implicit entries do not increase the
number of URLs returned by `getURLs()`.
[Compare manifest expansion](../tests/compare-boot-manifest.sh) using the
Spring Boot loader JAR as the script's first argument.

The compiled artifact embeds local resources and the selected launch
properties. Keep private files and secrets out of these inputs.
For a direct JAR run, `-D` and `--env` can select the entry class, archive
paths and embedded configuration before compilation. A compiled Wasm
retains those choices. Both run modes resolve `loader.args` at startup.
The runtime checks `-Dloader.args` first, followed by explicit environment
entries named `loader.args`, `loader_args` and `LOADER_ARGS`. It does not
read the host environment implicitly. With `loader.system=true`, resolved
file properties are published to Java system properties before argument
selection and class initialization. Archive-supplied search paths stay under
the launcher home. Direct runs also accept explicitly supplied absolute
paths. External dependencies use virtual `@external/` origins in the Wasm.

```sh
javawc-cli run -Dloader.main=example.Batch app.jar -- input.txt
javawc-cli run --env 'LOADER_ARGS=--region west' app.wasm -- input.txt
```

For `PropertiesLauncher`, compilation retains explicitly supplied
`loader.home`, `loader.config.name`, `loader.config.location`, `loader.path`,
`loader.main`, `loader.args` and `loader.system` system properties. These
provide defaults for runtime property expansion. A runtime `-D` overrides
the corresponding default without changing the linked classes.
`System.setProperties(null)` restores the startup properties and removes
values published later from a file by `loader.system`. Recompile older
artifacts to retain these defaults.
[Compare startup properties](../tests/compare-boot-startup-properties.sh)
with the Spring Boot loader JAR as its first argument.

Run [the PropertiesLauncher comparison](../tests/compare-boot-properties.sh)
with the loader JAR as its first argument.

For executable Spring Boot JARs and WARs, the application loader extends
`URLClassLoader`. Its `getURLs()` lists the classes directory and library
candidates in ZIP order, including files that cannot be opened as libraries.
Child resources use URLs such as
`jar:nested:/deployment/!BOOT-INF/classes/!/choice.txt`. The virtual
`/deployment` path keeps the Wasm independent of the original archive path.
A `JarURLConnection` exposes the entry as `choice.txt` inside that root.

Run [the Boot child loader comparison](../tests/compare-boot-child-loader.sh)
with the Spring Boot loader JAR as its first argument. The application builds
a separate loader for each URL returned by the Boot loader. Search ignores
fragments when identifying duplicate roots. A `jar:nested:…!/` URL selects
entries inside the nested archive. For an embedded library,
`JarURLConnection.getJarFileURL()` returns a `nested:` URL that reads the
virtual JAR itself through `openStream()` or `openConnection()`. Passing this
bare URL as a class search root produces no matches in the tested Boot
4.2.0 layouts. Class entries read through the ZIP stream contain the same
declarations as the corresponding class resources.

Pass `--constructed` after the loader JAR to exercise both public
`LaunchedClassLoader` constructors and an application subclass of
`JarUrlClassLoader`. These loaders search their own URL arrays and delegate
to the supplied parent. With a null parent, two loaders can define separate
classes from the same embedded bytes. Only the launcher's application loader
uses the whole deployment index for local lookup.

Use `--archive-package` to compare package metadata on a loader constructed
with a root `Archive`. With the exploded flag set, the attributes overload
of `definePackage` consults `Archive.getManifest()`. A missing manifest or
an `IOException` leaves the caller's attributes in effect. Other exceptions
propagate before package registration. An explicit manifest takes precedence,
including the manifest of a nested JAR used to load a class. The comparison
uses embedded URLs and an application-supplied `Archive`. It does not test
launching directly from an unpacked deployment on the host.

The default comparison also reconstructs the library URL from its external form
after moving the original deployment. Both a literal space and `%20` locate
the embedded JAR, although the two spellings differ for `sameFile`.
The reconstructed URL preserves the query, fragment and hash code.
Opening a URL with a fragment or a query and fragment raises an I/O
exception in the tested Boot layouts.

An application can use a URL relative to a nested class as the search root
for its own `URLClassLoader` subclass. Retrieving the loader through
`Class.getClassLoader()` preserves access to the embedded library, including
when an override calls `super.findResource()` during `Closeable.close()`.
Run [the nested loader comparison](../tests/compare-boot-loader.sh) with the
Spring Boot loader JAR as its first argument. The test moves the executable
JAR or WAR before running the compiled Wasm.

Pass `--initializer` after the loader JAR to exercise a dynamically loaded
class during static initialization. It reads a resource through the defining
loader, opens the enumerated URL, checks the content length and reads the
bytes through a separate `URLConnection` before loading a sibling class.
The outer classes directory contains a different copy of the same resource.
The test checks that the child sees only the copy in its own library.
For a plain JAR, run `bash tests/compare-runtime.sh --url-loader-initializer`.

Use `--lookup` with the nested loader comparison to exercise
`MethodHandles.Lookup.defineClass` and `defineHiddenClass` in a plain JAR
and both Boot layouts. The same class bytes are stored as a data file.
Each definition reads a package resource during initialization using
both the defining loader and a relative path on its own class. The same
initializer calls `ClassLoader.getSystemResource`, `getSystemResources`
and `getSystemResourceAsStream`. In Boot layouts, the system loader sees
the outer archive's root resource and excludes the copies under the
application classes directory and in the nested library. The platform
loader can find `java/lang/Object.class` and excludes the application data.

To compare both packaged layouts with OpenJDK, build the debug CLI and run
[`bash tests/compare-boot.sh /path/to/spring-boot-loader.jar`](../tests/compare-boot.sh)
with JDK 17, 21 or 25. Set `JAVAWC_REFERENCE_JAVA` to the Java executable
to select the reference VM and target release. The test uses the loader from
`META-INF/loader/spring-boot-loader.jar` in Spring Boot Loader Tools 4.2.0.
It compares direct archive execution and execution of the generated Wasm
with OpenJDK. It checks class selection, context and parent loaders, package directory
enumeration, class path URLs, and duplicate resources read via both
`URL.openStream()` and `JarFile`. It moves
the executable archive and external class path entries away before running
the compiled Wasm to check that it contains the required data. It also
compares a superclass call through `Lookup.findSpecial` with an override
selected by `Lookup.bind` on the same receiver. A guarded handle chooses
between those methods based on whether each loader can see a resource.
A return filter in the selected nested library formats both results.
The application also catches a custom exception thrown by that library
when the system loader cannot find the resource.

The virtual JAR for a Boot classes directory preserves explicit
`META-INF/versions/<release>/` paths and ZIP entry order. These paths are
available through `JarURLConnection` and `JarFile` even when the release is
newer than the target. Within the Boot child class path, a classes directory
uses base entries. Spring Boot Loader 4.2.0 selects versioned entries in a
nested library when its manifest contains the `Multi-Release` attribute,
even when the value is `false`. The ordinary JDK loader requires `true`.

The nested library's `JarFile.getVersion()` reports the base version (8).
`isMultiRelease()` reflects the containing deployment manifest, while
`getManifest()` returns the library's own manifest. Use
`getJarEntry(name).getRealName()` to identify the selected physical entry.
The classes directory exposes the outer manifest without adding an entry
to the directory's ZIP listing. Run
[`bash tests/compare-boot-versions.sh /path/to/spring-boot-loader.jar`](../tests/compare-boot-versions.sh)
to compare both layouts with the packaged launcher. On Linux, append
`--payload` to add 48 MiB to one nested library, report compiler peak RSS
and compare resource checksums through URLs and JarFile. The
`--split-payload` variant also checks the library module digest and the
placement of its ZIP comment. Use `--signed` to compare signed deployments
and check that modifying only a nested library comment fails verification.

On JDK 25, [`bash tests/compare-spring.sh core`](../tests/compare-spring.sh)
compares Spring Core 7.1.0 on OpenJDK and JavaWC. The
[probe](../tests/fixtures/boot/CoreProbe.java) reads the library version,
loads a UTF-8 resource from the application and normalizes a relative path.
The first Wasmtime compilation can take several minutes and use several
GiB of memory. For a smaller method handle test, run
`bash tests/compare-runtime.sh --special-pages` to look up 600 methods
through three classes in one hierarchy. The probe checks the reference kind,
name and declaring class with `revealDirect` and `reflectAs` before invoking
each handle, including a method overridden at both levels. The linker checks access for
each symbolic reference. It shares argument conversion code when the
resolved target and the full handle type, including the receiver, match.

On JDK 25, [`bash tests/compare-spring.sh context`](../tests/compare-spring.sh)
runs the same executable JAR on OpenJDK and through JavaWC and Wasmtime.
The [Spring Context probe](../tests/fixtures/boot/ContextProbe.java) registers
a bean, refreshes the context, looks up the bean by type and closes the
context. Both runs print `hello`. The script uses Spring Framework 7.1.0,
Spring Boot Loader Tools 4.2.0, Commons Logging 1.4.0 and Micrometer 1.18.0
from the local Maven repository.

Run [`bash tests/compare-spring.sh injection`](../tests/compare-spring.sh)
with the same dependencies to compare [annotation-based injection](../tests/fixtures/boot/InjectionProbe.java).
The probe registers a configuration with `proxyBeanMethods = false` and a
component. It selects two String beans by qualifier, uses constructor and
field injection, and verifies singleton identity on the second lookup.

[`bash tests/compare-spring.sh scan`](../tests/compare-spring.sh) runs a
[package scan](../tests/fixtures/boot/ScanProbe.java) on JDK 25 with the same
libraries. Spring discovers two components under `BOOT-INF/classes` and
injects one into the other. The probe also checks that a class without a
component annotation stays outside the application context.

[`bash tests/compare-spring.sh nested-scan`](../tests/compare-spring.sh) places
two components in separate libraries under `BOOT-INF/lib`. Spring injects
both through constructors and reads a package-relative resource from the
second library. The comparison moves the original archive and staging tree
before executing the Wasm module. The optional `--measure-wasm` mode reports
module and function sizes without running Wasmtime.

[Implementation plan](PLAN.md)

## Run an application from a binary archive

```sh
javawc-cli compile app.jar -o app.wasm
javawc-cli run app.wasm -- first "two words"
javawc-cli run app.jar -- first "two words"
```

The binary command compiler uses `Main-Class` for an ordinary JAR and
`Start-Class` for a Spring Boot executable JAR or WAR. The result is a core Wasm command
that `javawc-cli` runs with embedded Wasmtime. Use `--java-version` on the
archive input to select Java 8, 11, 17, 21, or 25.

[Custom system class loaders](../tests/compare-system-loader.sh) are selected
by `-Djava.system.class.loader=CLASS` on the archive input. The compiler
links the public constructor taking a `ClassLoader`. At startup the
constructor receives the original application loader. The new loader
becomes the main thread's context loader for a plain JAR. The launcher
resolves the main class through it before initialization. The resolved
class must match the linked definition. Selecting a different main class
definition at run time is unsupported. Invalid loader classes and missing
constructors are diagnosed at conversion time.

For [Spring Boot executable JARs and WARs](../tests/compare-system-loader-boot.sh),
the custom system loader must be visible on the outer launcher class path.
The Boot child keeps the launcher's defining loader as its parent and
remains the main thread's context loader. Static system resource lookups
use the custom loader.

[Launcher properties](../tests/compare-launcher-properties.sh) use the
artifact path passed to `javawc-cli run` for `java.class.path`. When running
a compiled command this is the Wasm path. `sun.java.command` appends each
original argument preceded by a space, before Spring Boot adds defaults.
`sun.java.launcher` is `SUN_STANDARD`. These startup values take precedence
over matching `-D` options and are restored by `System.setProperties(null)`.

Java 8 through 21 normally require `public static void main(String[])`.
With `--java-version 21 --enable-preview`, the launcher also accepts
non-private instance and no-argument entry points. It searches the initial
class before its superclasses and prefers static methods within that class,
then methods taking `String[]`. Only instance methods are inherited in this
preview mode. Java 25 prefers a `String[]` parameter across the hierarchy
and can also launch an inherited interface default method. Instance entry
points require a non-private zero-argument constructor on the initial class.

For inherited entry points, the launcher validates the selected declaration
and resolves the call on the initial class. Invalid inherited methods can
therefore produce diagnostics naming the declaring superclass or interface.
On Java 25, replacing an interface after compilation can introduce competing
defaults or make an inherited default abstract. The launcher constructs the
receiver before dispatching `IncompatibleClassChangeError` or
`AbstractMethodError` to the uncaught exception handler.
Run `bash tests/compare-inherited-main.sh` to compare initialization order,
dispatch, standard error and exit status. Use `--enable-preview` with the
Java 21 reference VM to check its preview rules.

For JAR input, the CLI checks the outer manifest before compiling or
running the archive, except for explicit [display entries](#browser-display). A missing manifest or an absent or blank `Main-Class`
causes an error before the CLI creates or replaces the Wasm output. This
also applies to `--entry` and Spring Boot JARs with only `Start-Class`.
Inspection, nested libraries and WARs do not require this attribute.
Run `bash tests/compare-main-manifest.sh` to check rejection and valid
launches with whitespace around the class name.

For ordinary JARs containing compiled classes, a missing class named by
`Main-Class`, a missing superclass or interface, or an invalid
entry point produces a Wasm command that reports the launch failure on
stderr and exits with status 1. These diagnostics use the English messages
of the selected OpenJDK profile. A malformed classfile or unsupported
runtime API can still fail compilation.

Replacing a dependency after compilation can invalidate a class hierarchy.
The runtime reports circular inheritance, a class used as an interface,
an interface used as a superclass, inheritance from a final class, and
overrides of final instance methods when the affected type is resolved.
The override check runs before class initialization, even for unused methods.
It accounts for the descriptor, visibility, package and defining loader.
Java 17 and later also check the permitted subclasses of sealed classes
and interfaces. Run
`bash tests/compare-hierarchy-change.sh` to compare caught linkage errors
and launcher failures with OpenJDK.

A class can also lose access to a superclass or superinterface after
compilation. On the class path and module path, resolving that class raises
`IllegalAccessError` before initialization. The diagnostic identifies the
inaccessible type and, for module export failures, the package and modules
involved. `--add-exports` can grant access to a public type in an unexported
package. Run `bash tests/compare-supertype-access.sh` to check both permitted
and denied access, including failures during startup.

When a replacement JAR removes a field, method or constructor, the caller
can catch `NoSuchFieldError` or `NoSuchMethodError` at the instruction that
uses it. Changing a member between static and instance access can raise
`IncompatibleClassChangeError` even if the receiver is null. The Java 8
profile also allows a static call to resolve when the owner changes from
a class to an interface or vice versa. Run
`bash tests/compare-member-resolution.sh` to compare the results with
OpenJDK. The test moves the manifest's `Class-Path` dependency away before
running the compiled Wasm command.

If a dependency restricts a field, method or constructor after the caller
was compiled, the access can raise `IllegalAccessError` at the bytecode
instruction. The diagnostic includes the declaring class and member.
For final fields declared by an archive class, only the declaring class
can write them. Classfile version 53 and later also restrict writes to
the corresponding instance or static initializer. The classfile version
controls this rule even when running older bytecode on Java 25.
Run `bash tests/compare-member-access.sh` to compare member access and
field updates with OpenJDK on the class path and module path.

Run `bash tests/compare-class-format.sh` to compare malformed dependencies
with OpenJDK. The probe covers bad magic, truncated headers and bodies,
trailing bytes, a zero constant pool count, an unknown tag, a missing
reserved slot and malformed modified UTF-8. The loader also checks
constant tags against the classfile version, follows references in unused
pool entries, and validates method handle kinds and target types.
The loader checks the number of bootstrap methods, the length of their
argument lists and the exact size of the `BootstrapMethods` attribute.
Duplicate `BootstrapMethods` attributes cause a `ClassFormatError` when
the class is defined. The same applies to duplicate `StackMapTable`
attributes from classfile version 50 onward. Earlier classfiles ignore
that attribute. The probe also launches a malformed main class from a
compiled Wasm file after removing the original JAR.
Before namespace remapping, it checks class names, array ranks and
`NameAndType` signatures, including mismatches between field and method
descriptors at dynamic constants and call sites. A constructor handle
must name `<init>`. Errors in these symbols use the name requested by
the loader, or `<Unknown>` for an unnamed definition.
The probe checks array supertypes, repeated interface names across
different pool slots, and interfaces whose superclass is not Object.
It also exercises invalid lengths, indices and duplicate attributes for
`SourceFile`, `InnerClasses`, `EnclosingMethod`, `NestHost`, `NestMembers`,
`Record` and `PermittedSubclasses`. It covers conflicting nest attributes
in either order and invalid record component names and descriptors.
The loader checks static `ConstantValue` pool indices and types even for
mutable fields. It ignores instance constants at run time and preserves
them for compiler classpath queries. The probe checks valid byte and
string initializers, declared exception indices, parameter table sizes,
and malformed `Signature` attributes. Java 8 accepts repeated signatures
on classes, fields and methods. Generic signature parsing remains lazy.

The loader checks the declared length of each `Code` attribute against
the bytes consumed by its instructions, exception handlers and nested
attributes. It also checks for repeated visible and invisible annotation
attributes on classes, fields, methods and record components. Java 8
accepts repeated declaration annotations, parameter annotations and
`AnnotationDefault`. Later supported releases reject those duplicates.
Duplicate type annotation attributes on declarations raise
`ClassFormatError` on all supported releases. A single attribute can
contain multiple annotations.
The same probe exercises class flags, hierarchy indices and the bootstrap
method table used by dynamic constants and call sites. It checks member
names, modifiers, descriptors, duplicate declarations, parameter slot
limits and the presence of method bodies. Code checks include the 65,535-byte
limit, exception table ranges, handler offsets and catch type indices.
The loader also checks line number and local variable tables, including
two-slot local variables and generic type metadata. These errors surface as
`ClassFormatError` when the application resolves the dependency or calls
`ClassLoader.defineClass`. When these defects prevent a valid virtual
declaration, the resource exposes at most the first eight header bytes.
Defining that shortened resource can therefore report truncation even
when loading the original class reports a more specific error.

Pass a Spring Boot Loader 4.2.0 JAR path to `tests/compare-class-format.sh`
to run the same cases from a nested library under both `BOOT-INF/lib` and
`WEB-INF/lib`. The script moves the executable archive away before running
the compiled module.

Classfiles before version 51 give `<clinit>` implicit static access. For
version 51 and later the Java 11 through 25 targets require a static
`()V` initializer. The Java 8 target can accept other declarations
without running them. Run `bash tests/compare-legacy-initializers.sh` to
compare the resulting static field values.

A dependency compiled for a newer Java release can coexist with a
compatible entry point. Resolving that dependency raises a catchable
`UnsupportedClassVersionError`. If a declaration examined during main
lookup references the incompatible class, launch can fail before the
application starts. An unsupported entry class itself still produces a
compiler diagnostic. Archive resolution and `ClassLoader.defineClass`
share the target release's major, minor and preview checks.

Run `bash tests/compare-class-versions.sh` to check mixed versions.
Pass `--enable-preview` to test preview class definitions or supply a
Spring Boot Loader 4.2.0 JAR path to test the newer dependency in a nested
library in executable JAR and WAR layouts.

If an archive entry declares a different class name than its path implies,
the runtime raises `NoClassDefFoundError` when the class is resolved. The
error has no `ClassNotFoundException` cause. Application code can catch it,
including when a superclass has the mismatched name. Run
`bash tests/compare-wrong-name.sh` to compare bytecode references, reflective
loading, explicit class definition and startup diagnostics with OpenJDK.

The launcher also resolves application types in the method declarations
examined during main lookup. Missing parameter types, return types and
declared exceptions can prevent startup even when the method is never
called. Generic type arguments and field declarations do not trigger this
check. Run `bash tests/compare-runtime.sh --launch-signatures` to compare
these cases. Java 8 stops after finding a public main method in the
superclass chain. Later releases also resolve methods on interfaces of
the subclass, so a missing type there can prevent startup. For Java 8,
javawc reports the JNI error, the missing definition and its underlying
`ClassNotFoundException`. The trace includes the active class definitions
and recursive superclass and interface lookups. The Java 8 launcher frame
locations match OpenJDK 8u402 and may vary across updates.

A Java 8 classfile can still depend on a platform type introduced later.
JavaWC checks known runtime declarations against the requested release.
Missing types in a public method signature can prevent launch before class
initialization. Missing types resolved at an instruction or through member
reflection can raise a catchable `NoClassDefFoundError`. If a known method
is unavailable on the requested release and no inherited implementation
resolves the call, execution raises `NoSuchMethodError`. An API with no
runtime declaration can still fail compilation.
Run [the release comparison](../tests/compare-release-types.sh) with JDK 25
on `PATH` and `JAVAWC_REFERENCE_JAVA` pointing at the target VM.
Use `--http` to check only HTTP class visibility. Java 8 retains
`java.net.Authenticator` and `java.net.HttpCookie`. The HTTP client API
and its implementation classes become available with Java 11.

If a signature refers to a class that fails during definition, the launcher
and reflective member lookup preserve the original linkage error. For
example, replacing a superclass with an interface can prevent launch
before the entry class initializes. These errors have no missing-class
cause. Run `bash tests/compare-signature-definitions.sh` to compare this
case, circular inheritance and mismatched class names. Pass the path to
a Spring Boot Loader 4.2.0 JAR as the first argument to include executable
Boot JAR and WAR launchers.

Run `bash tests/compare-runtime.sh --launch-selection` to compare launcher
rules with the reference VM. Use `--compact-launch` with JDK 21 or 25 to
compare both direct JAR execution and a separately compiled Wasm command.
Set `JAVAWC_REFERENCE_JAVA` to the JDK's `bin/java` path. The compact test
uses the adjacent `javac` unless `JAVAWC_REFERENCE_JAVAC` is set.
Run `bash tests/compare-runtime.sh --uncaught-launch` to compare stdout,
stderr and exit status for initialization failures, exceptions escaping
`main`, worker failures and exceptions thrown by handlers.

For an ordinary JAR or a Spring Boot executable JAR or WAR, `compile` and
`run` follow local archive and directory references in the outer manifest's
`Class-Path`, including references in dependency manifests. Directory entries end with a slash. The compiler embeds regular
files and directory listings, including empty directories and the class path
root. The scanner follows symbolic links to files and directories inside
the same class path root. Each alias keeps its own resource path. Directory
listings include link names, but the scanner skips broken targets, targets
outside the root and links back to an ancestor. Spring Boot uses the same
rules for directories in `loader.path`.
Run `bash tests/compare-runtime.sh --manifest-directory-links` to check
[linked classes and resources](../tests/fixtures/ManifestDirectoryLinksProbe.java)
after removing the original directory.

For directory dependencies, class loader lookups resolve `.`, `..` and
repeated separators within the embedded class path root. A lookup for
`settings//shared.txt` also finds a JAR entry spelled exactly that way.
Enumeration preserves class path order across both kinds of matches.
An ordinary JAR entry named `settings/shared.txt` alone does not match
that request.

`ClassLoader.getResources("")` enumerates the directory roots. Opening a
directory with or without a trailing slash lists its immediate children,
one name per line. When a stream opens, the runtime sorts those names
using the target release's collation data and the current default locale.
Changing the locale affects subsequent opens, including a second open on
the same URL. Existing streams retain their original UTF-8 listing.
The compiler stores identical lists of child names once per Wasm artifact.
Run `bash tests/compare-runtime.sh --manifest-directory` to compare
[directory lookup and ordering](../tests/fixtures/ManifestDirectoryResourcesProbe.java)
after moving the original directories and dependency JAR out of the class
path. The test includes a cycle and repeated manifest entries.

When launching through a symbolic link, the application JAR's real path
determines the base URL for its manifest. A dependency reached through a
symbolic link resolves its own manifest relative to that link.
Run `bash tests/compare-runtime.sh --manifest-symlinks` to compare both
cases, including a cycle back to the application.

Local manifest dependencies include the URL query in the file name, as
in OpenJDK's Unix file loader. For example, `lib.jar?rev=2` looks for a
file with that literal name. Percent escapes are decoded and `+` stays
literal. The comparison in `tests/compare-runtime.sh --manifest-queries`
covers transitive dependencies and resource order.

Class path URL deduplication ignores fragments. When the first reference
to a JAR contains a fragment, Java 8 and 11 skip that JAR. Java 17, 21
and 25 can load its classes, but opening its resources through
`URL.openStream()` raises `MalformedURLException` and
`ClassLoader.getResourceAsStream()` returns null. Run
`bash tests/compare-runtime.sh --manifest-fragments` to compare these
lookups with an ordinary JAR and a directory in the same manifest.

Classes and resources follow the application class loader's search order.
The selected Java release also applies to multi-release dependencies.
[JAR manifest](https://docs.oracle.com/en/java/javase/25/docs/specs/jar/jar.html#main-attributes)
· [Java startup rules](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.1.4)
· [Manifest class path comparison](../tests/fixtures/ManifestClassPathProbe.java)
· [Manifest directory comparison](../tests/fixtures/ManifestDirectoryClassPathProbe.java)

On Linux, the embedded Wasmtime runtime caches native code for `run` and
`serve` in `$XDG_CACHE_HOME/javawc/aot` or `~/.cache/javawc/aot`, with a
per-user temporary directory as a fallback. If the default directory is
read-only, JavaWC still looks there for existing artifacts and stores new
ones in `$TMPDIR/javawc-aot-<uid>` (normally under `/tmp`). An explicit
`JAVAWC_AOT_CACHE_DIR` restricts cache access to that directory.
The cache also covers additional Wasm modules generated at runtime for
class loading, reflection and dynamic proxies. Each distinct Wasm image
can add a file. JavaWC generates the Wasm again to compute the lookup key
and links the native module to the current class loader on each load.
The cache key covers the Wasm bytes and Wasmtime's compilation settings.
Subsequent processes map the same
`.cwasm` file and can share its executable pages. The application heap and
other mutable state remain per process. Running an archive directly still
converts the archive to Wasm before looking up the native code.
Keep the cache directory private and outside guest mounts.
Use `run --no-aot-cache` or `serve --no-aot-cache` to disable
the cache for that launch. Run [`bash tests/compare-aot-cache.sh`](../tests/compare-aot-cache.sh)
to check reuse across direct JAR and precompiled Wasm launches on Linux.
Run `bash tests/compare-object-runtime-proxy.sh --check-aot-cache` to
compare proxy serialization with OpenJDK and check cross-process reuse
for both interface orders.

Non-array reference types in descriptors retain their nominal identity when
the corresponding optional class is absent. When a compiled class's verified
use needs such a dependency, initialization can raise the Java linkage error
while load-only lookup remains available. A missing superclass can also surface
at launch or when an instruction first resolves a dependent class.
[Optional descriptor comparison](../tests/fixtures/OptionalReferenceLinkageProbe.java)
· [Optional verification comparison](../tests/fixtures/OptionalVerificationProbe.java)

Linking a class defined at run time resolves its typed exception handlers
through its defining class loader. Missing handler classes raise
`NoClassDefFoundError` with the loader's `ClassNotFoundException` as the
cause. Handler classes must extend `Throwable`, and verification does not
initialize them. [Handler verification comparison](../tests/fixtures/handler-verification/build.sh)

For classfiles at version 51 or later, the linker checks stack map frames,
operand kinds, reference and array assignability, and uninitialized objects
before method use. References that require a hierarchy check are resolved
through the defining loader without initializing the referenced classes.
Classes that fail verification can still be loaded without linking.
Reflective member lookup and class initialization then throw `VerifyError`.
[Bytecode verification comparison](../tests/fixtures/bytecode-verification/build.sh)

Classfiles up to version 50 can use `jsr`, `jsr_w`, and `ret` for shared
`finally` code. The compiler tracks return addresses and local values for
each call site and emits ordinary Wasm branches for nested calls, returns,
and exception handlers. Version 50 methods without stack map frames also
use frame inference. [Legacy subroutine comparison](../tests/fixtures/legacy-subroutines/build.sh)

The CLI transfers Java character arrays between WasmGC and Rust in bulk.
The bundled Wasmtime checks the element type and range and preserves raw
UTF-16 code units, including unpaired surrogates. Run
`bash tests/measure-utf16-transfer.sh` to compare results with OpenJDK 25
and measure five operations that use the shared conversion routines.
An optional path to an older CLI runs the same Wasm on both runtimes.

### Strings and streams

Application arguments and string literals retain their UTF-16 code units.
The binary path implements `String.length`, `isEmpty`, `charAt`, `equals`,
`hashCode`, and `toString`, plus `System.exit`, `System.out`, and `System.err`.
It supports empty, copy, and UTF-16 character array `String` constructors.
The ranged character, code point and legacy high-byte constructors follow
the selected Java release's bounds checks. Java 8 checks negative arguments
before reading the array length and checks the count first for high bytes.
For [`String.startsWith(prefix, offset)`](../tests/fixtures/StringOffsetProbe.java),
Java 8 reads the prefix before checking the offset. Later profiles return
`false` for a negative offset even when the prefix is null.
The standard streams support `print` and `println` for strings, character
arrays, characters, booleans, `int`, and `long`, along with `println()`.
`System.in` uses a `BufferedInputStream` backed by WASI standard input in the
CLI. `System.setIn` replaces the Java stream. Buffered input supports mark,
reset, and bulk reads. The standard input availability estimate counts bytes
already buffered. Servlet deployments without a standard input see EOF.

[Standard file descriptors](../tests/compare-standard-descriptors.sh) share
the guest's command streams with file streams and their NIO channel views.
`FileDescriptor.in` reads from the same WASI input as the original `System.in`.
The original output descriptors write raw bytes to CLI stdout and stderr.
Closing a descriptor only affects the guest. Standard streams are non-seekable,
including when the host redirects them to a regular file. The raw input
descriptor reports zero available bytes and reads on demand.

`DataInputStream` reads big-endian primitive values, bulk byte ranges, and
modified UTF-8 through the underlying Java stream. `PushbackInputStream`
preserves bytes returned with `unread` and supports the lookahead used by
`DataInputStream.readLine()`.
[Data input comparison](../tests/fixtures/DataInputStreamProbe.java)
· [Pushback comparison](../tests/fixtures/PushbackInputStreamProbe.java)

Run `bash tests/compare-buffered-transfer.sh` for direct bulk reads, marked
buffers, subclasses and failed writes. On Java 21 and 25 an unmarked
`BufferedInputStream` can drain its buffered prefix and delegate the rest
of `transferTo` to the underlying stream.

[I/O exceptions](../tests/fixtures/IoExceptionProbe.java) keep mutable
`InvalidClassException.classname`, `WriteAbortedException.detail` and
`InterruptedIOException.bytesTransferred` fields in WasmGC. Message and cause
lookups reflect changes to those fields. On Java 21 and 25, the
[cause constructors](../tests/fixtures/IoExceptionCauseProbe.java) for
`InvalidClassException` and `InvalidObjectException` prevent later calls
to `initCause`, including when the supplied cause is null.

Subclasses of `BufferedInputStream` and `CharArrayReader` access the same
WasmGC array, position, count and mark fields used by the runtime. Replacing
the array affects subsequent reads. If a shortened array makes a read
out of bounds, the single-element read advances the position before
throwing, while a failed range copy preserves it.
[Protected field comparison](../tests/fixtures/InputFieldsProbe.java)

`SequenceInputStream` reads a pair or enumeration of streams in order and
closes exhausted streams. It preserves partial reads and close failures.
Java 9 and later also support `transferTo`.
[Sequence input comparison](../tests/fixtures/SequenceInputStreamProbe.java)

`DataOutputStream` writes Java binary values and modified UTF-8 through the
underlying output stream and tracks the number of bytes written.
[Data output comparison](../tests/fixtures/DataOutputStreamProbe.java)

`ObjectInputStream` reads stream headers, block data, ordinary
`Serializable` objects, primitive and reference arrays, long strings,
enum constants, and class mirrors. It restores fields across the class
hierarchy, preserves sharing and cycles, and runs the first non-serializable
superclass constructor. Application-defined serialization hooks are in
progress.
Per-stream `ObjectInputFilter` callbacks check class descriptors, array
lengths, back-references, and `readResolve` replacements. Guests can set a
global filter and use pattern rules to limit array sizes, references, depth
and bytes read. On first use of `ObjectInputFilter.Config`, the launch value
of `jdk.serialFilter` takes precedence over the security property, including
when the launch value is empty. On Java 11 and 17 an invalid pattern leaves
the global filter unset. Java 21 and 25 retain the diagnostic and throw
`IllegalStateException` on global filter access, registration and input
stream construction. Independent calls to `createFilter` remain available.
Java 17 and later support predicate filters and composition.
`merge` stops at the first rejection. `rejectUndecidedClass` checks the
underlying component type of reference arrays while preserving the original
stream metrics. A filter factory registered via `Config.setSerialFilterFactory`
selects the initial filter and handles subsequent per-stream requests.
Registration closes when the first input stream starts construction, even
if reading the header fails. To choose a factory at launch, pass
`-Djdk.serialFilterFactory=com.example.FilterFactory` to `javawc-cli run`.
The startup value takes precedence over the security property of the same
name. Changes through `System.setProperty` do not affect the startup value.
The system class loader resolves the factory when the filter configuration
is first used. The class must implement `BinaryOperator<ObjectInputFilter>`
and have a public no-argument constructor. On Java 17, an invalid factory
causes `ExceptionInInitializerError` on first use of `Config` and
`NoClassDefFoundError` on later access. On Java 21 and 25 the static
filter remains accessible. Factory access and stream creation report the
stored error as `IllegalStateException`. These checks
do not provide full JDK filtering for untrusted streams.
[Filter comparison](../tests/fixtures/ObjectInputFilterProbe.java)
· [Global filter settings](../tests/compare-serial-filter-settings.sh)
· [Composition](../tests/fixtures/ComposedFilterProbe.java)
· [Factory callbacks](../tests/fixtures/SerialFactoryProbe.java)
· [Factory registration](../tests/fixtures/SerialFactoryLockProbe.java)
· [Startup factory selection](../tests/compare-serial-factory.sh)
· [Object serialization input](https://docs.oracle.com/en/java/javase/25/docs/specs/serialization/input.html)

`ObjectOutputStream` writes primitive blocks, strings, and ordinary linked
`Serializable` objects. It writes fields in superclass order and uses stream
handles to preserve object identity and cycles across writes. It also supports
unshared writes and explicit handle resets.
[Object serialization output](https://docs.oracle.com/en/java/javase/25/docs/specs/serialization/output.html)

[The Externalizable comparison](../tests/compare-externalizable.sh)
checks both stream protocols byte for byte and reads the resulting data
in both directions. Deserialization calls the public no-argument constructor
and registers the object before `readExternal` so it can refer to itself.
The test also checks replacement handles after `readResolve` and the
exception chain when a constructor fails. Protocol 2 skips unread blocks
and embedded objects. Protocol 1 requires
the application to consume the entire payload. The `--kinds` option
checks records and enums, which use their own serialization rules even
when they implement `Externalizable`.

Stream subclasses can enable `replaceObject` and `resolveObject` using
`enableReplaceObject` and `enableResolveObject`. The stream hooks see the
results of class-specific `writeReplace` and `readResolve` hooks.
[The substitution comparison](../tests/compare-object-substitution.sh)
checks both directions against OpenJDK and compares the serialized bytes.

Stream subclasses can override `writeClassDescriptor` and `readClassDescriptor`
to extend the standard descriptor or replace it with an application identifier.
Protocol 1 bypasses the writer hook. Proxy descriptors use their own format.
The reader reserves the descriptor handle before calling the override and
passes its return value to `resolveClass`. A `ClassNotFoundException` thrown
by the override becomes the cause of an `InvalidClassException`.
[Descriptor hook comparison](../tests/compare-object-descriptor-hooks.sh)

[The class annotation comparison](../tests/compare-object-annotations.sh)
writes streams with `ObjectOutputStream.annotateClass` in OpenJDK and javawc,
compares their bytes and reads each stream with the other runtime.
An `ObjectInputStream.resolveClass` override can inspect the unbound
descriptor and read annotation data. The reader skips remaining blocks
and preserves references to objects written inside annotations.

`ObjectStreamClass.NO_FIELDS` is a shared empty `ObjectStreamField[]`.
A class can use it for `serialPersistentFields` to omit its instance fields.
Each call to `getFields()` returns a new array even when empty.
[Empty field comparison](../tests/fixtures/EmptyStreamFieldsProbe.java)

[The package relocation test](../tests/compare-object-relocation.sh)
uses a reader JAR without the original class. An override can return a
linked class in another package when the name after the last dot matches.
The stream descriptor retains the original name while `forClass()` returns
the resolved class.

Object streams use `TC_PROXYCLASSDESC` for generated proxy classes and
preserve the declared interface order. The stream writes the invocation
handler as `java.lang.reflect.Proxy.h`. The reader allocates the proxy
before reading the handler so references back to the proxy retain their
identity. Stream subclasses can override `annotateProxyClass` and
`resolveProxyClass`. The [proxy stream comparison](../tests/compare-object-proxy-read.sh)
checks custom annotations, class tokens, repeated references, and rejection
of invalid proxy classes and incompatible replacement handlers.
The [runtime proxy comparison](../tests/compare-object-runtime-proxy.sh)
varies the order of two interfaces at run time and checks which interface
declares the method received by the handler.

### ZIP and JAR processing

`ZipInputStream` reads stored and deflated entries from an application
stream, including signed and unsigned data descriptors. Deflate decoding is
incremental, and the runtime validates entry sizes and CRCs at the entry
boundary. ZIP64 local sizes and Java 25's explicit ZIP64 data descriptors
are supported.
[ZipInputStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/zip/ZipInputStream.html)

ZIP streams reject malformed names and text that cannot be encoded in the
selected charset. Java 25 wraps an invalid input name in `ZipException` with
an `IllegalArgumentException` cause. Earlier supported releases throw
`IllegalArgumentException` directly. `ZipOutputStream` reads the final entry
comments when writing the central directory in `finish()`. Run
`bash tests/compare-zip-stream-charset.sh` to compare these cases with OpenJDK.

`ZipFile` accepts a `Charset` with a path, a file, or a file and open mode.
It uses that charset for the archive comment and for entry names and comments
unless the entry carries the UTF-8 flag. Java 8 and 11 encode `getEntry`
queries in the requested charset before searching the raw names. Java 17,
21 and 25 search decoded names. Run `bash tests/compare-zip-charset.sh`
to compare mixed UTF-8, ISO-8859-1 and Shift_JIS archives with OpenJDK.

`ZipFile.stream()` and `JarFile.stream()` traverse physical entries in central
directory order. On Java 11 and later targets, `JarFile.versionedStream()`
resolves each distinct logical name against the configured multi-release
version. Entry metadata is loaded during traversal. Closing the stream leaves
the archive open. Run `bash tests/compare-archive-streams.sh` to compare the
physical and logical views with OpenJDK.

[Duplicate entry names](../tests/compare-duplicate-jar.sh) remain distinct
in `size()`, `entries()` and `stream()`. Name lookup selects the last record.
Opening the most recently returned entry reads its own bytes. After a
different name has been returned, opening an earlier entry looks it up
again by name. The runtime builds a physical record index only for archives
with duplicate names. The comparison covers files and embedded JARs accessed
through `JarURLConnection`.

For [Spring Boot nested libraries](../tests/compare-resource-order.sh),
the compiler also models the hash ordering used by Spring Boot Loader 4.2.0
when the ZIP contains duplicate names. The first matching name in that
order selects both the class implementation and the resource bytes.
The nested `JarFile` returned by `JarURLConnection` uses that same selection
for `getJarEntry` and reports the selected member's compression method.
`entries()` still enumerates all physical records in central directory order.
A saved nested `JarEntry` opens its own physical record on the same
`JarFile` even after enumeration advances. A copy created with
`new JarEntry(item)` performs a fresh name lookup.
Name selection depends on the entire central directory, including unrelated
entries. It does not change delegation between libraries. The comparison
checks both ordinary and executable JARs, directory aliases, compressed
entries, resource enumeration and execution after removing the input archives.

[Duplicate class entries](../tests/compare-duplicate-class.sh) retain their
individual declarations when the compiler builds the embedded JAR. Ordinary
class loading selects the last occurrence within that JAR. A custom loader
can define an earlier occurrence from the enumerated entry and invoke its
own implementation. The comparison covers the application JAR and a
manifest class path dependency. The compiler reads duplicate records from
the seekable input. It opens only shadowed
class bodies during the extra binding pass. [Measure peak memory](../tests/measure-duplicate-class.sh)
with and without a 64 MiB launcher prefix. Run the same script with
`--payload` to measure root JARs containing 64 MiB of repeated resources
with and without duplicate class names.

Run `bash tests/compare-duplicate-class.sh --signed` to compare a signed
dependency containing two identical copies of a class. The test also checks
that compilation rejects a modified earlier copy when binding both classes,
even if the selected copy still matches the signed digest.

`JarFile` verifies PKCS#7 signature blocks and SHA-2 manifest and entry
digests. Reading an entry through verification exposes its signer certificates
and certification paths after the entire entry has been read. The runtime
supports manifest section digests when the manifest also lists unsigned entries,
and SHA-3 according to the target Java release. Signatures disabled by the
default algorithm policy are treated as unsigned.
[JAR signature validation](https://docs.oracle.com/en/java/javase/25/docs/specs/jar/jar.html#signature-validation)

`JarInputStream` parses the manifest as it reads and exposes its attributes on
`JarEntry`. With verification enabled, it checks the same PKCS#7 and SHA-2
signatures and exposes signer information after the entry is consumed. Advancing
to the next entry also verifies any unread bytes of the previous entry.
[JAR stream implementation](../src/wasm/bytecode/zip_reader/jar_input.rs)

`Adler32`, `CRC32` and `CRC32C` accept individual bytes, array ranges and
`ByteBuffer` inputs. CRC32C is available on Java 11 and later targets.
`CheckedInputStream` includes skipped bytes in the checksum.
`CheckedOutputStream` updates its checksum after the underlying write succeeds.
Run `bash tests/compare-runtime.sh --checksums` to compare against OpenJDK,
including custom checksum implementations and sliced, read-only and direct buffers.

`ZipEntry` supports modification, access and creation times through
`FileTime`. The Unix timestamp extension stores seconds and keeps only the
modification time in the central directory. For times beyond the signed
32-bit Unix range, Java 11 and later targets write NTFS timestamps with
microsecond precision. Java 8 uses unsigned Unix seconds.
Run `bash tests/compare-zip-times.sh` to exchange ZIP files between OpenJDK
and javawc and compare both streaming and random-access reads.

On Java 11, 17, 21 and 25 targets, `ZipEntry.setTimeLocal` and
`getTimeLocal` preserve the local date and time in the ZIP header. For DOS
timestamps, `getTime()` uses the current default time zone. An explicit
`FileTime` preserves the instant across time zone changes. Run
`bash tests/compare-zip-times.sh --local` to compare daylight saving gaps,
overlaps and dates at the limits of the DOS format.

The `ZipEntry` and `JarEntry` copy constructors share the original extra-field
array. Calling `clone()` copies the array and preserves the concrete subclass.
For Java 25, entry names, comments and extra fields share the central directory
header length limit. Run `bash tests/compare-runtime.sh --zip-entry` with
`JAVAWC_REFERENCE_JAVA` pointing to the Java executable for the target release.

`JarOutputStream` writes an optional manifest as the first entry and adds the
JAR marker to the first entry's ZIP extra fields if absent. Run
`bash tests/compare-jar-output.sh 8 11 17 21 25` to inspect both writers'
archives with OpenJDK and launch a generated JAR with OpenJDK and javawc.
The test packages executable class bytes as a binary resource because
`.class` resource lookups return virtual class files without method bodies.

`ZipOutputStream` writes stored and deflated entries incrementally to a Java
output stream. It validates entry sizes and CRCs, writes data descriptors when
needed, and streams the central directory at completion.
[ZIP output comparison](../tests/fixtures/ZipOutputStreamProbe.java)

`DeflaterInputStream` compresses bytes as the application reads them.
`InflaterOutputStream` decompresses incoming writes into the wrapped stream.
Both release internally created codecs and leave caller-supplied codecs
available for reuse. Run `bash tests/compare-zip-filters.sh` to exchange
compressed data with OpenJDK and compare stream lifecycle and error handling.

`InflaterInputStream` uses the supplied Java inflater or creates and owns its
own. `GZIPInputStream` validates headers, checksums, and member lengths and
reads concatenated GZIP members with the selected Java release's behavior.
[GZIP input comparison](../tests/fixtures/GzipInputStreamProbe.java)

`Inflater` and `Deflater` share the Rust compression backend. Both support
incremental input and output, raw and wrapped streams, preset dictionaries,
reset, and explicit release. Java 11 and later also provide the
`ByteBuffer` overloads, which update the buffer's position as bytes move.
[Inflater](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/zip/Inflater.html)
· [Deflater](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/zip/Deflater.html)

### Character encodings

`String` byte conversions and `ByteArrayOutputStream.toString` share the Java
charset implementation for UTF-8, UTF-16, UTF-16BE, UTF-16LE, UTF-32,
UTF-32BE, UTF-32LE, US-ASCII, ISO-8859-1 and Windows-1252. Run `bash tests/compare-runtime.sh --charset-conversion`
to compare malformed sequences, byte order marks and isolated surrogates
with OpenJDK. [Conversion tests](../tests/fixtures/CharsetConversionProbe.java)

All five target releases support UTF-32 by name. Java 25 also exposes the
three UTF-32 constants in `StandardCharsets`. Run `bash tests/compare-runtime.sh --utf32`
to compare byte order, split input, output limits, stream conversion and
[XML input](../tests/fixtures/Utf32XmlProbe.java) with OpenJDK.

`CharsetDecoder.decode(ByteBuffer)` supports these ten charsets,
including error actions and buffer positions. `InputStreamReader`
retains partial input across stream reads and respects a supplied decoder's
error actions. Use `bash tests/compare-runtime.sh --charset-coders` to compare
one-shot and incremental conversion with OpenJDK.
[Charset decoder comparison](../tests/fixtures/CharsetDecoderProbe.java)
· [Input reader comparison](../tests/fixtures/InputStreamReaderProbe.java)

`CharsetEncoder` writes the same ten charsets into Java
byte buffers. Its incremental operations preserve partial surrogate pairs,
advance the input and output positions by the units consumed and written,
and apply the configured malformed-input and unmappable-character actions.
[Charset encoder comparison](../tests/fixtures/CharsetEncoderProbe.java)

Archive classes can extend `CharsetDecoder` and `CharsetEncoder`. The generated
Wasm calls their protected conversion loops and configuration, flush and reset
hooks. The base classes handle error actions, output growth and incomplete
input. `canEncode` probes a duplicate of the input buffer and restores the
encoder's error actions. `String` byte-array constructors, `String.getBytes`
and `ByteArrayOutputStream.toString` accept application charsets by name or
instance. The output stream overload taking a `Charset` requires Java 11 or
later. Name lookup uses the target release's aliases and any declared
providers. Invalid and unsupported names raise `UnsupportedEncodingException`
with the requested name. Other provider failures propagate to the caller.
Run `bash tests/compare-runtime.sh --charset-strings` for the
[alias and exception checks](../tests/fixtures/CharsetStringProbe.java) and
[output stream comparison](../tests/fixtures/CharsetOutputProbe.java).
Run `bash tests/compare-runtime.sh --custom-coder` to compare the
[custom charset application](../tests/fixtures/CustomCoderProbe.java) with OpenJDK.

From Java 11, `OutputStream.nullOutputStream()` checks bounds before
discarding writes. Closing the stream rejects subsequent writes while
`flush()` remains a no-op. Run `bash tests/compare-null-output-stream.sh`
to check wrapper streams, transfers and declared exceptions.

From Java 11, `Writer.nullWriter()` discards output while checking write
ranges and closed state. Run `bash tests/compare-null-writer.sh` to check
writes, appends, flushing and repeated close calls against OpenJDK.

From Java 11, `ByteArrayInputStream.readAllBytes()` copies the remaining
range directly. The three-argument `readNBytes` calls the virtual range
reader once. `transferTo` advances the position after each successful write.
Java 11 sends one range, including an empty range. Java 17 and 21 send
up to 128 KiB per write. Java 25 uses the same limit and reuses a temporary
array unless the destination is exactly `ByteArrayOutputStream`,
`FileOutputStream` or `PipedOutputStream`. Run
`tools/low-load bash tests/compare-runtime.sh --byte-input` to compare
dispatch, buffer identity and recovery after a failed write.

Run `bash tests/compare-byte-output-dispatch.sh` to compare
`ByteArrayOutputStream.writeBytes`, `writeTo`, and the deprecated
`toString(int)` overload. The destination of `writeTo` receives the
actual backing array with the current byte count. On Java 21, a virtual
thread supplies a copy to the destination. Subclasses can inspect
or replace `buf` and `count`. Run `bash tests/compare-byte-output-storage.sh`
to check array identity, capacity, mutations, resizing and reset.

On Java 17 and later, `InputStreamReader.read(CharBuffer)` uses the
reader's own decoder. Run `bash tests/compare-input-reader-buffer.sh` to
compare array offsets, buffer positions, error paths and dispatch through
subclasses across supported releases.

`InputStreamReader` and `OutputStreamWriter` accept a provider name, a
`Charset` instance or a caller-configured decoder or encoder. The first two
forms use replacement for malformed and unmappable input. Supplying a coder
preserves its error actions. Readers retain partial input in a Java byte
buffer across reads, including retries after an I/O exception. Writers
drain their byte buffer on overflow, flush and close.
Run `bash tests/compare-runtime.sh --input-reader` for the
[split input and retry comparison](../tests/fixtures/CustomReaderProbe.java)
and `bash tests/compare-runtime.sh --custom-writer` for the
[output comparison](../tests/fixtures/CustomWriterProbe.java).

`Charset.availableCharsets()` returns an unmodifiable sorted map keyed by
canonical name. The runtime registry contains 170 encodings on Java 8 and
173 on later targets. The [registry comparison](../tests/fixtures/CharsetInventoryProbe.java)
checks names, aliases and encoder availability. The only missing entry
relative to the tested Linux JDKs is Java 8 x-COMPOUND_TEXT.

`Charset.contains` uses [release-specific data](../src/runtime_data/charset-containment.tsv)
generated by [querying OpenJDK providers](../tools/charset-containment.py).
The table separates platform charsets from custom implementations with the
same name and records how each provider handles a null argument. Run
`bash tests/compare-runtime.sh --charset-containment` to compare every pair
in the shared registry, custom charsets and reflective constructor access.

`Charset.forName`, `isSupported` and `aliases` share the selected release's
[alias data](../third_party/encoding_rs/data/charset-aliases.tsv),
[single-byte tables](../third_party/encoding_rs/data/single-byte.tsv) and
[double-byte tables](../third_party/encoding_rs/data/double-byte.tsv). Lookup by alias returns
the same charset instance as lookup by canonical name. Application charset
subclasses can also supply their own aliases. For Java 21, javawc copies
the alias array at construction as observed on OpenJDK 21.0.13.1. On
21.0.2 changes to the supplied array before the first call to `aliases()`
were visible in the returned set.

The [local encoding_rs patch](../third_party/encoding_rs/JAVAWC.md)
shares Java mappings with dependencies that use Rust label lookup.
The [BOM and CESU-8 comparison](../tests/fixtures/CharsetBomProbe.java)
checks x-UTF-16LE-BOM, X-UTF-32BE-BOM, X-UTF-32LE-BOM and CESU-8.
Run `bash tests/compare-runtime.sh --charset-tables` to include these cases.

The [IBM host comparison](../tests/fixtures/HostCharsetProbe.java) checks
x-IBM300 and x-IBM834, plus the mixed single-byte and double-byte codecs
x-IBM930, x-IBM933, x-IBM935, x-IBM937, x-IBM939 and x-IBM1364.
It covers shift state across writes and the final shift on close.
The [single-byte comparison](../tests/fixtures/SingleByteProbe.java) covers
100 codecs on Java 8 and 102 on later targets, in addition to the separate
ASCII and Latin-1 implementations. [OpenJDK](../tools/SingleByteCharsets.java)
determines both directions, including unmappable bytes, duplicate mappings
and encode-only aliases. The build packs differences against encoding_rs
where it provides a single-byte table. Other mappings share identical
blocks of eight UTF-16 units. Each single-byte table is initialized on demand.

The [Taiwan charset comparison](../tests/fixtures/TaiwanCharsetProbe.java)
covers x-EUC-TW and x-IBM964 with two- and four-byte sequences, supplementary
characters, malformed input, small output windows and stream conversion.
Only Java 11 and later expose the ibm-euctw alias. The two codecs share
[CNS mappings](../third_party/encoding_rs/src/java/taiwan.rs).

The [ISCII91 comparison](../tests/fixtures/IsciiProbe.java) covers
contextual output, invalid bytes, reset, flush retries, and reader and
writer behavior. The decoder retains its contextual character across
reset and clears it after a successful flush.

The [JIS X 0213 comparison](../tests/fixtures/Jis0213Probe.java) checks
x-SJIS_0213 and x-MS932_0213. It covers split combining sequences, retry
after insufficient output space, supplementary characters, and the
difference between flushing a writer and closing it.

Big5-HKSCS, x-Big5-HKSCS-2001, x-MS950-HKSCS and x-MS950-HKSCS-XP
use the existing Big5 mapping as a baseline. The three variants with
plane-2 characters share the same supplementary values and reverse index.
The 2001 version restricts the allowed positions.

The [double-byte comparison](../tests/fixtures/DoubleByteProbe.java) covers
Shift_JIS, windows-31j, EUC-KR, Big5, GBK, GB2312, x-windows-949 and
x-windows-950, plus x-Big5-Solaris, x-IBM1381, x-IBM950 and both variants
of x-IBM942, x-IBM943 and x-IBM949. The IBM variants with a C suffix
preserve ASCII. The others use the Java mappings even for ASCII input.
The aliases for x-IBM942C include cp932 from Java 11 onward.
Big5 and its Solaris variant, GBK and x-mswin-936, and each IBM pair
share unchanged pages in both directions. The comparison covers x-PCK,
x-IBM948, x-Johab and the simple EUC codecs x-IBM970 and x-IBM1383. Both simple EUC
decoders report a malformed leading 0x8E or 0x8F immediately, even when
the next byte is unavailable. The comparison also checks EUC-JP, x-euc-jp-linux, x-eucJP-Open,
x-IBM33722 and x-IBM29626C (Java 11 and later),
including the three-byte sequences starting with 0x8F. The two-byte-only
x-JIS0208 and JIS_X0212-1990 codecs reuse the EUC-JP tables, with distinct
replacement bytes and Java 8 error handling. The decoder initializes the
two JIS planes independently. An EUC-JP decoder loads the second plane
when it encounters a three-byte sequence. The encoder shares one
reverse index across both planes. Each uses the OpenJDK
byte ranges, reverse mappings and error consumption rules. The build checks the reconstructed tables against
the fingerprints of both directions extracted from Java. The runtime
materializes decoder rows on demand per codec and builds the reverse index
only on first encode. An encode-only workload releases its temporary forward
map after inversion. Java 8 and later targets share the x-windows-950
decoder but choose different byte pairs for four box-drawing characters.
Run `tools/low-load bash tests/compare-runtime.sh --double-byte` to compare
the selected target. The `--charset-tables` suite runs both single-byte and
multibyte comparisons, including the [GB18030 probe](../tests/fixtures/Gb18030Probe.java).
Run `--gb18030` separately to check GB18030-2022 four-byte sequences,
supplementary characters, error lengths and two-unit decoder replacements.
The implementation derives the encoder from the Java-corrected decoder.
ISO-2022-JP, ISO-2022-JP-2 and the three Windows variants share the JIS
tables. ISO-2022-KR uses EUC-KR mappings. Run `--iso2022` to compare
incremental conversion, overflow handling and stream finalization.

[x-JISAutoDetect](../tests/fixtures/JisAutoDetectProbe.java) is decode-only.
It selects ISO-2022-JP, EUC-JP or Shift_JIS from the first non-ASCII or
escape sequence and the remaining bytes in the input window. ASCII alone
leaves the decoder undecided. Java 8 defers detection when the output is
full. The Windows choice of windows-31j is unverified on Windows.

The [ISO-2022-CN comparison](../tests/fixtures/Iso2022CnProbe.java) covers
GB2312 and CNS 11643 planes 1–3, partial escape sequences and output retries.
ISO-2022-CN is decode-only. Java callers can encode with x-ISO-2022-CN-GB
or x-ISO-2022-CN-CNS. All three decoders share the existing mapping tables.

Archives can supply `java.nio.charset.spi.CharsetProvider` through
`META-INF/services/java.nio.charset.spi.CharsetProvider` or a named module's
`provides` declaration. The compiler links the provider search only for
deployments with such declarations. Runtime lookup checks built-in names
first, then queries providers in service order using the system class loader.
Successful lookups share a two-entry cache. A per-thread guard prevents
recursive discovery and resets when a provider throws. Enumeration merges
provider entries by canonical name and preserves the first registration.
Run `bash tests/compare-runtime.sh --charset-provider` to compare a
[provider application](../tests/fixtures/CharsetProviderProbe.java) with OpenJDK.
The probe delegates encoding and decoding to UTF-8.

Run `bash tests/compare-unmodifiable-navigable.sh` to compare
`Collections.unmodifiableNavigableMap`, its range and descending views,
read-only entries, and the shared empty sorted and navigable factories.

Java 21 and 25 provide `Collections.unmodifiableSequencedCollection`,
`unmodifiableSequencedSet` and `unmodifiableSequencedMap`. Run
`bash tests/compare-unmodifiable-sequenced.sh` to check changes through
the backing collections, reversed views and rejected mutations.

`Collections.unmodifiableSortedMap` keeps a live view of its backing map.
Its range views preserve the comparator and reject writes through entries.
Run `bash tests/compare-runtime.sh --charset-registry` to check the map and
registered encodings against OpenJDK.
[Charset registry comparison](../tests/fixtures/CharsetRegistryProbe.java)
· [Charset alias comparison](../tests/fixtures/CharsetAliasesProbe.java)
· [Sorted map comparison](../tests/fixtures/UnmodifiableSortedMapProbe.java)

`FilterReader` delegates operations to its protected input reader.
`PushbackReader` maintains a bounded UTF-16 buffer, reads buffered characters
before consulting the source and supports single-character and bulk unread
operations. Run `bash tests/compare-pushback-reader.sh` to compare delegation,
skipping, readiness, closing and argument checks.

`BufferedReader` buffers UTF-16 characters from any Java `Reader`. It handles
line endings across buffer boundaries, mark/reset, skipping, bulk reads, and
lazy line streams that preserve `IOException` as the cause of
`UncheckedIOException`. The default skipping operation uses the protected
`Reader.lock` monitor and reuses its character buffer. `Reader` also provides
`CharBuffer` reads. Java 11 and later support `nullReader()` and
`transferTo(Writer)`. Java 25 adds `Reader.of(CharSequence)`,
`readAllAsString()`, and `readAllLines()`.
[BufferedReader comparison](../tests/fixtures/BufferedReaderProbe.java)
· [Reader monitor comparison](../tests/fixtures/ReaderLockProbe.java)

[Startup encoding comparisons](../tests/compare-startup-encoding.sh) use a
UTF-8 guest filesystem and process pipes. Once selected, the default charset
used by `InputStreamReader` and `PrintStream` survives changes to
`file.encoding` and resets of the system properties. The guest exposes `native.encoding` from Java 17 and
`stdout.encoding` and `stderr.encoding` on Java 21 and 25.

[Default charset conversions](../tests/compare-default-codec.sh) cover
`String.getBytes()`, both byte-array constructors, `ByteArrayOutputStream.toString()`,
`OutputStreamWriter`, `PrintWriter`, `FileWriter` and `FileReader`. These use
the runtime default charset. The no-charset overloads of
`Files.newBufferedReader` and `Files.newBufferedWriter` use UTF-8 regardless
of `file.encoding`. The comparison checks UTF-16 code units and file bytes
with UTF-8, ISO-8859-1, US-ASCII and UTF-16LE defaults.

[Console output comparisons](../tests/compare-console-encoding.sh) check
the bytes written separately to stdout and stderr. On Java 8, 11 and 17,
`sun.stdout.encoding` and `sun.stderr.encoding` override `file.encoding`.
On Java 11 and 17, supplying both valid overrides lets the application
choose the default charset later, on first use. Java 21 and 25 prioritize
`stdout.encoding` and `stderr.encoding` over the legacy names and default
to UTF-8. Each stream keeps its encoder state across print calls.
Recompile existing commands to use the new console imports.

On Java 8, 11 and 17, the first call to either `URLEncoder` or `URLDecoder`
captures the shared `file.encoding` name, even for an explicit charset call.
The single-argument overloads use the startup encoding name on Java 21
and `Charset.defaultCharset()` on Java 25.
[Form encoding comparison](../tests/fixtures/UrlEncoderProbe.java)
· [Form decoding comparison](../tests/fixtures/UrlDecoderProbe.java)

`FilterWriter` forwards writes, flush and close to its protected `out`
field. Run `bash tests/compare-filter-writer.sh` to check overridden
methods, changes to the delegate and the identity of `Writer.lock`. The
[monitor probe](../tests/fixtures/WriterMonitorProbe.java) checks lock ownership
during callbacks, reentrant close and release after an exception.
`CharArrayWriter` respects a replacement lock. `OutputStreamWriter` uses
the writer's monitor for encoding except for the exact Java 21 class, which
uses a private lock. Java 21 subclasses still use the writer's monitor.
On Java 11 and later, `OutputStreamWriter.append(CharSequence)` encodes the
sequence without invoking subclass `write` methods. Java 8 delegates through
`Writer.append`. The [stream comparison](../tests/fixtures/StreamOverridesProbe.java)
checks both paths and the input character buffer position.

The legacy `LineNumberInputStream` treats CR, LF and CRLF as line
terminators. Run `bash tests/compare-line-number-input.sh` to check line
counts, read-ahead, bulk transfers, skipping, mark/reset and I/O failures.

The legacy `StringBufferInputStream` reads the low byte of each UTF-16
code unit, including each half of a surrogate pair. Run
`bash tests/compare-string-buffer-input.sh` to check bulk reads, skipping,
reset, end of stream and subclasses that change the protected fields.

`PipedInputStream` and `PipedOutputStream` share the pipe wait and wakeup
logic with character streams. Byte reads return unsigned values or -1
at end of stream. Run `bash tests/compare-piped-bytes.sh` to compare
buffer wraparound, protected receiver callbacks and threaded transfers.

`PipedReader` and `PipedWriter` transfer characters through a bounded buffer.
Reads and writes can wait for the peer, report interruption, and distinguish
an orderly end of input from a broken pipe.
[Character pipe comparison](../tests/fixtures/PipedCharacterStreamsProbe.java)

`StreamTokenizer` keeps its position in the supplied Java input stream or
reader and exposes the configured syntax, line number, and token fields.
[Tokenizer comparison](../tests/fixtures/StreamTokenizerProbe.java)

Framework startup, dynamic class definition, and the rest of the Java
standard library on the binary path are in progress.

The binary compiler lowers Java 9+ `StringConcatFactory` call sites using
both `makeConcat` and `makeConcatWithConstants`. It copies literal and operand
text into one UTF-16 result array. Java 8 bytecode uses the runtime's
`StringBuilder` implementation and supports the append overloads emitted by
`javac`. Reference conversion calls compiled `toString()` overrides and
supported runtime implementations. The default `Object.toString()` combines
the runtime class name with the hexadecimal result of the virtual `hashCode()`
call. On Java 21 and 25 targets, `Objects.toIdentityString()` bypasses both
overrides and uses `System.identityHashCode()`.
[StringConcatFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/StringConcatFactory.html)

A concatenation site with an incompatible return type or more than 200
argument slots fails at first use with a catchable `BootstrapMethodError`
caused by `StringConcatException`. A missing recipe or extra bootstrap
arguments to `makeConcat` produce a `WrongMethodTypeException` cause.
Java 11 checks the method type before rendering dynamic constants.
The Java 17, 21 and 25 profiles render them during recipe parsing, so a
failure in a constant's `toString()` can take precedence over the type
error. Run `bash tests/compare-runtime.sh --concat-types` to compare
[the generated sites](../tests/fixtures/WriteConcatTypes.java) with OpenJDK.

For malformed recipes, Java 11 counts all markers before rendering constants.
Java 17 stops rendering at the first excess constant marker. Java 21 and 25
also stop at the first excess argument marker. The
[recipe probe](../tests/fixtures/ConcatRecipeProbe.java) checks rendering
order, exception messages and repeated invocation with
`bash tests/compare-runtime.sh --concat-recipes`.

For Java 21 preview classfiles, use `--java-version 21 --enable-preview`.
The compiler recognizes the string template sites emitted by JDK 21
`javac`. It shares literal fragments between evaluations and boxes embedded
primitive values using their declared types. Large templates use the two
arrays supplied by the caller. `RAW` preserves the template, including null
values. `STR` interpolates it, and custom processors can inspect the lists.
`FormatProcessor` uses the runtime's existing formatter and its supported
conversions. Direct calls to the JDK's method handle linkage API and custom
`Processor.Linkage` implementations remain unsupported.
Run `bash tests/compare-runtime.sh --string-templates` with
`JAVAWC_REFERENCE_JAVA` pointing to JDK 21's `bin/java` to compare the
[same JAR](../tests/fixtures/StringTemplateProbe.java) on OpenJDK and Wasmtime.

The Wasmtime runtime keeps array identity hashes in a weak table shared
within the store. After a copying collection, it rebuilds the lookup index
for live arrays while preserving their Java hash values.

The compiler folds fixed recipes containing string and numeric literals.
When the recipe or a constant requires runtime resolution, the first execution
of each instruction links the site. The runtime renders class, method type,
method handle and dynamic constants once per site. Nested dynamic constants
share their constant pool entry across sites. Use
`bash tests/compare-runtime.sh --concat-constants` to compare the same JAR
on OpenJDK and Wasmtime.

Decimal output from `Float` and `Double`, `Formatter`, string concatenation,
and the Jakarta JSON builders follows the selected Java release. The source
compiler uses the same release-specific conversion when folding
floating-point concatenations.
[Decimal conversion](../src/wasm/strings.rs)

`String.toCharArray()` returns a copy of the UTF-16 contents. In archives that
use `String.intern()`, literals and application-created strings participate in
the same weak intern table within each compatible WasmGC string type.
`String.getChars()` copies a UTF-16 range into the caller's array and uses the
selected Java release's bounds checks. `StringBuilder.setLength()` and
`StringBuffer.setLength()` preserve the retained prefix and fill newly exposed
positions with zero characters. Java 11 and later profiles support
`String.isBlank()`, `strip()`, `stripLeading()` and `stripTrailing()` using Java
whitespace classification. `trim()` retains its U+0020 cutoff.
[Whitespace comparison](../tests/fixtures/StringStripProbe.java) ·
[String copy and resize comparison](../tests/fixtures/StringCopyAndResizeProbe.java)

[`StringBuilder.replace` and `StringBuffer.replace`](../tests/fixtures/BuilderReplaceProbe.java)
share the insertion and deletion code. Replacement checks the clamped UTF-16
range before reading the replacement string, moves the suffix once, and
returns the same builder.

`String.contentEquals` compares UTF-16 contents directly and holds the
`StringBuffer` monitor for the duration of the comparison. It uses
`length()` and `charAt()` for custom `CharSequence` implementations.
[String.contentEquals](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html#contentEquals(java.lang.CharSequence))

`LambdaMetafactory` call sites compile to WasmGC objects that hold the
captured values. Lambdas and static, bound, unbound, and constructor method
references share the regular interface dispatch and method bodies.
`altMetafactory` supports additional marker interfaces and bridge
signatures. The runtime supplies the abstract method declarations for
`java.util.function`, `Runnable`, `Callable`, and `Comparator`. WasmGC
adapters implement consumer sequencing, unary operator composition and
identity, `BiFunction.andThen`, and `BinaryOperator.minBy` and `maxBy`.
Run `bash tests/compare-runtime.sh --functional-composition` to compare
dispatch, exception propagation, tie handling, and generic signatures
with OpenJDK.

[Method reference linkage](../tests/compare-lambda-linkage.sh) can fail
when the reference is created, including for methods absent from the target
Java release, missing constructors, changed access or changed static status.
An ordinary lambda that calls the same method in its body can still be
created. Java 8 wraps method handle linkage failures in `BootstrapMethodError`.

[Interface evolution](../tests/compare-lambda-evolution.sh) is checked
separately. Removing a functional method or making it static can leave
lambda creation intact and fail at the subsequent interface call. Replacing
the functional or marker interface with a class fails during bootstrap with
a `LambdaConversionException` cause. Java 8 retries on subsequent calls.
Later profiles replay the error without its original cause.

When a deployed dependency loses a superclass or interface, javawc checks
bound and unbound receivers, arguments, erased types and array components
against the deployed hierarchy. Java 8 defers erased argument casts until
invocation. If a functional or marker interface becomes sealed, creation
raises `InternalError` with an `IncompatibleClassChangeError` cause on
each attempt. Hidden class identifiers in diagnostics are local to the
compiled image and can repeat across attempts.

Run `bash tests/compare-lambda-evolution.sh --bridge` to check a lambda
implementing two interfaces with covariant return types. Both methods
are callable. The extra method reports `isBridge()` on profiles 8, 11
and 25. Profiles 17 and 21 omit the bridge flag.

Serializable `altMetafactory` call sites expose a private `writeReplace`
method. It writes a `java.lang.invoke.SerializedLambda` with the capturing
class, method descriptors, and boxed captures. On input, javawc calls
the linked capturing class's `$deserializeLambda$` method to validate and
recreate the lambda. The capturing class must be available to the linker,
and captured objects must have supported serialization layouts.
`bash tests/compare-runtime.sh --serialized-lambda` exchanges streams
between OpenJDK and Wasmtime in both directions and invokes the results.
`bash tests/compare-runtime.sh --lambda-metadata` checks reflective access
and capture handling.

For application-defined `invokedynamic` sites, the linker resolves the
bootstrap method handle and supplies the caller's lookup, name, method
type, and static arguments. Field, virtual, special and interface handles
go through the same resolution and argument checks as static and constructor
handles. Incompatible signatures raise a catchable `BootstrapMethodError`
at the instruction. For dynamic constants, the VM checks the leading
lookup parameter and minimum arity before evaluating nested arguments.
Run `bash tests/compare-runtime.sh --bootstrap-handles` to compare
[bootstrap resolution](../tests/fixtures/BootstrapHandleProbe.java)
and repeated uses of both successful and failed sites.

For `invokedynamic`, each instruction has its own cache even if
two instructions share a constant pool entry. On invocation, Wasm reads
the current target of the linked `CallSite` and calls it with the exact
descriptor. Target exceptions propagate independently of linkage failures.
The Java 8 profile retries failed bootstraps. Later profiles retain linkage
failures. On a repeated `invokedynamic` failure, the runtime recreates the
error without the original cause. For `CONSTANT_Dynamic`, Java 11 omits the
cause and Java 17, 21, and 25 retain the direct cause. If the bootstrap loader
cannot resolve an application-defined exception during replay, it reports
`NoClassDefFoundError` for that type.
Run `bash tests/compare-runtime.sh --bootstrap-failures` to compare the
[initial failure and subsequent attempts](../tests/fixtures/BootstrapFailureProbe.java)
for both instructions. The comparison includes failures when the bootstrap
returns an application object, an array or an incompatible primitive wrapper.
Run `bash tests/compare-runtime.sh --invoke-dynamic` using JDK 25
for the fixture generator and `JAVAWC_REFERENCE_JAVA` to select the
reference VM. The generated class targets Java 8.
`bash tests/compare-runtime.sh --call-site` checks the protected
`ConstantCallSite` constructor and the behavior of bound dynamic invokers
after a target change. `SwitchPoint` guards read a shared WasmGC flag
and route directly to either handle without allocating a predicate argument
array. `bash tests/compare-runtime.sh --switch-point` checks updates to
mutable and volatile call sites, nested guards, and bound handles across
two cooperatively scheduled Java threads in one Wasm instance.
[LambdaMetafactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/LambdaMetafactory.html)

The archive compiler lowers Java 21 and 25 type and enum pattern switches,
including record deconstruction and dispatch that resumes after a failed
guard. With `--enable-preview`, it also supports the Java 17 preview
encoding and Java 25 primitive pattern switches and `instanceof` testing
conversions. Java 25 patterns include numeric and boolean selectors and
primitive tests within record patterns. Consecutive guarded arms with the
same type share a Wasm type test. Each arm retains its own restart index,
so a failed guard advances to the next arm without repeating side effects.
Qualified enum cases such as `case Color.RED` use symbolic enum descriptors.
When the deployed enum is absent, inaccessible, replaced by an ordinary
class or missing the named constant, the label fails to match. Other
labels keep their original restart positions. This rule applies only to
enum descriptors. If the enum is present but one of its interfaces is
missing, only an enum selector reaching that label triggers
`NoClassDefFoundError`. Each attempt retains its `ClassNotFoundException`
cause. A successful earlier guard skips the lookup.
[Compare changes to an enum dependency](../tests/compare-enum-switch-evolution.sh)
on Java 21 and 25.
If a class literal in an ordinary type pattern cannot be resolved, the
application can still start. Executing the switch evaluates the selector
and raises the linkage error before matching any arm, including `case null`.
For a missing class the first failure at each instruction carries a
`ClassNotFoundException` cause. Retries preserve the error message and omit
the cause. [Compare type switch linkage](../tests/compare-type-switch-linkage.sh)
with a missing class, an inaccessible class or a missing superclass.

Run `bash tests/compare-runtime.sh --pattern-switch` with JDK 17, 21 or 25 to
compare guarded switches against OpenJDK. The JDK 17 run uses preview guards
with `&&` and requires the matching `javac`. The JDK 25 run also checks preview
primitive patterns across the full range of signed `byte` and `short` values
and unsigned `char` values in both conversion directions.
[SwitchBootstraps](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/runtime/SwitchBootstraps.html)
· [Primitive pattern comparison](../tests/fixtures/PrimitiveSwitchProbe.java)

Applications can call all ten public methods of `ConstantBootstraps` directly.
The class is available from Java 11 and `explicitCast` from Java 15.
Run `bash tests/compare-runtime.sh --constant-bootstraps` to compare release
visibility, primitive descriptors, enum and field lookups, class initialization,
variable-arity invocation, casts and variable handles. The probe initializes
`ConstantDescs` first where available. On OpenJDK 25.0.2 a cold call to
`primitiveClass` can trigger an initialization cycle in `PrimitiveClassDescImpl`.
javawc does not reproduce this initialization failure.

The compiler resolves classfile dynamic constants loaded by `ldc`,
`ldc_w`, and `ldc2_w`. For `ConstantBootstraps`, it
supports null, primitive class, enum, static final, explicit casts, and static,
constructor, virtual, interface, and special method handles. Special handles
use the lookup class to resolve super calls and private methods. Field handles
read and write instance and static fields, applying access checks and initializing
the declaring class before static access. The `fieldVarHandle` and
`staticFieldVarHandle` bootstraps resolve field-backed `VarHandle` constants
with the caller's lookup privileges. For static fields, the Java 11, 17 and
21 profiles initialize the requested class during lookup. Java 25 defers
initialization until access. Run `bash tests/compare-runtime.sh --dynamic-var-handle`
to compare field reads, writes, initialization and linkage errors with OpenJDK.

The compiler identifies cycles in dynamic constant arguments. When the
same guest thread tries to resolve a constant already on its resolution
path, the generated code throws a catchable Java `StackOverflowError`.
Earlier arguments retain their side effects and can fail before the
cycle is reached. Shared dependencies outside cycles keep their cached
values. Run `bash tests/compare-runtime.sh --constant-cycles` to compare
self-references, mutual references and repeated reads with OpenJDK.

For dynamic constants referencing static `ConstantBootstraps` methods,
a missing method or descriptor mismatch raises `NoSuchMethodError` when
the constant is read. The lookup precedes evaluation of bootstrap arguments.
An arity mismatch on a resolved bootstrap evaluates its arguments first,
then raises `BootstrapMethodError` with a `WrongMethodTypeException` cause.
Run `bash tests/compare-runtime.sh --bootstrap-linkage` to compare failure
order, messages, cached failures and the availability of `explicitCast`
across the Java 11, 17, 21 and 25 profiles.

`ConstantBootstraps.getStaticFinal` accepts a class literal or a class
resolved by a nested dynamic constant. For a computed class the runtime
uses the caller's lookup privileges and checks the final modifier before
reading the field. An inherited field initializes its declaring class or
interface. Run `bash tests/compare-runtime.sh --computed-field` to compare
initialization order, returned values and repeated failures with OpenJDK.

`ConstantBootstraps.invoke` also accepts a method handle resolved by a nested
dynamic constant. The runtime adapts the result type before calling the
handle and preserves its variable-arity behavior. Run
`bash tests/compare-runtime.sh --computed-handle` to compare bound receivers,
primitive return widening, varargs and cached failures with OpenJDK 11 or
later. The [fixture generator](../tests/fixtures/WriteComputedHandles.java)
uses the Java 25 class file API to emit Java 11 class files.

Variable-arity handles collect
arguments into a typed Java array, and fixed-arity array parameters retain
the original array. The compiler can also call an application-defined
static or constructor bootstrap linked from the archive. It receives the
caller's `Lookup`, the constant name and type, and supported literal or
nested arguments. Results and linking failures are cached by constant pool
entry. `CONSTANT_MethodType` values can be loaded directly or passed to a
bootstrap. Runtime `methodType()` and `genericMethodType()` factories and
return and parameter edits share the constants' cache, keyed by Java class
identity. `erase()`, `generic()`, `wrap()`, and `unwrap()` return
canonical signatures as well. `fromMethodDescriptorString()` resolves types
through the supplied class loader without initializing them. It reports
missing types with the original cause. Some malformed descriptors have
different exception detail messages from OpenJDK. The runtime shares
interned signatures across Wasm images in the same store. Class mirrors
from different defining loaders remain distinct keys. These entries stay
live for the lifetime of the store. Run
`bash tests/compare-runtime.sh --method-type-factory` on JDK 25 to check
constant-pool and factory identity and same-name classes in separate
loaders. Use `--cross-image-descriptors` to test the cache with a hidden
class initialized from an archive resource. The CLI test measures compilation
time after initialization. Reading the descriptors and resolving the method
type must leave the compilation counter unchanged.

Bootstrap arguments can include a
`CONSTANT_MethodHandle`. Full runtime lookup and method handle adaptation
remain in progress.
[ConstantBootstraps](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/ConstantBootstraps.html)
· [Dynamic constant comparison](../tests/fixtures/DynamicConstantProbe.java)
· [Cast and method handle comparison](../tests/fixtures/DynamicConstantExtensionProbe.java)
· [Variable-arity handle comparison](../tests/fixtures/DynamicConstantVarargsProbe.java)
· [Field handle comparison](../tests/fixtures/DynamicConstantFieldProbe.java)
· [Special method handle comparison](../tests/fixtures/DynamicConstantSpecialProbe.java)
· [Application bootstrap comparison](../tests/fixtures/ApplicationBootstrapProbe.java)
· [MethodType constant comparison](../tests/fixtures/MethodTypeConstantProbe.java)
· [MethodType factory comparison](../tests/fixtures/MethodTypeFactoryProbe.java)
· [MethodType transformation comparison](../tests/fixtures/MethodTypeTransformProbe.java)
· [MethodType descriptor comparison](../tests/fixtures/MethodTypeDescriptorProbe.java)

The binary runtime supplies `ArrayList` with indexed access, insertion,
removal, search, bulk insertion, and `toArray()`. It stores the original
Java references in a WasmGC array and checks for structural changes during
iteration. `ListIterator` supports backward traversal and in-place updates.
Java 21 and later include the first and last element operations through
`SequencedCollection`. `subList` returns a live range with typed
`toArray` and editable list iterators. Structural edits through a nested
range update its ancestors and invalidate stale sibling views. Successful root
`sort` and `replaceAll` invalidate existing views and iterators. Root
`forEach` and `replaceAll` check for structural changes made by Java callbacks.
Sorting is stable and uses a WasmGC merge sort. OpenJDK's precise comparison
sequence and the array state after a comparator throws remain in progress.
`removeIf` records matches before removing elements, so a predicate exception
keeps the list intact apart from changes made by the predicate itself.
`removeAll` and `retainAll` keep the removals that precede an exception from
`contains`. Java 11 and later apply these bulk operations directly to the
backing ranges of sublists. Java 8 sublists use their iterator for removal.
[ArrayList](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ArrayList.html)
· [ArrayList sublist comparison](../tests/fixtures/ArrayListSubListProbe.java)
· [ArrayList bulk operation comparison](../tests/fixtures/ArrayListBulkProbe.java)
· [Predicate removal comparison](../tests/fixtures/ArrayListRemoveIfProbe.java)
· [Membership removal comparison](../tests/fixtures/ArrayListMembershipProbe.java)

On Java 21 and later, `List.reversed()` exposes a live view with reverse
indexing and traversal. The view writes through to the backing list, preserves
its random-access marker, and returns the original list when reversed again.
It supports reversed list iterators, typed array conversion, sorting, and
subranges when the backing list supports `subList()`. The covariant
`LinkedList.reversed()` overload returns a view usable as a `LinkedList`,
`List`, `Deque`, or `SequencedCollection`.
[Reverse list comparison](../tests/fixtures/ReversedListProbe.java)
· [Reverse linked list comparison](../tests/fixtures/ReversedLinkedListProbe.java)

`List.of` supports the fixed-arity and varargs factories. `List.copyOf`
copies mutable input and can reuse a list from these factories. Both reject
null elements, and an array passed to `List.of` is copied. The factories
share their empty list. `Stream.toList()` retains null elements and shares
its own empty list.
[Immutable list factory comparison](../tests/fixtures/ImmutableListFactoriesProbe.java)
· [Stream list comparison](../tests/fixtures/ImmutableStreamListProbe.java)

`ArrayList.spliterator()` splits the backing array into index ranges in
constant time. It sees changes before binding and detects structural changes
at the same traversal points as OpenJDK. Sublist spliterators bind eagerly
in Java 8 and bind to their view on first use in Java 11 and later.
[ArrayList spliterator comparison](../tests/fixtures/ArrayListSpliteratorProbe.java)

`AbstractList` supplies indexed iterators for subclasses. The iterators
dispatch reads and mutations to the backing list and use its protected
`modCount` for fail-fast checks. Its sublists track edits in the backing list
and nested views while traversing through the root's virtual list iterator.
`AbstractSequentialList` implements indexed
operations through a subclass's list iterator. `AbstractQueue` wraps subclass
implementations of `offer`, `peek`, and `poll` and provides bulk insertion and clearing.
`AbstractCollection.toArray()` uses the collection's size as an allocation
hint and reads elements in iterator order. The typed overload reuses the
supplied array when it fits, including its partial writes if traversal fails.
Inherited `clear()` removes elements through the collection's iterator.
[AbstractList](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/AbstractList.html)
· [AbstractCollection](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/AbstractCollection.html)
· [AbstractSequentialList](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/AbstractSequentialList.html)
· [AbstractQueue](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/AbstractQueue.html)
· [AbstractList sublist comparison](../tests/fixtures/AbstractListSubListProbe.java)
· [AbstractCollection array comparison](../tests/fixtures/AbstractCollectionArrayProbe.java)

`PriorityQueue` stores Java references in a WasmGC binary heap. Insertion
and removal of the head use logarithmic heap operations. It supports
natural ordering and custom comparators, typed array copies, and fail-fast
iterators that can remove entries. Its late-binding spliterator divides
heap ranges without copying elements and reports the exact range size.
In Java 11 and later, bulk removal evaluates the callbacks first, compacts
the survivors, and rebuilds the heap in linear time. Java 8 uses the
inherited iterator-based bulk operations. Construction from a `SortedSet`
keeps the source comparator and copies its ordered elements directly.
Serialization remains in progress.
[Java PriorityQueue](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/PriorityQueue.html)
· [Priority queue comparison](../tests/fixtures/PriorityQueueProbe.java)
· [Traversal and bulk operations on Java 8, 11, 17, 21, and 25](../tests/fixtures/PriorityQueueTraversalProbe.java)

Application implementations of `SortedSet` and `NavigableSet` support
the read-only `Collections` wrappers, which share their backing sets and
preserve ordered traversal and range queries. `SortedSet.spliterator()`
exposes the source comparator. On Java 21 and later, `NavigableSet.reversed()`
delegates to `descendingSet()` through the sequenced interfaces as well.
The default `SortedSet.reversed()` also returns a live view for
[non-navigable implementations](../tests/fixtures/SortedSetReversedProbe.java),
including nested ranges.
[Java SortedSet](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/SortedSet.html)
· [Sorted collection comparison](../tests/fixtures/SortedSetProbe.java)
· [Sequenced navigation comparison](../tests/fixtures/NavigableSetSequencedProbe.java)

`TreeSet` keeps Java references in an AVL tree. Lookup, insertion, and
removal use logarithmic tree operations. It supports natural and custom
comparators, neighbor queries, fail-fast iterators, and a live descending
view. Builds from an already sorted set can use the input order directly.
`subSet()`, `headSet()`, and `tailSet()` share the original tree and enforce
their bounds in both directions. A view reuses its size until the tree
changes. Whole-tree spliterators bind on first use and split at existing
nodes. Submap spliterators share the bounded iterator and its change detection.
AVL balancing can lead to different split points and comparison callback
order from OpenJDK's red-black tree. Serialization remains in progress.
[Java TreeSet](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/TreeSet.html)
· [Tree set comparison](../tests/fixtures/TreeSetProbe.java)
· [Range view comparison](../tests/fixtures/TreeSetRangeProbe.java)

`TreeMap` shares the AVL tree operations used by `TreeSet`. It supports
comparator-based ordering, navigation snapshots, and backed key, value, and
entry views. Entry iteration supports `setValue()` and fail-fast removal.
`TreeMap.clone()` builds a new tree from sorted entries without calling
the comparator. It preserves the comparator reference and creates independent
views for the copy. Object streams support trees and standard comparators. The stream preserves
tree ordering, comparator identity, and references shared with other objects.
[TreeMap comparison](../tests/fixtures/TreeMapProbe.java)
· [Spliterator comparison](../tests/fixtures/TreeSetSpliteratorProbe.java)
· [Tree serialization comparison](../tests/fixtures/SerializedTreesProbe.java)

`LinkedList` uses doubly linked WasmGC nodes and implements indexed access,
bulk insertion, deque operations, typed array copies, and fail-fast list
and descending iterators. Cloning keeps the concrete subclass and copies the
nodes. Sublist and reversed views share the original list. The spliterator
binds on first use, follows the live nodes, and copies split prefixes to
independent arrays in growing batches. Object streams preserve node contents
in list order and support shared references and cycles.
[LinkedList](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/LinkedList.html)
· [LinkedList spliterator comparison](../tests/fixtures/LinkedListSpliteratorProbe.java)
· [List serialization comparison](../tests/fixtures/SerializedListsProbe.java)

`ArrayDeque` uses a circular WasmGC reference array. It supports operations
at both ends, removal by occurrence, forward and descending iteration,
bulk operations, typed array copies, cloning, and a late-binding
spliterator. Java 21 and 25 also support a live `Deque.reversed()` view.
Object streams preserve queue order, subclasses, and shared references.
The reversed view uses a late-binding, ordered iterator spliterator for
both sequential and parallel streams. Run
`bash tests/compare-reversed-deque-spliterator.sh` to compare split batches,
wrapped storage and changes made before and after binding.
[ArrayDeque](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ArrayDeque.html)
· [Deque serialization comparison](../tests/fixtures/SerializedArrayDequeProbe.java)

`Vector` preserves the protected backing array, element count, and capacity
increment for subclasses. The runtime supplies capacity changes, indexed
operations, bulk insertion, typed array copies, live enumeration, and
fail-fast iterators. `Stack` uses the same storage through `Vector` and
supplies its push, pop, peek, empty, and search operations. A clone keeps the
concrete subclass and copies the backing array. Sublists and some bulk
operations remain in progress.
[Vector](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Vector.html)
· [Stack](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Stack.html)

`BitSet` uses packed WasmGC long arrays. It supports bit and range updates,
forward and backward searches, Boolean operations, cloning, and conversion
with arrays and `ByteBuffer`. [`BitSet.stream()`](../tests/fixtures/IntSourcesProbe.java)
reads set bits in ascending order. Java 8 batches iterator elements during
splitting. Later profiles split the bit range and drop the exact-size flag
on both halves. [`BitSet.valueOf(LongBuffer)`](../tests/fixtures/BitSetLongBufferProbe.java)
copies the remaining words, trims trailing zero words and preserves the
input position and mark.
[BitSet](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/BitSet.html)

`EnumMap` indexes WasmGC storage by enum ordinal and distinguishes a mapped
`null` value from an absent key. Its live key, value, and entry views iterate
in enum declaration order. The runtime supports the copy constructors, shallow
cloning with independent storage, and the inherited `Map` conditional and
callback operations. Collection serialization remains in progress.
[EnumMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/EnumMap.html)
· [Map](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Map.html)

`ConcurrentHashMap` supports the `ConcurrentMap` key operations, remapping
callbacks, live collection views, and key-set factories in the archive
runtime. Its iterators can continue walking the
previous bucket array after a resize. Callback failures release the remapping
guard, and recursive updates raise `IllegalStateException`.
The threshold-based `forEach`, `search` and `reduce` families traverse
the table in a single task for every threshold. Run
`bash tests/compare-concurrent-map-bulk.sh` to compare key, value, entry
and mapping callbacks, including primitive reductions. Parallel Java
threads, parallel bulk operations, and serialization remain in progress.
[ConcurrentHashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/concurrent/ConcurrentHashMap.html)

`StreamSupport.stream(Spliterator, boolean)` creates a lazy reference stream
from the supplied spliterator. The `stream(Supplier, int, boolean)` overload
defers the supplier call until the stream needs its source. The delegating
spliterator reuses the result for traversal, splitting and size queries.
[Supplier comparison](../tests/fixtures/SuppliedStreamProbe.java)

`Collection.stream()` and `parallelStream()`
use the collection's actual `spliterator()`, including subclass overrides.
On Java 11 and later, `count()` can use an exact size supplied by a sized
spliterator. The runtime preserves the requested parallel mode for
`isParallel()`. Parallel execution remains in progress.
[StreamSupport](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/stream/StreamSupport.html)
· [Collection stream comparison](../tests/fixtures/CollectionStreamSpliteratorProbe.java)

`Stream.concat()` claims both inputs and traverses them in encounter order.
Its spliterator propagates the common characteristics and accounts for size
overflow. Closing the result closes both inputs in order and preserves the
second failure as a suppressed exception.
[Reference stream concatenation comparison](../tests/fixtures/ReferenceStreamConcatProbe.java)

[`OptionalInt.stream()`, `OptionalLong.stream()` and `OptionalDouble.stream()`](../tests/fixtures/PrimitiveOptionalStreamProbe.java)
use the corresponding empty or single-element primitive stream from Java 9
onward. Each call returns a fresh stream and preserves the raw value bits.

`LongStream` from arrays, ranges, iteration, generators, and
`OptionalLong.stream()` retains primitive `long` elements in WasmGC.
The sequential pipeline supports lazy transformations, short-circuit
terminals, and reductions. `average()` returns an `OptionalDouble`.
`summaryStatistics()` produces a `LongSummaryStatistics` with Java's
64-bit count and sum behavior. It also supports `Stream.mapToLong`, `boxed`,
and `mapToObj` between primitive and reference streams. A `flatMap` terminal
closes its active inner stream on completion or failure. `Spliterator.OfLong`
splits array and range sources, including ranges larger than `Long.MAX_VALUE`.
`StreamSupport.longStream` accepts a spliterator or binds a supplier when
traversal or a spliterator query needs the source.

`IntStream.concat`, `LongStream.concat` and `DoubleStream.concat` traverse
the left input before the right and retain parallel mode if either input is
parallel. Closing the result closes both inputs in order. If both fail,
the first exception carries the second as a suppressed exception.
[Primitive concatenation comparison](../tests/fixtures/PrimitiveConcatProbe.java)

`Stream.iterate` accepts a nullable seed and computes successors on demand.
The overload with a predicate is available on Java 11 and later targets.
Reference and primitive `iterate` spliterators initially split off up to
1,024 elements. Each subsequent batch grows by 1,024 up to the JDK limit.
On Java 21 and 25 these batches retain an unknown exact size and report a
size estimate. Earlier targets report the number of elements in the batch.

For reference and primitive streams, splitting a `generate` source halves
its size estimate and shares the supplier without requesting a value.
An estimate of zero ends splitting but still allows traversal. With
`parallel()`, a spliterator can split through stateless stages such as
`map`, `filter`, `peek`, boxing and primitive conversions. Both halves
apply the operations lazily. Primitive streams created with `StreamSupport`
delegate splitting to the input spliterator, including after conversions
and boxing. A deferred input supplier runs once for the entire traversal.
For sources with exact split sizes, parallel
`skip` and `limit` partition the requested range across the splits. Entire
prefixes outside that range can be dropped without running callbacks.
For finite ordered inputs with unknown output sizes, such as a filtered
array, javawc buffers the selected values before splitting. This also
applies to ordered `takeWhile` and `dropWhile` on Java 11 and later targets.
The buffer uses memory proportional to the number of retained elements.
Its splits have exact sizes and may differ from OpenJDK in split position
and the `SUBSIZED` characteristic.

For unordered parallel inputs with unknown split sizes, the splits share
one counter per `skip` or `limit` stage. They consume the quota lazily as
they encounter values. An empty split leaves the quota available to other
splits. Repeating `unordered()` returns the same stream. On Java 25,
`unordered()` clears both `ORDERED` and `SORTED`. The earlier supported
releases preserve `SORTED`.

On Java 11 and later, unordered parallel `takeWhile` and `dropWhile`
share a cancellation flag across splits. A failed `takeWhile` predicate
prevents new splits. Active splits check for cancellation every 64 inputs.
A `dropWhile` split signals its peers only if it discarded values before
the first mismatch. These comparisons exercise interleaved traversal on a
single thread.

Java 8 allows splitting a parallel pipeline after traversal starts. On
Java 11, 17, 21 and 25, a wrapping spliterator stops splitting after the
first advance. For parallel `sorted()` pipelines, the first size query,
characteristics query, split or traversal sorts the input into a shared
array. Each split reads a separate range of that array. Downstream callbacks
remain lazy.

For ordered parallel `distinct()`, javawc keeps the first occurrence of
each value and splits the result in growing batches, starting at 1,024
elements. It can skip deduplication when the upstream characteristics
already guarantee distinct values. Unordered splits share a set of seen
values and filter duplicates during traversal. Multithreaded terminal
execution remains in progress.
[Generator comparison](../tests/fixtures/StreamGenerateSplitProbe.java)
· [Iteration comparison](../tests/fixtures/StreamIterateProbe.java)
· [Conditional iteration comparison](../tests/fixtures/StreamGuardedIterateProbe.java)
· [Pipeline comparison](../tests/fixtures/StreamPipelineSplitProbe.java)
· [StreamSupport comparison](../tests/fixtures/StreamSupportSplitProbe.java)
· [Slice comparison](../tests/fixtures/StreamSliceSplitProbe.java)
· [Filtered slice comparison](../tests/fixtures/StreamFilteredSliceProbe.java)
· [Unordered slice comparison](../tests/fixtures/StreamUnorderedSliceProbe.java)
· [While comparison](../tests/fixtures/StreamWhileSplitProbe.java)
· [Unordered while comparison](../tests/fixtures/StreamUnorderedWhileProbe.java)
· [Sorted split comparison](../tests/fixtures/StreamSortedSplitProbe.java)
· [Distinct split comparison](../tests/fixtures/StreamDistinctSplitProbe.java)

The builders for `Stream`, `IntStream`, `LongStream` and `DoubleStream`
preserve insertion order and transfer their backing arrays to the stream
on `build()`. Further calls to `accept`, `add` or `build` throw
`IllegalStateException`. The default `add` method also works with
application-defined builders. Run `bash tests/compare-runtime.sh --stream-builders`
to compare all four types with OpenJDK.

[Stream.min and Stream.max](../tests/fixtures/StreamExtremesProbe.java)
use the same comparator operators as `Collectors.minBy` and `maxBy`.
Ordered traversal keeps the first element on ties. Empty streams produce
an empty optional and a null winning element triggers `NullPointerException`.

The Java 25 profile supports [stream gatherers](../tests/fixtures/GathererProbe.java).
Each traversal initializes its own state on demand. Outputs from a single
integrator or finisher call are queued in WasmGC until the next stage reads
them. The finisher runs when the source ends or the integrator returns false.
`Gatherers.fold`, `scan`, `windowFixed` and `windowSliding` use the same
pipeline as application-defined gatherers. Windows retain null elements
and expose immutable lists. Parallel streams use a single gatherer state.
Short-circuiting terminals end an active gatherer with a rejecting
downstream. Buffered emissions can delay cancellation until the current
callback returns.
[`Gatherer.andThen`](../tests/fixtures/GathererCompositionProbe.java)
resolves the callbacks on first access. Each traversal tracks both states
and forwards emissions directly to the second integrator, including those
from the first finisher. The combined `combiner()` can merge independently
initialized states when both gatherers support it. The stream engine does
not yet partition this work across threads.

[`Gatherers.mapConcurrent`](../tests/fixtures/GathererConcurrentProbe.java)
starts a Java virtual thread per input and limits the number of pending
tasks. A WasmGC queue preserves encounter order. The runtime retries
interrupted waits and restores the caller's interrupt status. Rejection
or failure interrupts pending workers and waits for them to exit.
Workers share the cooperative scheduler, so blocking operations can
overlap but CPU-bound mappers do not run on separate host cores.

Java 17 and newer targets support `mapMulti` on reference and primitive
streams, plus `Stream.mapMultiToInt`, `mapMultiToLong` and
`mapMultiToDouble`. During sequential traversal, each emission passes
through `map`, `filter`, `peek`, `distinct`, `skip`, `limit`, `takeWhile` and
`dropWhile` during the mapper call. This applies to `forEach`,
`forEachOrdered`, `reduce`, `collect`, `count`, `toArray`, `toList`, searches,
matches and primitive `sum`, `average`, `min`, `max` and `summaryStatistics`.
This also applies across `mapToInt`, `mapToLong`,
`mapToDouble`, `mapToObj`, `boxed`, `asLongStream` and `asDoubleStream`.
The mapper can catch downstream exceptions and emit another value.
A `distinct` stage remembers a value even if a later callback throws.
For doubles, it retains the first NaN and distinguishes signed zeros.
If a reduction callback throws, the next emission uses the last successful
accumulator. All three `Stream.reduce` overloads support sequential traversal.
The three-argument form checks the combiner for null and uses only the
accumulator to process elements. Sequential `collect` reuses the same
container across emissions, including changes made before an accumulator
throws. The collector finisher runs after traversal unless the collector
declares `IDENTITY_FINISH`.
When a terminal short-circuits, later emissions from
the current mapper still reach preceding operations such as `peek`.
For `Stream.toArray(generator)` after `mapMulti`, the generator receives
the final element count after traversal. Generator and array store errors
therefore reach the caller after the mapper has finished. Primitive
arrays use a growable buffer of the output element type.
Successive `mapMulti` stages pass each emission directly to the next
mapper, including across primitive conversions. An outer mapper can
catch exceptions from an inner mapper and resume emitting. When a
`flatMap` follows `mapMulti`, it closes each nested stream before returning
to the mapper. If traversal and close both fail, the traversal exception
carries the close failure in `getSuppressed()`. For additional emissions
after a short circuit, Java 17 and 21 check cancellation before reading
the next nested stream. Java 25 can process its first element before
checking cancellation.
A blocking `sorted` stage drains upstream emissions before comparing
elements. A mapper can catch exceptions from operations preceding the
sort. Exceptions from the comparator or subsequent stages occur after
the upstream mapper returns.

For sequential `iterator()` traversal, the first request for an element
runs the mapper and downstream operations for one input at a time until
they produce output. Repeated `hasNext()` calls reuse the pending element.
The iterator drains the buffered outputs before requesting another input.
Primitive iterators keep the output in an array of the corresponding type.
Sequential spliterators use the same buffering for `tryAdvance`. After
a step, `forEachRemaining` drains pending output before reading more input.
On a fresh spliterator, `forEachRemaining` passes its action directly
through the pipeline, so the mapper can catch exceptions from the action.
Run
`bash tests/compare-runtime.sh --map-multi` to compare the seven forms
with OpenJDK or check their availability on Java 8 and 11.
[LongStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/stream/LongStream.html)

`Stream.mapToDouble` supplies a lazy primitive pipeline. `DoubleStream`
supports filtering, mapping, traversal, short-circuit matching, extrema,
array collection, reduction, and compensated statistics. When a terminal
preserves an input value, its signed zero or NaN payload survives the
pipeline. Parallel execution remains in progress.

Run `bash tests/compare-unmodifiable-collectors.sh` on Java 11 or later to
check list, set and both map collectors, including duplicate keys, nulls,
grouping and independence from the mutable accumulation container.

Run `bash tests/compare-reducing-collectors.sh` for `minBy`, `maxBy` and all
three `reducing` overloads. The comparison includes empty input, ties, null
values, partial result combination and grouped reductions.

All three `Collectors.groupingByConcurrent` overloads synchronize on each
group's result container when the downstream collector lacks `CONCURRENT`.
Run `bash tests/compare-concurrent-grouping.sh` to check monitor ownership,
release on failure, map factories, partial results and finishers. These
checks do not exercise simultaneous updates from multiple threads.

Use `bash tests/compare-concurrent-map-collector.sh` for all three
`Collectors.toConcurrentMap` overloads. It checks the default map,
a custom supplier, duplicate keys, null handling and partial result
combination. It does not test simultaneous updates from multiple threads.

Both `Collectors.partitioningBy` overloads return a fixed two-key map,
including results for empty partitions. Run
`bash tests/compare-partitioning.sh` for accumulation, downstream collectors
and merging. Run `bash tests/compare-partition-views.sh` for map mutations,
views, equality and immutable entries. Internal view and iterator class
names and some exception messages can differ from OpenJDK.

Run `bash tests/compare-flat-mapping.sh` for `Collectors.flatMapping` on
JDK 11 or later. Each non-null mapped stream is consumed sequentially
and closed, including when the downstream collector throws. The probe
checks suppression of a distinct close exception. If traversal and close
throw the same exception instance, `addSuppressed` throws
`IllegalArgumentException` with the original failure as its cause.
Two `onClose` handlers that throw the same instance preserve that failure.

Run `bash tests/compare-teeing.sh` on JDK 17, 21 or 25 to compare
`Collectors.teeing` with nested and grouped collectors. The test checks
both downstream combiners and their shared characteristics. It does
not exercise parallel scheduling.

Run `bash tests/compare-summary-collectors.sh` to compare the three
`summarizing` collectors, including partial results, grouped input and
updates to the returned statistics.

Run `bash tests/compare-numeric-collectors.sh` to compare counting and sums
and averages for int, long and double. Cases include overflow, empty input,
partial result merging and downstream use with `groupingBy`. The double
collectors use compensated summation and follow the target JDK's mapper
invocation count and rounding behavior.

`Collectors.groupingBy` supports the default map, a downstream collector, and
a supplied map factory. It invokes the downstream supplier and accumulator
per group, merges partial maps through the downstream combiner, and applies
the downstream finisher when required. `Collectors.mapping` and
`Collectors.filtering` can be used as downstream collectors. Filtering is
available when targeting Java 11 or later.
`Comparator.comparing` supports natural, custom, and primitive key ordering.
[Collectors](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/stream/Collectors.html)
· [Comparator](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Comparator.html)

`WeakReference` and `SoftReference` use the archive host's Wasmtime copying
collector. The collector updates handles when live objects move.
`SoftReference` preserves its referent while the reference is reachable
during a collection without allocation pressure. `ReferenceQueue.poll()`
processes notifications for live reference objects. Explicit enqueue,
clearing, and `Reference.reachabilityFence()` from Java 9 are available.
Blocking queue removal and phantom references remain in progress.
[WeakReference](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ref/WeakReference.html)
· [SoftReference](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ref/SoftReference.html)

`WeakHashMap` stores keys as collector-managed weak references and holds
values strongly until their mappings are removed. It supports null keys and
values, live collection views, fail-fast iterators with removal, and independent
entry snapshots from `entrySet().toArray()`. Iterators remain valid when GC
removes mappings. They hold their next and current keys while they use them.
View spliterators bind on first use, skip cleared keys, and expose immutable
entry snapshots.
[WeakHashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/WeakHashMap.html)
· [Spliterator comparison](../tests/fixtures/WeakHashMapSpliteratorProbe.java)

`ClassValue.get` and `remove` use the actual class mirror as the key, so two
loaders defining the same binary name have independent values. A computation
can return `null`, recurse, or race with another thread. On Java 25 targets,
a removal by another thread invalidates an in-flight computation even when
no value has been installed yet. Run `bash tests/compare-runtime.sh --class-value`
to compare the selected release with OpenJDK. The separate
`--class-value-metadata` probe checks the protected constructor, type variable
and generic method signatures through reflection.
[ClassValue comparison](../tests/fixtures/ClassValueProbe.java)
· [Thread comparison](../tests/fixtures/ClassValueThreadsProbe.java)

### Threads and synchronization

[ProcessHandle](../tests/compare-process-handle.sh) exposes the current
runtime and its directly launched children. Child information snapshots
retain the guest command and arguments after exit. The recorded start
instant is approximate. [Exit notifications](../tests/compare-process-on-exit.sh)
use guest daemon threads. A process waiter calls `waitFor()`, while a
handle waiter polls at 10 ms intervals. Cancelling an individual future
leaves the process running. Host accounts, CPU usage and grandchildren
remain pending.

[Process redirects](../tests/compare-process-redirect.sh) support pipes,
inherited streams, file input, truncation, append, merged standard error
and output discard. Linux file redirects resolve paths through the guest
mounts. [ProcessBuilder.startPipeline](../tests/compare-process-pipeline.sh)
connects adjacent children with OS pipes. Each stage needs permission to
execute its program. A failure during startup terminates and reaps the
earlier children.

[DefaultPersistenceDelegate](../tests/compare-bean-persistence.sh) reports
unreadable constructor properties to the encoder's exception listener.
The affected argument remains null and later properties are still evaluated.
For writable bean properties, the delegate records getter expressions
so the encoder can reuse an existing child and preserve shared references.
It skips properties marked `@Transient`. On a cache miss, `Encoder`
looks up the `persistenceDelegate` attribute on the bean descriptor.
A registration on that encoder takes precedence. Run
`tools/low-load bash tests/compare-runtime.sh --beans-encoder` to compare
delegate selection and the resulting object graphs with OpenJDK.

[Runtime.Version](../tests/compare-runtime-version.sh) retains all version
components, including those beyond the fourth. Comparisons parse the
original strings. [SecurityManager.getClassContext](../tests/compare-lang-core.sh)
resolves captured guest frames through the system class loader. Custom
class loader identity is not preserved by this lookup. NullPointerException
supports explicit messages and stack refresh. JVM-generated diagnostic
messages for implicit null dereferences may differ.

[Math and StrictMath](../tests/compare-math-rounding.sh) use Rust libm for
selected operations. Both classes follow OpenJDK's FdLibm rounding steps
for `cbrt` and `hypot`. The latter rescales extreme inputs and splits the
operands before squaring to preserve low-order bits. Both classes also
compensate for rounding in `1 + x` when evaluating `log1p`.
For `sinh` and `cosh`, large arguments near the overflow threshold use
two factors of `exp(abs(x) / 2)` so the intermediate exponential stays finite.
For `tanh`, both classes use `expm1` with separate formulas below and
above unit magnitude and return signed unity at magnitudes of 22 or more.
`StrictMath.log10` combines a normalized logarithm with a split
base-ten logarithm of two. `Math.log10` uses the host implementation.
Transcendental results may differ from OpenJDK in
the last bit. [Boxed primitives](../tests/compare-boxed-extra.sh) support
half-precision conversion. [Unsigned integer parsing](../tests/fixtures/UnsignedSliceProbe.java)
reads the selected `CharSequence` range directly. Java 25 reads each
digit once and stops at the first invalid digit or overflow. Java 11,
17 and 21 delegate to signed parsers after checking the leading sign,
which affects the observed `charAt` calls and error messages.
[Mutable character sequences](../tests/compare-builder-extra.sh) include
repetition and code point operations. [Sequence insertion](../tests/fixtures/BuilderSequenceMutationProbe.java)
shifts the destination before reading the source, including when a builder
inserts itself. On Java 11, 17 and 21, a source callback can observe the
expanded length. Java 8 and 25 publish the length after copying. On Java 25,
if a callback throws, writes to reused storage can remain visible while
writes to newly allocated storage are discarded.
[Code point reads and getChars](../tests/fixtures/BuilderReadProbe.java)
use the backing array directly. The logical length limits traversal even
when a builder has spare capacity. `getChars` validates the source and
destination ranges before copying the requested UTF-16 units.
[Substring and subSequence](../tests/fixtures/BuilderSliceProbe.java)
return independent snapshots. Empty slices are distinct from the empty
string literal on Java 8 and 11 and reuse it on Java 17, 21 and 25.
[Forward and reverse searches](../tests/fixtures/StringBuilderSearchProbe.java)
inspect only the live portion of the backing array.

[Process character streams](../tests/compare-process-text.sh) support
`inputReader`, `errorReader` and `outputWriter` from Java 17. Each pipe
retains its buffered wrapper. Selecting a different charset for the same
pipe raises `IllegalStateException`. The no-argument methods use the
guest's native UTF-8 encoding even if the application later modifies
`native.encoding`.

[Timed process waits](../tests/compare-process-wait.sh) poll
`Process.exitValue()` and sleep between attempts. The comparison uses
an explicitly allowed child process whose input stays open until the
timeout checks finish. It covers negative and zero waits, saturated
timeouts, null arguments and completed processes. The `Duration` overload
was added in Java 24 and is available on the Java 25 target.

The archive command schedules platform threads cooperatively using Wasm
stack switching. Threads share WasmGC objects and class state. The runtime
supports daemon lifetimes, joining, sleeping, interruption, and reentrant
object, array, and class monitors. `Object.wait` releases the monitor and
restores its ownership and depth before returning or throwing
`InterruptedException`. Concurrent requests to initialize a class wait for
its initializer, then use the initialized class or raise
`NoClassDefFoundError` if the initializer failed. A recursive request from
the initializing thread can access the class while initialization is in
progress. While a thread waits for another thread to initialize a class,
`Thread.getState()` reports `RUNNABLE` and the scheduler preserves the
interrupt flag. The internal wait contributes no Java monitor, blocked
count or deadlock edge to `ThreadMXBean`. Run
`bash tests/compare-runtime.sh --initialization-wait` to compare successful
and failed initialization, cycles and ordinary monitor contention.

Thread scheduling during Servlet invocations and concurrent host
I/O remain in progress.
[JVM monitor instructions](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-6.html#jvms-6.5.monitorenter)
· [Class initialization](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.4.2)

`Runtime.getRuntime()` exposes shutdown hook registration and removal.
The command scheduler runs registered hooks as Java threads at normal
termination or when Java requests orderly exit. `Runtime.halt()` terminates
immediately. The command returns the requested exit status.
[Shutdown comparison](../tests/fixtures/RuntimeShutdownProbe.java)

`Runtime.freeMemory()`, `totalMemory()`, and `maxMemory()` report the current
WasmGC allocation space, heap capacity, and backing memory limit. `Runtime.gc()`
requests collection from Wasmtime.
[Runtime](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Runtime.html)

`Runtime.runFinalization()` and `System.runFinalization()` run finalizers
pending in the copying collector. Archive objects become eligible after
their `Object` constructor completes, and an object resurrected by its
finalizer is finalized only once. The command scheduler also runs pending
finalizers on a daemon thread.
[Finalization comparison](../tests/fixtures/FinalizationProbe.java)

`PhantomReference` joins its queue after the referent becomes phantom
reachable. This also accounts for objects that are resurrected during
finalization. `ReferenceQueue.remove()` suspends the Java thread until a
reference is available, the timeout expires, or the thread is interrupted.
[Reference queue comparison](../tests/fixtures/ReferenceQueueWaitProbe.java)

`Cleaner` runs registered actions explicitly through `Cleanable.clean()`
or after collection through a daemon thread. It accepts a custom thread
factory and invokes each action at most once.
[Cleaner comparison](../tests/fixtures/CleanerProbe.java)

`ManagementFactory.getOperatingSystemMXBean()` provides host identity,
processor count, system load, and the `java.lang:type=OperatingSystem` JMX name.
On Linux, the extended bean also exposes memory and swap sizes, process CPU
time, and sampled CPU loads. Additional management beans and JMX server
operations are in progress.
[OperatingSystemMXBean](https://docs.oracle.com/en/java/javase/25/docs/api/java.management/java/lang/management/OperatingSystemMXBean.html)

The `from(CompositeData)` factories for [MemoryUsage and MemoryNotificationInfo](../tests/fixtures/MemoryCompositeProbe.java),
[LockInfo](../tests/fixtures/LockCompositeProbe.java),
[MonitorInfo](../tests/fixtures/MonitorCompositeProbe.java) and
[ThreadInfo](../tests/fixtures/ThreadCompositeProbe.java) check required
attribute types and accept additional attributes. Memory snapshots preserve
the values supplied by the management agent, including values outside the
public constructor's range. A notification can contain a null usage snapshot.
Java 11 and later read loader and module information from the standard
eight-attribute stack frame schema. Run
`tools/low-load bash tests/compare-runtime.sh --memory-composite` to compare
these conversions with OpenJDK.

[`ManagementPermission`](../tests/fixtures/ManagementPermissionProbe.java)
accepts `control` and `monitor` with null or empty actions. Its name-based
checks and permission collections use `BasicPermission`. This does not
enable a security manager. Run
`tools/low-load bash tests/compare-runtime.sh --management-permission`
to compare validation order and error messages.

[Local platform bean discovery](../tests/fixtures/PlatformManagementProbe.java)
returns the same beans as the individual factories. Java 8 exposes read-only
collections. Later targets return independent, mutable collections.
The [platform server](../tests/fixtures/JmxPlatformAttributesProbe.java)
exposes scalar attributes for class loading, compilation, the runtime,
the operating system and threading, plus input arguments and thread IDs.
[Heap and non-heap usage](../tests/fixtures/JmxMemoryUsageProbe.java)
are returned as composite data. [System properties](../tests/fixtures/JmxSystemPropertiesProbe.java)
are returned as a fresh table indexed by `key`. The server registers the
[collectors and pools](../tests/fixtures/JmxPoolsProbe.java) reported by
the runtime. Application-created servers do not inherit
these registrations.

[`ManagementFactory.newPlatformMXBeanProxy`](../tests/fixtures/PlatformProxyProbe.java)
checks the interface loader and the MBean type before creating a JMX proxy.
[Memory proxies](../tests/fixtures/JmxMemoryProxyProbe.java) convert heap
and non-heap attributes to `MemoryUsage`. Memory and GC beans expose
notification metadata and support listener registration and removal.
Automatic threshold and GC completion events remain unimplemented.
Run `tools/low-load bash tests/compare-runtime.sh --platform-management`
to compare the local proxies and bean discovery.

The [connection overloads](../tests/fixtures/PlatformConnectionProbe.java)
of `getPlatformMXBean` and `getPlatformMXBeans` use the supplied
`MBeanServerConnection`. [MXBean return types](../tests/fixtures/PlatformMappingProbe.java)
use the declared generic type to reconstruct lists, maps and arrays.
The platform server supports [CPU time and deadlock queries](../tests/fixtures/JmxPlatformOperationsProbe.java),
[logging operations](../tests/fixtures/JmxLoggingProxyProbe.java) and
[thread snapshots](../tests/fixtures/JmxThreadSnapshotProbe.java) with
nested stack traces, monitors and locks. The Java 8 profile exposes the
depth overloads through JMX without adding them to the public Java 8
`ThreadMXBean` interface. These comparisons use an in-process connection.

[Connection queries](../tests/fixtures/PlatformQueriesProbe.java) preserve
`IOException` from the supplied connection. Reflection and generated proxies
share the [declared exceptions](../tests/fixtures/JmxServerSignaturesProbe.java)
of both server interfaces. Generic signatures cover [JMX queries, proxies and
standard beans](../tests/fixtures/JmxGenericSignaturesProbe.java) and
[Open MBean types](../tests/fixtures/JmxOpenSignaturesProbe.java).
Platform MXBean descriptors expose the original Java
type and the JMX open type for [attributes](../tests/fixtures/JmxPlatformDescriptorProbe.java),
[operations and parameters](../tests/fixtures/JmxOperationDescriptorProbe.java).
Thread and OS interface names reflect the extensions available in javawc.
[Memory pool thresholds](../tests/fixtures/JmxPoolThresholdProbe.java) remain
writable in metadata even on pools without threshold support. Access on those
pools raises `RuntimeMBeanException` with an `UnsupportedOperationException` cause.

`ManagementFactory.getThreadMXBean()` snapshots live platform threads.
Thread information includes stack traces, the monitor a blocked thread is
waiting to acquire, its owner, the acquisition frames of held monitors, and
held exclusive synchronizers. Deadlock detection follows both Java monitor
and ownable synchronizer dependencies.
[Thread information comparison](../tests/fixtures/ThreadInfoProbe.java)
· [Deadlock and synchronizer comparison](../tests/fixtures/DeadlockProbe.java)

Java 21 and later support virtual and platform thread builders, reusable
thread factories, and `Thread.startVirtualThread`. Virtual threads can
inherit thread-local values and use duration-based sleep and join. Both
kinds of thread support per-thread and default uncaught exception handlers.
[Thread builder comparison](../tests/fixtures/ThreadBuilderProbe.java)

`ManagementFactory.getGarbageCollectorMXBeans()` exposes the Wasmtime copying
collector and its heap. The bean reports completed collections and time spent
doing GC work, including collections triggered by guest allocations.
[Garbage collector comparison](../tests/fixtures/GarbageCollectorProbe.java)

<a id="allocation-decisions"></a>
**Allocation decisions.** `compile --lifetime-report FILE` writes a separate
version 1 JSON file. Each entry in `methods` identifies a class, method,
JVM descriptor and optional source file. Its `sites` map uses decimal bytecode
offsets as keys. It covers `new`, `newarray` and `anewarray` instructions
seen by the lifetime pass after earlier bytecode rewrites. Legacy subroutine
expansion, library-internal allocations and runtime-generated classes are outside
this report. Counts refer to allocation sites, not actual execution frequencies.

- `scalar_object` and `scalar_array` replace storage with locals or constants.
  `fields` follows constructor argument order. `indices` lists array positions.
- `conditional_object` gives the bytecode offset of the first instruction on
  the path that needs an object in `materialize_at`. `reference_uses` lists
  the subsequent reference loads. `last_scalar_use` is the last operation
  using the simplified representation.
- `array_length` and `initial_element` eliminate a single-use array.
  `guarded_length` and `guarded_element` keep a runtime fallback.
- `wasm_gc` means storage remains managed by Wasm GC. For
  [private value arrays](../tests/check-value-arrays.sh), `reason` identifies
  a primitive array with a local presence mask, a primitive array with a
  separate presence bitmap, or a byte array of enum argument indices.
  Other reasons describe the check that prevented substitution or the missing
  proof. `max_live_objects` is null when the bound is unknown. It excludes
  objects referenced by the fields.

The [report comparison](../tests/check-lifetime-report.sh) checks that the
option leaves Wasm bytes unchanged and rejects conflicting output paths.

To compare allocation lifetimes, set `JAVAWC_CLI` to the runtime under test and
run `bash tests/measure-lifetimes.sh /path/to/baseline /path/to/candidate`.
The [probe](../tests/fixtures/AllocationLifetimeMeasure.java) measures changes
in used heap bytes and collection counts after warmup and an explicit GC.
A nonnegative mask selects how often a two-field object is published. A mask
of -1 selects an 8 KiB scratch array. Each case starts a fresh instance and
checks its result against Java. Use the zero-iteration row to estimate the
overhead of the queries. Collections during the loop can reclaim earlier
allocations, so the change in used heap can be smaller than total allocations.
For semantic comparisons, run `bash tests/compare-runtime.sh --local-slots`
and `bash tests/compare-runtime.sh --array-update`.

`NotificationBroadcasterSupport` delivers JMX notifications over a snapshot
of its registrations. It supports filters, listener removal by identity, and
dispatch through a supplied executor. Server registrations accept listener
instances and registered listener names. The server substitutes the registered
object name when a broadcaster uses itself as the notification source.
[Server listener comparison](../tests/fixtures/JmxServerListenerProbe.java)
[JMX notification comparison](../tests/fixtures/JmxNotificationProbe.java)

`Timer` runs its tasks in order on one Java thread. It supports one-shot,
fixed-delay, and fixed-rate scheduling, daemon timers, task cancellation,
and purging cancelled tasks. When its owner is collected, the worker finishes
queued tasks and exits when the queue empties.
[Timer comparison](../tests/fixtures/TimerProbe.java)
· [Timer cleanup comparison](../tests/fixtures/TimerReaperProbe.java)

`TimeUnit` converts between all seven units with truncation toward zero
and saturation at the limits of `long`. Java 11 and later also convert from
`Duration`, including fractional seconds. Timed sleep, join, and monitor
wait use the same scheduler operations as their corresponding Java methods.
These targets also support `TimeUnit.toChronoUnit()` and `TimeUnit.of(ChronoUnit)`.
[ChronoUnit comparison](../tests/fixtures/TimeUnitChronoProbe.java) ·
[Time unit comparison](../tests/fixtures/TimeUnitProbe.java)

`ForkJoinPool` runs submitted callables and runnables on guest workers.
It supports custom worker factories, result retrieval, shutdown and termination
waiting for private pools, and Java 25 scheduled execution. The current
implementation uses the guest executor queue. Local fork submissions are
tracked by submitting thread. Run `bash tests/compare-fork-queue.sh` to
compare local selection in synchronous and asynchronous pools. When no
local task remains, `pollTask()` can claim the oldest submission from a
different worker or an external thread. The shared queue does not reproduce
the JDK's randomized worker selection under contention.
[Pool comparison](../tests/fixtures/ForkJoinPoolProbe.java)
· [Java 25 scheduling comparison](../tests/fixtures/ForkJoinScheduleProbe.java)

`CompletableFuture.supplyAsync` and `runAsync` submit work to the common
pool or a caller-provided executor. On Java 11 and later targets,
`completeAsync` schedules a supplier on an existing future and honors
subclass overrides of `defaultExecutor()`. A queued task skips its callback
if the future has already completed or been cancelled. `allOf` waits for
every input and preserves input order when selecting a failure.
[Barrier comparison](../tests/fixtures/FutureAllProbe.java) · [Factory comparison](../tests/fixtures/FutureFactoryProbe.java)
· [Completion comparison](../tests/fixtures/FutureAsyncProbe.java)

On Java 21 and 25 targets, `Future.state()` reports `RUNNING`, `SUCCESS`,
`FAILED`, or `CANCELLED`. `resultNow()` and `exceptionNow()` return an available
result or failure without waiting and throw `IllegalStateException` for
incompatible states. The interface defaults retry an interrupted `get()`
on a completed task and restore the thread's interrupt status.
`CompletableFuture` and `FutureTask` inspect their stored outcomes directly.
[Future state comparison](../tests/fixtures/FutureStateProbe.java)
· [API availability comparison](../tests/fixtures/FutureVersionProbe.java)

On Java 11 and later targets, `orTimeout` and `completeOnTimeout` return the
original future. A deadline completes it with a `TimeoutException` or the
supplied value. Completing or cancelling the future releases outstanding
timers. `delayedExecutor` schedules each submission separately and forwards
it to the common pool or a supplied executor. The Rust runtime uses a
monotonic clock and wakes the same event loop that handles HTTP and Servlet
I/O. Java callbacks run when the owning store processes events, so a long
operation without a polling point can delay delivery.
[Deadline comparison](../tests/fixtures/FutureDeadlineProbe.java)
· [Concurrent HTTP comparison](../tests/fixtures/HttpBothProbe.java)

`Executors` supplies fixed, cached, single-threaded, and scheduled pools with
reusable platform workers. `FutureTask` exposes task results, failures, and
cancellation. Executor bulk operations use the supplied executor and wait for
their futures or a successful task. Scheduled pools support delayed and
periodic tasks, cancellation policies, and orderly or immediate shutdown.
Executor wrappers preserve the delegate's behavior while exposing only the
executor interfaces. An unreachable single-threaded wrapper shuts down its
pool through finalization on Java 8 through 17 and through a cleaner on
Java 21 and 25.
[Thread pool comparison](../tests/fixtures/ThreadPoolProbe.java)
· [Bulk executor comparison](../tests/fixtures/ExecutorBulkProbe.java)
· [Scheduled executor comparison](../tests/fixtures/ScheduledPoolProbe.java)
· [Single-threaded scheduler comparison](../tests/fixtures/SingleScheduledExecutorProbe.java)
· [Executor cleanup comparison](../tests/fixtures/ExecutorCleanupProbe.java)

`CountDownLatch` releases all waiters when its count reaches zero. Its timed
and untimed waits support interruption, and monitor synchronization on the
latch object is independent of its wait queue.
[Countdown latch comparison](../tests/fixtures/CountDownLatchProbe.java)

`ScopedValue` supports the Java 25 API and the Java 21 preview API.
Bindings follow the current Java thread through scheduler suspension. Nested
carriers may shadow a key, including with a bound `null`. Both normal returns
and Java exceptions restore the previous bindings. Ordinary platform and
virtual threads start without their parent's bindings. Use
`bash tests/compare-runtime.sh --scoped-value` with JDK 25 or set
`JAVAWC_REFERENCE_JAVA` to a JDK 21 executable for the preview comparison.
[Scoped value comparison](../tests/fixtures/ScopedValueProbe.java)
· [Java 21 preview methods](../tests/fixtures/ScopedValuePreviewProbe.java)

The Java 25 preview API `StructuredTaskScope` captures scoped bindings when
opened and passes them to forked subtasks. It uses virtual threads by default
and accepts a configured thread factory, name and timeout. The five standard
joiners and application-defined joiners can collect results or trigger
cancellation. Cancellation interrupts outstanding siblings and wakes `join()`.
`close()` waits for the remaining threads to exit. Run
`bash tests/compare-runtime.sh --structured-scope` with JDK 25 to compare the
same preview JAR on OpenJDK and Wasmtime. Closing an outer scope first waits
for nested tasks before reporting a structure violation. Leaving a scoped
binding with an open scope preserves any exception thrown by the callback
and adds the violation as a suppressed exception. Run
[`bash tests/compare-runtime.sh --scope-nesting`](../tests/fixtures/ScopeNestingProbe.java)
to compare these cases, including the first binding transition on a fresh
thread. Both worker threads and the main thread wait for unfinished scopes
on return. The main thread finishes this wait before shutdown hooks run.
[Java 25 comparison](../tests/fixtures/StructuredScopeProbe.java)

The [Java 21 preview API](../tests/fixtures/StructuredScope21Probe.java)
provides an extensible scope class, `ShutdownOnFailure`, `ShutdownOnSuccess`
and `Subtask.task()`. The owner can fork more tasks after a join and retry
after a deadline expires. Workers inherit scoped bindings and run on the
cooperative scheduler. With JDK 21 on PATH, use the same
`--structured-scope` option for the Java 21 behavior and
[`--structured-scope-metadata`](../tests/fixtures/StructuredScope21MetadataProbe.java)
for public method signatures and class modifiers.

Run `bash tests/compare-fork-task.sh` to exercise `RecursiveTask`,
`RecursiveAction`, the three `ForkJoinTask.adapt` overloads and direct pool
submission with a recursive sum. Tasks use the runtime's future and worker
pool implementation. Run `bash tests/compare-fork-invoke-all.sh` for all
three overloads of `ForkJoinTask.invokeAll`, sibling cancellation, exception
propagation and interruption of externally submitted tasks.

Run `bash tests/compare-fork-lifecycle.sh` to compare explicit completion,
exceptional completion and reuse after `reinitialize()`. The comparison
covers `adaptInterruptible(Callable)` on Java 21 and 25 and both Runnable
overloads on Java 25.

Run `bash tests/compare-counted-completer.sh` to compare pending counts,
parent completion callbacks and exceptional completion propagation.
Custom tasks returning false from `exec` stay pending until explicitly
completed. The probe also checks timed waits and task reuse.

Run `bash tests/compare-fork-timed-join.sh` for timed `quietlyJoin` and
`quietlyJoinUninterruptibly` on Java 21 and 25, including interruption,
timeout, failure and cancellation. The same script checks
`getSurplusQueuedTaskCount` across all five profiles. Its estimate uses
the active worker count and can vary under contention.

Run `bash tests/compare-fork-quiescence.sh` to compare `isQuiescent`,
`awaitQuiescence` and `ForkJoinTask.helpQuiesce`. Workers and external
callers can execute pending tasks while waiting. The cooperative scheduler
tracks active workers and outstanding submissions. Timing under heavy
contention and delayed execution remains unverified.

Run `bash tests/compare-fork-drain.sh` to compare worker task and external
submission counts, `ForkJoinPool.pollSubmission()`, `drainTasksTo` and
the failure handling of `execute` and `submit`. Java 9 and later also
provide `ForkJoinTask.pollSubmission()`. When several queues have pending
work, the runtime selects the oldest eligible submission across the pool.

Run `bash tests/compare-counted-help.sh` to compare `helpComplete(int)`,
`tryUnfork()` and `getQueuedTaskCount()`. A helper claims eligible local
submissions up to its task limit. The executor skips claimed tasks. In the
Java 8 profile, the helper also checks the oldest submission when the
newest task is unrelated.

Run `bash tests/compare-fork-join-wait.sh` to compare nested joins,
timed waits, task status, exceptions and tags. The pool temporarily raises
its worker limits while tasks wait on a phaser or another task.

Run `bash tests/compare-phaser.sh` to compare `Phaser` registration,
arrival, phase advancement, interruption and termination. The comparison
includes a three-level hierarchy and a subclass overriding `onAdvance`.
The implementation uses a shared monitor with cooperative scheduling.

Run `bash tests/compare-cyclic-barrier.sh` to exercise `CyclicBarrier`
across repeated generations, action failures, interruption, timeout and
reset. A failed generation wakes waiting peers with `BrokenBarrierException`.

Run `bash tests/compare-managed-block.sh` to check
`ForkJoinPool.managedBlock` inside and outside a pool. The probe checks
repeated blocking, interruption and pool identity. A pool with parallelism
one must run a second task to release its blocked worker.

`Exchanger` pairs two threads through a single exchange slot. Run
`bash tests/compare-exchanger.sh` to check reference identity, null
payloads, timeouts, interruption and reuse. The implementation shares
waiting logic with `SynchronousQueue`. Four rounds with twelve participants
check reciprocal reference identity without assuming a match order.
This covers cooperative scheduling. It has no multi-slot arena.

`ThreadLocal` and `InheritableThreadLocal` store values per Java thread
with weak identity keys. A thread keeps independent ordinary and inheritable
tables. Construction copies inherited values through `childValue()`, and
termination releases both tables. `withInitial()` runs its supplier lazily.
[`ThreadLocal` comparison](../tests/fixtures/ThreadLocalProbe.java)

`ReentrantLock` tracks ownership and reentrant depth separately from Java
object monitors. It supports fair acquisition, timed and interruptible
acquisition, and queue inspection. Conditions release and restore the full
hold count and transfer signalled waiters to the acquisition queue.
[Lock and condition comparison](../tests/fixtures/ReentrantLockProbe.java)

`AtomicMarkableReference` and `AtomicStampedReference` compare reference
identity and the mark or stamp together. Updates run without a scheduling
point on the cooperative execution lane. Run
`bash tests/compare-atomic-pair.sh` to check the holder array, null
references, stamp limits and overridden compare-and-set methods.

`AtomicBoolean` reads and updates its WasmGC field without a scheduling
point. It supports compare-and-set and exchange, including the Java 9
access-mode APIs, within the owning WasmGC store.
[`AtomicBoolean` comparison](../tests/fixtures/AtomicBooleanProbe.java)

`AtomicInteger` and `AtomicLong` support arithmetic, exchange, and callback
updates within the owning WasmGC store. A callback update retries if its
original value differs from the value at commit.
[`AtomicInteger` and `AtomicLong` comparison](../tests/fixtures/AtomicNumberProbe.java)
· [Java 9 access-mode comparison](../tests/fixtures/AtomicNumberModesProbe.java)

`AtomicIntegerArray` and `AtomicLongArray` copy their constructor input and
keep the primitive values in WasmGC storage. They implement indexed exchange,
arithmetic, callback updates, and the Java 9 access modes within the owning store.
[AtomicLongArray comparison](../tests/fixtures/AtomicLongArrayProbe.java)

`AtomicReferenceArray` supports indexed identity comparisons, atomic
updates, and reflective access to the backing array.
[AtomicReferenceArray comparison](../tests/fixtures/AtomicReferenceArrayProbe.java)

`ConcurrentLinkedQueue` supports FIFO operations, weakly consistent
iteration, and live spliterators.
[Queue comparison](../tests/fixtures/ConcurrentLinkedQueueProbe.java)
· [Spliterator comparison](../tests/fixtures/ConcurrentLinkedQueueSpliteratorProbe.java)

`ConcurrentLinkedDeque` supports operations at both ends, weakly consistent
forward and reverse iterators, and a late-binding spliterator. Bulk insertion
validates the input before linking the new nodes into the deque.
[Concurrent deque comparison](../tests/fixtures/ConcurrentLinkedDequeProbe.java)

`ThreadLocalRandom` keeps its seed with the current Java thread while sharing
the generator object. It supports scalar generation, including bounded `int`
and `long` ranges that span the signed overflow boundary.
[Thread-local random comparison](../tests/fixtures/ThreadLocalRandomProbe.java)

`LongAccumulator` and `DoubleAccumulator` apply the supplied operator
and reset to the supplied identity. Run `bash tests/compare-accumulator.sh`
to compare accumulation, conversion, reset and exceptional callbacks.

`LongAdder` and `DoubleAdder` store the sum in the owning WasmGC store. They
support updates, reset and sum-then-reset, and numeric conversions. Operations
that delegate to an overridable Java method preserve virtual dispatch.
[Adder comparison](../tests/fixtures/AdderProbe.java)

`AtomicReference` compares WasmGC reference identity for compare-and-set and
compare-and-exchange. Functional updates retry after a competing replacement.
Java 9 and later expose the access-mode methods.
[`AtomicReference` comparison](../tests/fixtures/AtomicReferenceProbe.java)
· [Reference access-mode comparison](../tests/fixtures/AtomicReferenceModesProbe.java)

`OptionalInt` stores primitive `int` values in WasmGC and supports callback
operations and the checked exception supplied to `orElseThrow(Supplier)`.
The `IntStream` pipeline remains in progress.
[OptionalInt comparison](../tests/fixtures/OptionalIntProbe.java)
· [Java 11 OptionalInt comparison](../tests/fixtures/OptionalIntModernProbe.java)

`Arrays.sort` and `Arrays.parallelSort` support full arrays and ranges for
the seven sortable primitive types, natural reference ordering and explicit
comparators. `Arrays.sort` is sequential. Recompiled applications can use
[two-way sorting](../src/runtime_cli/archive/array_order/parallel.rs) for
`parallelSort` on short, char, int, long, float and double arrays.
When at least two CPUs are available and the range contains at least
262,144 elements, the runtime partitions the existing work buffer at its
median. The caller and one helper sort disjoint slices. Double NaNs are
set aside before the size check. Only the caller accesses the guest
array. Already ordered inputs and unavailable helper threads are handled
on the caller. Reference arrays still sort sequentially. Byte ranges over
128 elements use signed counting sort with a 4 KiB transfer buffer and 256
counters. Short and char ranges use packed 16-bit transfers.
Run `bash tests/compare-runtime.sh --array-sort` to compare with OpenJDK.

`Arrays.setAll` and `Arrays.parallelSetAll` generate values by index for
`int[]`, `long[]`, `double[]` and reference arrays. `Arrays.parallelPrefix`
computes inclusive prefix reductions over a whole array or a half-open
range. Both parallel APIs keep a single sequential partition until guest
callbacks can execute simultaneously on multiple CPUs. Callback
scheduling, floating-point rounding and partial writes on failure can
differ from a multi-worker JDK run. Run
`bash tests/compare-runtime.sh --array-generate` to compare all 16 overloads.

Run `tools/low-load bash tests/compare-array-parallel.sh` with one or more
Java executables to compare stable range sorting, generation and prefix
results. The probe varies the JDK common pool parallelism between 1 and 2.
It reports callback order, rounding and partial writes separately. The
reference comparator failure runs in a separate process because it can
[time out](ISSUES_OpenJDK.md#parallel-sort). If the JDK parallel merge
reorders equal keys, the test reports that difference and uses the stable
sequential sort as the reference. A guest stability failure fails the test.

`Arrays.spliterator` supports whole arrays and ranges for reference,
`int`, `long` and `double` elements. Split cursors share the backing array
and track their own positions. `Arrays.stream` supports the same ranges.
Run `bash tests/compare-runtime.sh --array-split` to compare traversal,
boxing, range validation and changes to the array before traversal.
The same test exercises the default methods of `Spliterator.OfInt` and
`Spliterator.OfDouble` on application-defined implementations. When a
callback implements both `Consumer` and the matching primitive consumer,
traversal calls the primitive overload. Erased calls check the callback
type before advancing the cursor.

The `ArraysPublicMethodsProbe` comparison checks the public methods declared by `Arrays` using
`Method.toString()`. It checks 155 declarations on Java 8 and 214 on
Java 11, 17, 21 and 25. This inventory does not verify every method body.

Reference streams support `flatMapToInt`, `flatMapToLong` and
`flatMapToDouble`. Each primitive stream also supports `flatMap` with
the same primitive result type. Sequential traversal skips null results
and closes inner streams on exhaustion, short-circuit completion or
failure. If an action and a close handler both throw, the action's exception
retains the close failure as a suppressed exception.
Run `bash tests/compare-runtime.sh --primitive-flat-map` to compare element
order, callback counts, close order and exception handling with OpenJDK.

All three primitive stream types support sequential `collect` and both
`reduce` overloads. `IntStream.average()` and `summaryStatistics()` use a
64-bit sum, while an `IntBinaryOperator` reduces values with 32-bit integer
arithmetic. `IntSummaryStatistics` supports accumulation, merging and
formatted output. The constructor that takes an initial count, minimum,
maximum and sum is available on Java 11 and newer targets.
Run `bash tests/compare-runtime.sh --primitive-reductions` to compare
empty streams, overflow, callback errors and statistics with OpenJDK.

All three primitive stream types support `generate` and `iterate`.
The Java 8 profile computes the next value of `iterate` before returning
the current one. Later profiles compute it only when traversal asks for
another element. This affects side effects and exceptions even with
`findFirst()`. Java 11 and newer targets also support the predicate overload
of `iterate`, `takeWhile` and `dropWhile`. Run
`bash tests/compare-runtime.sh --primitive-generation` to compare callback
order and short-circuit behavior with OpenJDK.

Primitive streams can switch element types with `mapToInt`, `mapToLong`
and `mapToDouble` or widen elements with `asLongStream` and
`asDoubleStream`. These operations retain the stream's close handlers and
pull elements lazily. Java 8 drops the sorted and distinct characteristics
on widening. On Java 11 and later targets, widening preserves both except
that converting longs to doubles can round different integers to the same
value and clears the distinct characteristic. Run
`bash tests/compare-runtime.sh --primitive-conversions` to compare all nine
conversions with OpenJDK.

Both overloads of `StreamSupport.intStream` and `StreamSupport.doubleStream`
accept application-defined primitive spliterators, directly or through a
supplier. The pipeline pulls values through the matching primitive consumer
and caches the source returned by the supplier. The stream retains the
parallel flag. Traversal currently runs sequentially.
Run `bash tests/compare-runtime.sh --primitive-support` to compare source
binding, short-circuit traversal, sized counts and exceptions with OpenJDK.

`Spliterators.AbstractSpliterator` supports application subclasses that supply
`tryAdvance`. Its default `trySplit` transfers successive batches to array
spliterators. [The comparison](../tests/fixtures/AbstractSplitProbe.java)
checks empty and singleton inputs, null elements, increasing batch sizes,
finite and unknown estimates, characteristics and traversal order.
The [primitive comparison](../tests/fixtures/PrimitiveAbstractSplitProbe.java)
covers subclasses of `AbstractIntSpliterator`, `AbstractLongSpliterator`
and `AbstractDoubleSpliterator`. The runtime preserves primitive values
in typed arrays and dispatches erased `trySplit` calls to overrides.
Run both with `tools/low-load bash tests/compare-runtime.sh --abstract-split`.

`Spliterators.iterator` adapts int, long and double spliterators to
`PrimitiveIterator`. Repeated `hasNext()` calls retain a prefetched value,
and `forEachRemaining` delivers it before draining the source. The iterator
methods on `IntStream`, `LongStream` and `DoubleStream` claim the pipeline
once and read elements lazily. Run
`bash tests/compare-runtime.sh --primitive-iterator` to compare primitive,
boxed and erased calls with OpenJDK.

`Spliterators.spliterator` and `spliteratorUnknownSize` also wrap primitive
iterators. A split pulls a batch into a primitive array. For sources of
unknown size, the Java 8, 11 and 17 profiles report the batch length,
while the Java 21 and 25 profiles propagate a decreasing size estimate.
The three primitive empty factories return reusable instances. Run
`bash tests/compare-runtime.sh --iterator-split` to compare traversal,
split sizes, characteristics and the public declarations of `Spliterators`.

`StringTokenizer` tracks its position and delimiter set across calls. It can
return delimiters as tokens, recognizes supplementary characters and unpaired
UTF-16 surrogates, and supports traversal through `Enumeration`.
ASCII delimiters use direct comparison or a bit set. Run
`bash tests/compare-runtime.sh --text-scan` to check tokenization and
literal string replacement, including Java 8 surrogate handling.
[StringTokenizer comparison](../tests/fixtures/StringTokenizerProbe.java)
· [String replacement comparison](../tests/fixtures/StringReplaceProbe.java)

The [diagnostic string comparison](../tests/fixtures/UtilDescriptionsProbe.java)
checks `Scanner.toString()` and `Calendar.toString()` across Java releases.
The [generator](../tools/util-descriptions.py) records scanner symbols and
zone transition metadata. Scanner formatting supports locale defaults and
explicit `latn`, `arab`, `arabext`, `deva` and `thai` numbering systems.
Other numbering systems use the locale's default diagnostic symbols.
The displayed position can differ after buffer compaction on large inputs.
Calendar formatting reads pending fields without triggering normalization.
Run `tools/low-load bash tests/compare-runtime.sh --util-descriptions`.

`Scanner` reads a string source with line iteration, regex delimiters, and
token lookahead. [The pattern comparison](../tests/compare-scanner-pattern.sh)
covers `hasNext` and `next` with strings and compiled patterns, Boolean
tokens, capture groups and `match()` after lookahead and failed matches.
[The streaming comparison](../tests/compare-scanner-stream.sh) exercises
incremental reads from `Readable` and `InputStream`, charset selection,
split delimiters and line endings, I/O failures and close propagation.
The [window comparison](../tests/fixtures/ScannerWindowProbe.java)
checks the position, limit and reuse of the buffer passed to a custom
`Readable`. The initial capacity is 1,024 UTF-16 units. A full buffer
discards consumed text or doubles when the current token fills the window.
[The file comparison](../tests/compare-scanner-files.sh) covers `File`, `Path`
and `ReadableByteChannel` inputs with default and named encodings and, since
Java 10, explicit `Charset` objects. File access uses WASI preopens. Malformed
UTF-8 is reported through `ioException()` for files and channels, while paths
use replacement decoding. For short reads, the default whitespace delimiter
and line scanner check incoming chunks until a possible boundary. Custom
regular expressions still require rechecking unfinished matches.
On profiles 21 and 25, `Pattern`, `Matcher` and `MatchResult` expose
unmodifiable `namedGroups()` maps. [The comparison](../tests/fixtures/RegexNamesProbe.java)
also exercises snapshots after a pattern change and the named accessors
on a custom match result.

[`Matcher.toString()`](../tests/fixtures/RegexMatcherTextProbe.java) reports
the current pattern, UTF-16 region bounds and last match. Group reads use
the input's `CharSequence.subSequence()`, so edits to a mutable input are
visible through the matcher. A previously captured `MatchResult` retains
its original text. Run `bash tests/compare-runtime.sh --regex-matcher-text`
to compare these cases against OpenJDK.

On profiles 11 and later, [functional replacements](../tests/fixtures/RegexFunctionProbe.java)
pass the live matcher to `replaceFirst` and `replaceAll` callbacks.
Replacement strings support numbered and named group references. Changing
the matcher during a callback can raise `ConcurrentModificationException`.

[The regex stream comparison](../tests/compare-regex-streams.sh) checks
lazy `Pattern.splitAsStream` on all profiles, including Java 8 handling
of empty and mutable input. Profiles 11 and later also support
`Matcher.results()` with match snapshots, regions, short-circuiting and
modification checks. Parallel modification timing remains unverified.

On profiles 11 and later, [the pipeline comparison](../tests/compare-scanner-pipeline.sh)
covers lazy `tokens()` and both `findAll` overloads, short-circuiting, close
propagation, stable match snapshots, empty matches and modification checks.
Parallel split sizes and internal implementation class names may differ.
[The search comparison](../tests/compare-scanner-find.sh) covers
`findWithinHorizon` and `findInLine` with strings and compiled patterns,
including lookaround at the search boundary, line terminators, incremental
input, and I/O failures.
[The skip comparison](../tests/compare-scanner-skip.sh) covers anchored
`skip(Pattern)` and `skip(String)`, including zero-width matches, greedy
patterns across reads, lookaround, failed matches and I/O failures.

[The numeric comparison](../tests/compare-scanner-number.sh) exercises
primitive integer and floating-point tokens, `BigInteger`, `BigDecimal`,
radix selection, US and German separators and retry after an overflow.
Numeric `match()` snapshots reconstruct the JDK's capture offsets only
on demand. The comparison checks all groups for signed and grouped integers,
decimals, exponents, hexadecimal floating-point values, NaN and infinity,
including saved results after a locale change or close. [Locale comparisons](../tests/compare-scanner-locales.sh)
cover eleven numeric inputs per available NumberFormat locale on each JDK.

`CharArrayWriter` supports reusable character buffers, an
independent array snapshot, and transfer to another `Writer`.
[Scanner comparison](../tests/fixtures/ScannerProbe.java)
· [CharArrayWriter comparison](../tests/fixtures/CharArrayWriterProbe.java)

`UUID` stores both 64-bit words in WasmGC. It supports the selected release's
string parsing, time-based field access, comparison, and generation of name-
based and random UUIDs. Native Rust handles standard UUID text with fixed-width
hex conversion and applies Java's parsing rules to other forms. The generation
factories use the platform OpenSSL runtime. Object streams preserve both words
and repeated references and interoperate with OpenJDK byte for byte.
[UUID comparison](../tests/fixtures/UuidProbe.java)
· [UUID object stream comparison](../tests/fixtures/UuidSerializationProbe.java)

`Base64` implements the standard, URL-safe, and MIME encodings for byte arrays,
strings, and `ByteBuffer`. The native Rust codec converts complete groups in
bulk and transfers byte arrays in contiguous ranges. Decoding preserves the
source buffer's position on failure and applies Java's partial-write rules to a
supplied destination array. When a destination is supplied, the runtime uses
at most 3 KiB of input and 4,224 bytes of output staging for encoding, plus
a 128-byte separator cache. Decoding uses 4 KiB of input and up to 3,075 bytes
of output staging, including for in-place decoding. Methods returning a new
array still stage the complete result in Rust. Run
`bash tests/compare-runtime.sh --base64-ranges` to compare both paths with
OpenJDK, including malformed input and padding across block boundaries.
Encoder and decoder wrappers process Java streams incrementally. The decoder
leaves the underlying bytes after terminal padding available to its caller.
[Base64 comparison](../tests/fixtures/Base64Probe.java)
· [Base64 stream comparison](../tests/fixtures/Base64StreamProbe.java)

`CopyOnWriteArrayList` publishes immutable snapshots for indexed and bulk
updates. Its iterators, spliterators, and streams traverse the snapshot they
captured. Cloning preserves the runtime subclass and gives the clone an
independent writer lock.
[Copy-on-write comparison](../tests/fixtures/CopyOnWriteArrayListProbe.java)

`CopyOnWriteArraySet` uses the same snapshot storage for traversal and
publishes additions through conditional insertion. Its iterators preserve
the order and membership of the captured snapshot.
[Copy-on-write set comparison](../tests/fixtures/CopyOnWriteArraySetProbe.java)

`ConcurrentMap` default updates use the implementation's conditional
`putIfAbsent`, `replace`, and `remove` methods. They retry after a competing
update when required. Default traversal skips invalidated entries, and
`replaceAll` delegates traversal through the implementation's `forEach`.
[`ConcurrentMap` defaults comparison](../tests/fixtures/ConcurrentMapDefaultsProbe.java)

`ConcurrentSkipListMap` provides comparator-ordered navigation and atomic
conditional updates. Its backed collection views support weakly consistent
ordered traversal.
[Concurrent sorted map comparison](../tests/fixtures/ConcurrentSortedMapProbe.java)

`PriorityBlockingQueue` uses a comparator-ordered heap in WasmGC. Waiting
consumers support timeouts and interruption, `drainTo` transfers in priority
order, and snapshot iterators remove by reference identity. Its spliterator
binds to a snapshot at first traversal or splitting.
[Priority blocking queue comparison](../tests/fixtures/PriorityBlockingQueueProbe.java)
· [Traversal comparison](../tests/fixtures/PriorityBlockingTraversalProbe.java)

`Collections.min` and `Collections.max` follow iterator order with natural or
comparator ordering. They preserve the first element in a tie.
[Collection extrema comparison](../tests/fixtures/CollectionsExtremaProbe.java)

`AtomicIntegerFieldUpdater`, `AtomicLongFieldUpdater` and
`AtomicReferenceFieldUpdater` operate on declared
volatile fields in the Java object. They check access against the factory
caller and retry function-based updates when another operation changes the
field.
[Integer field comparison](../tests/fixtures/IntegerFieldUpdaterProbe.java)
· [Long field comparison](../tests/fixtures/LongFieldUpdaterProbe.java)
· [Reference field comparison](../tests/compare-reference-field-updater.sh)

Reference updates compare object identity, including null. The probe also
checks the declared field type, invalid receiver and value types, and
a retry after the update function modifies the same field. The current
implementation relies on cooperative scheduling. These comparisons do
not establish atomicity between parallel host threads.

`Externalizable`, `ObjectInput`, `ObjectOutput`, `DataInput`, and `DataOutput`
are available as Java interfaces with their declared checked exceptions.
Calls dispatch to application implementations. Java object-stream formats
remain in progress.
[Object I/O interface comparison](../tests/fixtures/ObjectIoInterfacesProbe.java)

`ClassLoader.getResourceAsStream`, `getSystemResourceAsStream`, and
`Class.getResourceAsStream` read files embedded in the Wasm artifact.
Lookup uses the archive classpath and selected Java release. A Spring Boot
application loader checks its parent before the application and nested
libraries. Streams read their requested range directly from the embedded data.

On Java 11 and later, `InputStream.nullInputStream()` creates an empty stream
with its own closed state. It returns EOF without allocating a backing buffer.
[Empty input stream comparison](../tests/fixtures/NullInputProbe.java)

`ClassLoader.getResource`, `ClassLoader.getResources`, their static system
variants, and `Class.getResource` expose the same embedded resources as
`URL` objects. Enumeration includes every visible matching entry in lookup
order. Each `URL.openStream()` call opens a fresh stream for that entry.
The artifact supplies `jar:javawc:` addresses for its embedded resources.
On the class path, a directory stored in the ZIP central directory can be
looked up with or without the trailing slash. An exact file match takes
precedence within the same JAR release. A file path alone does not create resources
for its parent directories. In multi-release JARs, Java 11 can select a
versioned directory even when that release contains only directories.
Java 17 and 21 require a file somewhere in the same release. Java 25
retains the base directory while still selecting versioned files.

[Spring Boot Loader 4.2.0](../tests/compare-boot-versions.sh) selects a
versioned directory in a nested multi-release JAR when that release contains
a file anywhere in its tree, including on Java 25. A release containing
only directories is skipped. Class loader enumeration, direct JarFile
lookup and versionedStream use the same selection rule.

On Java 11 and later, `ClassLoader.resources(name)` checks the name immediately
and calls the loader's `getResources` when the stream needs its source.
Closing an unused stream skips the lookup. Querying the source spliterator's
characteristics or evaluating `limit(0).count()` triggers it. An `IOException`
during lookup becomes an `UncheckedIOException` with the original cause.
Run `bash tests/compare-runtime.sh --resource-streams` to compare
[lookup timing and failures](../tests/fixtures/ResourceStreamProbe.java) with OpenJDK.

For a JAR resource URL, `new URL(base, path)` resolves sibling entries,
parent directories and paths starting with `/` inside the same archive.
A fragment changes URL equality while `sameFile` still identifies the entry.
Missing entries raise `FileNotFoundException` even when the archive is
already cached. Run `bash tests/compare-runtime.sh --jar-relative-resources`
to compare two JARs containing the same resource names. The test moves
the original JARs away before running the Wasm artifact.

[JAR entry names](../tests/compare-jar-entry-names.sh) use lowercase
percent escapes per UTF-16 code unit. A literal plus sign stays intact.
For supplementary characters, the resource URL contains escaped surrogate
units. Opening it as a stream raises `IllegalArgumentException` during
UTF-8 decoding, as in OpenJDK.

On Java 9 and later, a JAR entry URL ending in the exact fragment
`#runtime` propagates the fragment to `JarURLConnection.getJarFileURL()`
and requests `JarFile.runtimeVersion()`. Explicit paths under
`META-INF/versions/` still name physical entries.

The compiler indexes deployment URLs and Spring Boot `nested:` aliases
in the packed resources. Lookup preserves the first class path match and
uses the resource block cache. Unmatched URLs still go through the mounted
file checks.

Within a Wasmtime store, cached connections to embedded and mounted JARs
share a Java `JarFile` for the same archive URL, resource identity and
WasmGC type. Each connection retains its own `JarEntry` even after close.
Its content length reflects edits to that entry alone. Asking for the entry
of an archive root connects and returns null. The root length is recorded
when the connection opens and remains available after the file closes.
The base and runtime views use separate cache keys. Closing
a shared file removes it from the cache. Each stream close checks the current
`useCaches` value. Disabling caching after opening a stream therefore
closes the underlying file on stream close, even for a shared file. The comparison in
`tests/compare-runtime.sh --jar-runtime-fragment` covers both sources,
missing entries, cache invalidation and reopening on Java 21 and 25.
On Linux, append `--measure` to check that the probe creates one native
artifact in an empty AOT cache and reuses it in a second process. The
dispatcher checks the Java class and Wasm type before taking a local
implementation, preserving overrides on subclasses from other loaders.

A JAR connection decodes consecutive percent escapes as strict UTF-8 when
the connection is created. A literal plus sign stays unchanged. Malformed
UTF-8 raises `IllegalArgumentException`. A truncated escape raises
`StringIndexOutOfBoundsException` on Java 8, `IndexOutOfBoundsException`
on Java 11 and 17, and `IllegalArgumentException` on Java 21 and 25.
The additional cases in `--jar-relative-resources` were compared on Java 21 and 25.
Recompile existing Wasm artifacts to use the new exception mapping.

An explicit class path lookup such as `META-INF/versions/17/config.txt`
uses the physical entry, even on Java 8 or without a `Multi-Release`
manifest attribute. These paths do not add class definitions to the
selected release. An explicitly requested `.class` resource uses the same
declaration-only representation and runtime binding as other class resources.
Run `bash tests/compare-runtime.sh --directory-resources` to compare both
JAR layouts and `bash tests/compare-runtime.sh --versioned-class-resource`
to exercise a custom loader calling `defineClass` on a versioned resource.
[Directory lookup comparison](../tests/fixtures/DirectoryResourceProbe.java) ·
[ClassLoader resource lookup](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ClassLoader.html#getResources(java.lang.String))

For embedded JARs, a class read through `JarURLConnection` or its `JarFile`
has the same declaration bytes as the class loader stream. The virtual
entry reports the size and CRC of those bytes and uses the ZIP stored method.
For signed classes, the runtime reconstructs the signed input from linkage
records so that digest verification still covers the original implementation.
Signer information becomes available after the entry stream is consumed.
Opening an ordinary file directly with `new JarFile(path)` still exposes its
on-disk contents. Run `bash tests/compare-runtime.sh --jar-class-resources`
and add `--signed` to check two copies of a signed dependency using `keytool`
and `jarsigner`. The test checks certificate visibility on each URL separately.

`URLClassLoader` resolves class and resource entries in embedded archives,
including the entry selected for a multi-release JAR. Its resource enumerations
retain a prefetched result when the loader closes. Closing the loader releases
cached JAR handles and their dependent streams. Already loaded classes
remain available through the same loader after it closes.
Run `bash tests/compare-runtime.sh --url-loader-close` to check resource
lookups and a second class load after retrieving the defining loader
from `Class.getClassLoader()`, followed by stream cleanup and repeated close.

For JARs added at runtime through a mounted `file:` URL, `URLClassLoader`
uses the target Java release and the runtime `jdk.util.jar` settings for
both class loading and resource lookup. Resource URLs identify the selected
physical entries. Ordinary `jar:` URLs retain their own cached view.
Run `tools/low-load bash tests/compare-loader-jar-view.sh` to compare
two JARs created after Wasm compilation with the selected OpenJDK.

Run `bash tests/compare-loader-file-close.sh` to compare file streams from
a directory on the manifest class path and an ordinary runtime file URL.
Both support marking and resetting. Closing the loader closes the streams
it opened via `getResourceAsStream`. A separate stream opened directly on
the resource URL or through the system loader remains readable.

For an embedded class path directory, `URL.openConnection()` uses file
connection semantics while retaining the synthetic deployment address.
The compiler records modification times and directory sizes. The reported
file size matches the embedded bytes, including declaration-only class files.
Successive calls to `getInputStream()` on one connection share a cursor.
Run `bash tests/compare-loader-file-connection.sh` to compare connection state,
metadata and streams after moving the original deployment out of the way.
The probe reopens URLs from their external form and resolves relative
references. Lookup decodes the path once and excludes the query and fragment.
The connection preserves the original URL. Missing entries and unmatched
parent segments raise `FileNotFoundException` when the stream is opened.

Run `bash tests/compare-loader-root.sh` to compare `URLClassLoader` searches
rooted at a subdirectory of an embedded manifest directory. The loader
resolves alternative path escapes and fragments before checking the search
boundary. A resource name containing a percent sign is still literal.
The probe compares enumeration counts and stream contents after the
original deployment has been moved.

Run `bash tests/compare-loader-directory-class.sh` to compare class definition
from a manifest directory, an escaped subdirectory and the application JAR's
manifest search path. The defining loader uses the selected directory URL as
the code source. Each loader defines a distinct class and runs its static
initializer once, even when the embedded class bodies are identical.

When class definition is reachable, the archive exports loader callbacks
for runtime-generated Wasm. The runtime resolves these functions once per
deployment instance and shares the table among its defining loaders.
It tracks each loader through a weak reference. Enumerations, resource URLs and
connections returned by these callbacks keep the association with the
originating archive. This lets a dynamically defined class call
`URL.openStream()`, `URL.openConnection()` and `URLConnection.getInputStream()`
after the original lookup returns. Recompile older Wasm artifacts to
include these exports.
[Embedded loader implementation](../src/wasm/bytecode/resource/url_loader.rs)

For calls through platform types, the runtime looks for public instance
methods exported by the receiver's Wasm image. Lookup follows the resolved
superclass chain and uses each declaring class's identity. This includes
generated bridges. The runtime caches each entry by receiver class and
call signature. The compiler retains implementations for concrete platform
parameters even when all instances come from the caller. The runtime
checks the argument's class before taking a local implementation, so an
override in the caller remains visible.

When compiling a dynamically loaded class, javawc also exports the most
specific public default method for calls through platform interfaces
already imported by linked Wasm modules. Calls discovered later and calls
without a matching export still use the separate dispatch compiler.
Run `bash tests/compare-runtime.sh --cross-image-default` to check both a
more specific application default and an inherited platform default. The
javawc run checks that the first calls add no Wasmtime compilation time.

Run `bash tests/compare-runtime.sh --cross-image-callback` to compare
inherited callbacks, primitive and reference arguments, nulls, byte array
mutation, a covariant return and exception propagation with OpenJDK.
The javawc run also measures compilation time across the first calls.

The `URLClassLoader` constructors that accept a `URLStreamHandlerFactory`
request a `jar` handler once per loader after validating the search path.
A null factory or a null handler selects the default behavior. A custom
handler parses matching entry URLs and can open their resource streams.
Class definition still reads the bytes from the original archive.
Run `bash tests/compare-runtime.sh --url-loader-handler` and
`bash tests/compare-runtime.sh --url-loader-class-handler` to compare these
callbacks with OpenJDK.

Both `URLClassLoader.newInstance` overloads support embedded JAR roots and
directories such as `jar:…!/META-INF/`. The one-argument factory delegates
to the system class loader. The two-argument factory accepts a parent or
`null` for bootstrap delegation. The Java 8, 11, 17, and 21 profiles return
`java.net.FactoryURLClassLoader`, while Java 25 returns `URLClassLoader`.
For a JAR directory URL, the loader resolves `.` and `..` before decoding
the directory path. A leading slash starts at the archive root. Search
roots are visited once each, so distinct roots can yield the same entry
more than once in `findResources`. Percent escapes in the requested name
are literal. For example, a directory
ending in `space%20+/` selects `space +/`, and a lookup for `literal%20.txt`
still targets a filename containing a percent sign.
Run `bash tests/compare-runtime.sh --url-loader-factory` to compare resource
lookup and loader behavior with OpenJDK.

Manifest expansion validates the URLs in each local JAR before adding
its classes or resources. An unknown protocol or a `jar:` URL missing
`!/` excludes that JAR and its outgoing links. Later siblings and valid
independent paths to its dependencies remain available. For a malformed
launch JAR, compilation reports an invalid manifest `Class-Path`.
The same checks apply to external JARs on the Spring Boot parent path
and in `PropertiesLauncher`. The compiler recognizes built-in URL
protocols and embeds only local files. It does not invoke application
URL handler providers during compilation.

For a loader rooted at an embedded JAR, lookup follows local manifest
`Class-Path` entries depth first. The compiler records links between
resolved archives so that an application can start a loader at a dependency
without inheriting unrelated siblings. Each enumeration tracks the roots
it has visited to handle cycles. `getURLs()` still lists only explicitly
supplied roots. Run `bash tests/compare-loader-manifest.sh` to compare
resource order and class initialization from a transitive dependency after
moving the deployment directory out of the way.

For a mounted `file:` JAR, the loader reads the main manifest attributes
at lookup time. It resolves local `Class-Path` URLs relative to each
referring JAR and searches dependencies before the next explicit root.
An absent entry in the referring JAR still triggers dependency lookup.
Run `tools/low-load bash tests/compare-mounted-manifest.sh` to check a folded
attribute, an escaped filename, a cycle, duplicate references, a missing
JAR and a malformed URL. The test also loads a class from a transitive
dependency created after compilation.

A mounted `file:` URL ending in a slash searches a guest directory,
whether passed to the loader directly or listed in a mounted JAR's
manifest. Resource lookup resolves dot segments within the directory,
treats percent signs in the requested name literally and checks existence
through the WASI mount. The directory URL is the code source of classes
defined there. Recompile the application to include this lookup path.
The mounted manifest test also compares the lifetimes of loader-owned
streams and streams opened independently from a resource URL.

When a search root is a directory listed in a manifest's `Class-Path`
or one of its embedded subdirectories, `URLClassLoader` resolves relative
names within that root. For example, a loader rooted at `settings/` can
read `nested/../shared.txt`. It skips `../outside.txt` and names starting
with `/`. This rule applies separately to each root in a mixed search path.
Run `bash tests/compare-runtime.sh --manifest-directory` to compare the
embedded results after moving the original directories and dependency JAR.

The runtime exposes the `Instrumentation` interface to application
implementations and proxies. `ClassDefinition` retains the supplied class
and byte array. VM agent attachment and live class redefinition remain
in progress.
[Instrumentation declarations](../tests/fixtures/InstrumentationProbe.java)
· [Proxy dispatch](../tests/fixtures/InstrumentationProxyProbe.java)

`ClassFileTransformer` exposes both transform methods on Java 11 and later.
The module-aware default method forwards to the loader-based overload. Java 8
exposes the single abstract transform method.
[Transformer comparison](../tests/fixtures/ClassFileTransformerProbe.java)
· [Module-aware transformer comparison](../tests/fixtures/ModuleClassFileTransformerProbe.java)

`JarURLConnection.getCertificates()` follows the connection's `getJarEntry()`
override. Unsigned entries and missing entries yield null. For signed archive
entries, certificates become available after the stream reaches EOF.
[JAR connection fields](../tests/fixtures/JarConnectionFieldsProbe.java)
· [Signed class resources](../tests/fixtures/JarClassResourceProbe.java)

Each new HTTP connection takes a snapshot of the redirect policy set with
`HttpURLConnection.setFollowRedirects`. Later changes affect future connections.
Application subclasses can change the request method and streaming options,
read the protected fields, and supply a status line through `getHeaderField(0)`.
A valid status line is used even if opening the input stream failed.
Numeric and date accessors on `URLConnection` consult overridden header lookups.
Missing and malformed values return the caller's default.
[HTTP subclasses](../tests/fixtures/HttpUrlDefaultsProbe.java)
· [Header conversions](../tests/fixtures/UrlHeaderValuesProbe.java)

HTTP and HTTPS URL connections expose response streams, indexed headers, and
connect and read timeouts. Opening an output stream with `setDoOutput(true)`
changes the default GET method to POST. Requests can buffer their body or
stream it with a fixed length or chunked encoding. A streaming request that
would need to replay its body after a redirect or authentication challenge
reports `HttpRetryException` and preserves the received status.
[Buffered uploads](../tests/fixtures/UrlConnectionOutputProbe.java)
· [Streaming uploads](../tests/fixtures/UrlConnectionStreamingProbe.java)
· [Streaming retries](../tests/fixtures/UrlConnectionRetryProbe.java)

Legacy HTTP and HTTPS connections answer server Basic challenges through the
default `Authenticator` or the authenticator set on a connection (Java 9+).
The callback receives the responding host, peer address, port, URL, and realm.
Successful credentials can be reused within the server's protection space,
including on a streaming request before the body is sent.
[Default authenticator](../tests/fixtures/UrlBasicAuthenticationProbe.java)
· [Connection authenticator](../tests/fixtures/UrlAuthenticatorInstanceProbe.java)

Custom class loaders search their parent before calling `findResource` or
`findResources`. `getResourceAsStream` uses the loader's `getResource`
implementation. Classes defined by a custom loader resolve relative resource
names against their package and delegate to that loader. `ClassLoader.resources`
starts the search when the stream is evaluated and wraps lookup failures in
`UncheckedIOException`. An unnamed module queries its own loader, including
the application loader of a Spring Boot deployment.

For a named archive, `Class.getResource*` and `Module.getResourceAsStream`
look up entries in the owning module. Package access uses the caller's module
and its `opens` grants, including `--add-opens`. A class loader can expose
`.class` entries, resources outside module packages, and resources in packages
the descriptor opens unconditionally.
For explicit directory entries in named JARs, a lookup without the trailing
slash resolves to the directory URL with the slash. An exact file takes
precedence. Directory aliases do not appear in `ModuleReader.list()`.

For a multi-release module, `ModuleReader.list()` exposes the effective names
for the target Java release. A direct lookup of a physical path such as
`META-INF/versions/21/opened/data.txt` still resolves that exact member, even
on a Java 17 target. Without the multi-release flag, those paths also appear
in the listing. The compiler shares the embedded data between the physical
path and the effective name while tracking package access for each lookup.
Run `bash tests/compare-module-resources.sh` to compare module access, loader
lookups, and reader enumeration after removing the JARs from their original
paths.
[Module resource lookup](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Module.html#getResourceAsStream(java.lang.String))

The compiler packs class-path and Servlet resources together in the
`javawc.resources.lz4.v1` custom section. The Rust runtime supplies both
the LZ4 HC level 9 encoder and the decoder. Individual resource blocks
are at most 256 KiB and stay uncompressed when small or incompressible.
The host shares identical content, expands the requested ranges on demand
and keeps up to 4 MiB of decoded blocks per runtime store. The older
passive data and class archive layouts remain readable.

`URL.getContent` delegates to the connection, including overrides in custom
URL handlers. For embedded binary entries the default handler returns an
input stream. The overload with a class array tests each type in order
and returns null if none match. A JAR root returns its `JarFile` through
the no-argument overload. Run `bash tests/compare-url-content.sh` to check
binary data, virtual class declarations, root access and custom connections.
Passing a Spring Boot loader JAR to the script also checks a binary
entry in a nested library under both BOOT-INF and WEB-INF.

`URLConnection.guessContentTypeFromName` uses a built-in set of common
extensions for the selected release. `guessContentTypeFromStream` reads
a 16-byte prefix on markable streams and resets the stream. Unrecognized
prefixes and unmarkable streams return null. The probe covers text, Java
classes, serialized objects, images and audio. A compound file signature
triggers additional reads of the FlashPix root directory identifier. The
stream position is restored on a match, mismatch or short read.

The first default `FileNameMap` lookup loads `content.types.user.table` via
the guest filesystem. A readable Properties file replaces the built-in
extension table, even when empty. Missing or unmounted files leave the
built-in mappings in place. This table is separate from NIO file type
detection.

The `text/plain` handler wraps the bytes in a `PlainTextInputStream`
extending `FilterInputStream`. An initial connection failure propagates.
An I/O failure inside the handler returns an error string subject to the
requested type filter. Run `bash tests/compare-url-content.sh --plain`
for custom connections and embedded resources. Use `--image` for image
producer and image selection, and `--audio` for `java.applet.AudioClip`.
The audio handler recognizes `audio/basic`, `audio/wav`, `audio/x-wav`,
`audio/aiff` and `audio/x-aiff`. Only Java 8 matches these names without
regard to case. The initial open propagates failures. The handler probes
up to 1024 bytes on its second open and returns a silent clip even if
initialization fails. It does not decode the entire stream or play audio.
`play()`, `loop()` and `stop()` are no-ops on the headless runtime.

Applications can replace the name lookup with `URLConnection.setFileNameMap`.
Java 8 returns a new wrapper for each call to `getFileNameMap`. Later
targets return the current map directly. For an embedded JAR entry,
`getContentType` first inspects a private stream, consults the name map
if the prefix is inconclusive and caches the result on the connection.
Run `bash tests/compare-url-content.sh --mime` to check this order with
misleading file extensions, custom maps and disabled JAR caching. Pass a
Spring Boot loader JAR after `--mime` to check both launcher layouts.
A missing entry in a nested archive under Spring Boot Loader 4.2 yields
`x-java/jar`. A regular JAR connection still consults the file name map
when the entry cannot be read.

`URLConnection.setContentHandlerFactory` accepts one non-null factory.
The factory receives the MIME type without parameters. The runtime calls
it again for each application handler lookup. It remembers stream
fallbacks by MIME type, including those selected before registration.
An embedded JAR entry with no recognized prefix or name mapping uses
`content/unknown`. Run `bash tests/compare-content-factory.sh`
to compare application handlers, typed overrides, exceptions and
resource access after removal of the original archive.

An embedded `JarURLConnection` reads the ZIP directory and entry ranges
through the same cache. Independent entry streams can seek without keeping
an expanded copy of the entire JAR. The compiler builds the root JAR view
from the open deployment reader. During compilation the rewritten root ZIP
spills to an automatically deleted file in the system temporary directory
once it exceeds 4 MiB. The same threshold applies independently to the
inflated input and rewritten output of each nested ZIP. Allow temporary
space for these files alongside the rewritten root. The packer reads nested
ZIPs through bounded views into their parent and processes ordinary data in
256 KiB blocks. The classpath packer reuses indexed library bytes by
physical ZIP entry and verifies the outer signature before rewriting them.
Split builds resolve owners by path or URL, falling back to a streaming
SHA-256 lookup. Individual classes, indexed dependency inputs and contiguous
resource requests can still require whole-member buffers. On Linux, run
`bash tests/measure-jar-range.sh` with GNU time to compare two streams on a
48 MiB stored entry against OpenJDK and measure peak RSS for compilation,
first execution and repeated execution.

The pack contains no input `.class` files or prebuilt virtual classfiles.
Platform classes use the runtime's declarations for the selected Java release.
Application classes use constant, member and attribute tables. Late linkage
and fresh class definitions may also require instruction and operand tables.
Those tables can reproduce implementation bytes in memory. Packaging does
not provide code confidentiality. Embedded libraries containing classes are
virtual archives, so their physical ZIP layout and whole-file digest can change.

Requests for archived `.class` entries return virtual classfiles. They keep the type
hierarchy, field and method declarations, generic signatures, and annotations.
The `JavawcRuntimeBinding` attribute identifies the linked declaration.
JavaWC executes the matching Rust runtime implementation or the compiled
application implementation. When dynamic class definition is reachable, an
application class's binding carries a SHA-256 digest into a private Wasm
section. Definition checks both the digest and the declaration before loading
the implementation. This also works for classes in nested libraries. Source
`.java` entries are excluded from the
resource index. Calls to `ClassLoader.loadClass` can resolve supplied runtime
types by name alongside classes in the embedded classpath. Built-in Jakarta
Servlet classes use the application's class loader for resource lookup.

The runtime also generates virtual `.class` files from its registered standard
type and member declarations for the selected Java release. Resource lookup
follows bootstrap, platform, and application loader visibility. On Java 11
and later, standard module class entries have `jrt:` URLs. Java 8 uses a
virtual runtime JAR address. The generated files carry the runtime binding
attribute and JVM descriptors for the registered members.
[JVM classfile format](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html)

Virtual class files and reflection share the registered generic field
signatures. For example, `Integer.TYPE` has the descriptor `Ljava/lang/Class;`
and the generic type `Class<Integer>`. Run
`bash tests/compare-runtime.sh --platform-signatures` with JDK 25 on PATH.
The test reads class resources from the reference VM and Wasmtime, then
parses each on the host to compare the public and protected declarations
of `ClassLoader` and selected fields of the primitive wrappers, `String`
and `ZoneId`. It also checks `Field.getGenericType()` and
`Field.getAnnotatedType().getType()` against the reference VM.

On Java 11 and later, the default `ClassLoader.findClass(moduleName, name)`
returns null for a named module. A null module name delegates to the loader's
one-argument `findClass`. Only `ClassNotFoundException` and its subclasses
become null results. The default `findLibrary` returns null. Applications can
override it, but a returned path does not enable native library loading.
Run `bash tests/compare-runtime.sh --loader-hooks` to compare these callbacks
and `--loader-api` to compare the public and protected methods declared by
`ClassLoader`, including generic types and declared exceptions.

The default `ClassLoader.loadClass` holds the monitor returned by
`getClassLoadingLock` throughout delegation. Ordinary loaders lock the
loader instance. Registered parallel-capable loaders use a separate lock for
each binary class name. The runtime records successful `Class.forName`
lookups for the initiating loader and exposes them through `findLoadedClass`.
The runtime rejects a primitive mirror returned by a custom loader even
when its name matches the request. It checks the 65,535-byte modified
UTF-8 limit on the complete binary name or array descriptor before calling
the loader. Oversized names use the diagnostic format of the selected
Java release. Run `tools/low-load bash tests/compare-runtime.sh --loader-names`
to compare [loader callbacks and names](../tests/fixtures/LoaderNamesProbe.java),
[array mirrors and initialization](../tests/fixtures/ClassForNameProbe.java)
and [loading locks](../tests/fixtures/ClassLoaderLockProbe.java).

A custom loader delegates to its parent's protected `loadClass(name, false)`.
If the parent returns `null` or throws `ClassNotFoundException`, the child
calls its own `findClass` with the loading lock held. Other failures propagate.
For `Class.forName`, a bootstrap lookup failure preserves the complete JVM
array name and uses slashes in the internal class name. A Java loader's own
exception retains its original message and stack trace. Run
`bash tests/compare-runtime.sh --loader-delegation` to compare
[parent and child callbacks](../tests/fixtures/LoaderDelegationProbe.java)
and [lookup failures](../tests/fixtures/LoaderTraceProbe.java) with OpenJDK.

When an archive contains a requested class but lacks a required superclass
or interface, runtime lookup raises `NoClassDefFoundError`. The cause is the
defining loader's `ClassNotFoundException`. Both traces preserve the active
class definitions and any delegation to the parent loader. Run
`bash tests/compare-runtime-linkage.sh` for an ordinary JAR or supply a
Spring Boot loader JAR as the first argument to include nested and
parent-loaded classes. The probe takes class names from command-line
arguments after the application has started.

The JVM caches failures when resolving symbolic references in a class's
constant pool. A later use creates a fresh error with the stack trace of
the current call site. Java 8 and 11 omit the loader cause on replay.
Java 17, 21 and 25 reconstruct the cause with the current stack. Run
`bash tests/compare-runtime-linkage.sh --symbolic` with an optional Boot
loader JAR to compare repeated bytecode references with OpenJDK.

### Class loading and modules

The byte-array and `ByteBuffer` overloads of `ClassLoader.defineClass` read the
supplied class file and create a class with its defining loader's identity.
The byte-array overload checks the binary name and prohibited packages
before rejecting a null array or an invalid byte range. Invalid ranges
throw `ArrayIndexOutOfBoundsException`. Java 11 and later include the
requested range and array length unless the requested length is negative.
Recompile existing archives to pick up the revised exception order.
[Compare class definition inputs](../tests/compare-define-input.sh) with
the reference JDK, including sliced heap and direct buffers.

`Class.forName` can retrieve and initialize a class defined this way. Wasmtime
loads a Wasm image on demand using the class bytes and its resolved hierarchy.
The hierarchy can include classes compiled into the application Wasm and
classes defined at runtime. Related images share static fields and class
initialization state per defining loader. Instances cross those images as
WasmGC references, including arguments typed as their superclass. Virtual
calls select the receiver's implementation, and Java handlers catch the
original throwable across images. The dynamic compiler also asks the
referencing class's defining loader to resolve dependencies outside the
inheritance hierarchy. Resolved classes retain their mirrors and static
state. Class initialization follows the resulting bytecode operations. A
linkage error raised by the loader during compilation can be rethrown at the
bytecode instruction that references the failed class.

The linker can use two definitions of the same binary name in one dynamic Wasm
image. It resolves each reference through the defining loader of the class that
contains it. Java class names and exported JVM descriptors keep their original
spelling. When a dynamic image creates a reference array for a linked class,
the runtime carries the array's class mirror into the receiving image.

An imported reference-valued static field retains the concrete Java type
of its value in both directions. The runtime identifies the class on the
first transfer, including when the consumer uses reflection. If a loader
resolves an archive class after the consumer was compiled, reflection
uses the resolved mirror to fetch fields, methods and constructors on
demand. Local static accesses and primitive fields require no transfer call.

While a reflective call is active, the runtime keeps its declaring class
reachable. The caller can release its last reference to the class without
invalidating a later access check in the callee. The runtime releases
this temporary root when the host call returns. See the
[archive member comparison](../tests/fixtures/DefinedArchiveMemberProbe.java).
See the [cross-loader comparison](../tests/fixtures/DefinedStaticReferenceProbe.java)
and [JDBC proxy comparison](../tests/fixtures/RowSetConnectionProbe.java).

Method and field resolution in dynamic images looks up members by their JVM
names and descriptors. When a reference crosses defining loaders, the runtime
requires the types in its descriptor to agree across those loaders. It retains
that constraint for future class loads. A conflicting resolution or class
definition throws `LinkageError` before it can change the affected binding.

Class preparation imposes the same constraints on declared overrides and on
inherited implementations selected for interface methods. The runtime checks
these constraints before reflective member lookup or class initialization.
Successful preparation leaves static initializers pending.

`SecureClassLoader.defineClass` also accepts a
`CodeSource` and reuses the corresponding protection domain within its
defining loader.
[ClassLoader](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ClassLoader.html)
· [Runtime-defined hierarchy comparison](../tests/fixtures/DefinedHierarchyProbe.java)
· [Application and runtime-defined hierarchy comparison](../tests/fixtures/LinkedHierarchyProbe.java)
· [Symbolic dependency comparison](../tests/fixtures/LinkedDependencyProbe.java)
· [Same-name class loader comparison](../tests/fixtures/LoaderCollisionProbe.java)

For the symbolic dependency fixture, package `LinkedDependencyProbe` and its
nested classes normally. Store the compiled `LinkedDependencyProvider` and
`LinkedDependencyPeer` classes as `.bin` resources at the JAR root. Omit
`LinkedDependencyAbsent.class` and `LinkedDependencyRejected.class` so the
fixture exercises both missing classes and errors raised by the loader.

For the same-name fixture, package `LoaderCollisionProbe` and its nested
classes normally. Include `LoaderCollisionValue.class` and
`LoaderConstraintDefaultBase.class` as both class entries and `.bin` resources.
Store `LoaderCollisionModule` and all other `LoaderConstraint*` classes as
`.bin` resources at the JAR root.

The binary runtime indexes `META-INF/services` from the application and its
libraries in class-loader search order. `ServiceLoader.load` uses the
thread context loader by default and also accepts an explicit class loader.
Classpath providers are initialized and constructed on demand. Iterators
share the instantiated providers. On Java 11 and later,
`ServiceLoader.stream()` exposes provider types without initializing or
constructing the providers. The stream shares a separate cache of provider
descriptors, and each `Provider.get()` call constructs an instance.
`reload()` clears both caches. Configuration and provider errors surface as
`ServiceConfigurationError`.

When the selected loader is a `URLClassLoader`, service discovery reads
`META-INF/services` resources through that loader as iteration advances.
This includes JARs mounted after compilation. It retains the loader selected
at `load` time, ignores duplicate provider names and clears discovery state
on `reload()`. Run `tools/low-load bash tests/compare-mounted-services.sh`
to compare explicit and thread context loaders, lazy initialization, cached
instances and provider streams. The test uses a platform service interface
and a provider with a public no-argument constructor.

Run `tools/low-load bash tests/compare-service-constructors.sh` to compare
providers packaged with the application and providers in a mounted JAR.
On Java 11 and later, descriptor lookup checks for a public no-argument
constructor without initializing the provider class. A missing or private
constructor causes a `ServiceConfigurationError` with a `NoSuchMethodException`
as its cause. Java 8 checks at instantiation and distinguishes missing
constructors from inaccessible ones. If a constructor throws, the original
exception remains available through `getCause()`.

Malformed service entries report the configuration URL and line number.
Java 8 surfaces syntax errors in `hasNext()`. Later targets defer them to
`next()` and remember names preceding an invalid line for duplicate
suppression. Iteration can continue with the next configuration file.
The test also checks missing classes, incompatible types and the exclusion
of named-module classes listed in classpath configuration files on Java 11
and later.

For a `URLClassLoader`, the runtime searches providers declared by visible
boot-layer modules before reading classpath configurations. It follows the
parent chain to determine which module providers the loader can see. The
classpath search includes parent resources through `getResources()`.
Run `tools/low-load bash tests/compare-mixed-services.sh` to compare an
explicit module that declares a constructor and a static provider factory
with a JAR created after compilation. The test covers a system parent, an
intermediate URL loader, a platform parent and a null parent. It enumerates
the descriptor stream first, then iterates instances and reloads the service.

On Java 11 and later, `--module-path` launches an ordinary JAR with a manifest
`Main-Class` as a named module. The path accepts JARs and directories of
JARs. An empty path launches a self-contained JAR as a module. JARs with
`module-info.class` are explicit modules. Other JARs become automatic modules
whose names come from `Automatic-Module-Name` or the JAR file name. Resolving
one automatic module brings the other automatic modules on the path into the
deployment. The first path entry defining a module takes precedence.

JavaWC binds providers for the `uses` declarations of resolved modules.
`ServiceLoader` uses the order in each `provides` declaration and lazily
invokes the public constructor or the static `provider()` factory.
`Provider.type()` for a factory is its declared return type. An automatic
module gets its provider declarations from `META-INF/services` and uses
public constructors. `Class.getModule()` exposes the archive module's name.
Direct `ServiceLoader.load` calls check access to the service type and enforce
`uses` in explicit archive modules. `ServiceLoader.load(ModuleLayer, Class)`
searches named providers in the selected boot layer. The empty layer returns
an empty loader. The boot layer includes the Rust `JavaCompiler` provider
when `jdk.compiler` is resolved.

When application bytecode links a type in another archive or system module,
JavaWC checks module readability and the target package's exports and opens.
Readability follows transitive dependencies, includes static dependencies
when they are resolved, and applies the automatic-module rules. For system
modules, JavaWC uses the selected Java release's module descriptors and
default boot configuration. A type in an unresolved system module is also
unavailable to `Class.forName`. A resolved type whose module or package is
inaccessible produces `IllegalAccessError` at the Java operation.

The running module graph accepts `Module.addReads`, `addExports`, `addOpens`
and `addUses`. Grants belong to the current store and preserve the identity
of unnamed modules from different class loaders. They do not modify the
original module descriptor. A qualified open also permits reflective access
and resource lookup by the target module. A module that receives an open
can delegate it. Run `bash tests/compare-module-updates.sh` to compare the
same application and library JARs under OpenJDK and Wasmtime.

For public classes in another named module, a bytecode reference that
needs an additional read or export checks the live graph at first use.
The result belongs to the referring class and its constant pool entry.
A failed resolution still fails after a grant. Another class resolving
the same target for the first time can succeed. Casting a null reference
does not trigger resolution. Run `bash tests/compare-module-linkage.sh`
to compare direct calls, construction, fields, arrays, casts, method and
field handle constants, and initialization order. The test also compares
method and constructor references, method type descriptors with array
parameters, and dynamic constants with application-defined bootstraps.
A method type and a class literal for the same class have independent
resolution results. Bootstrap arguments that reuse the same constant pool
entry share its result with bytecode loads.
Superclass and superinterface checks during class definition still use the
deployment graph. Dynamic module layers and
providers defined at run time remain in progress.

```sh
javawc-cli compile --module-path modules app.jar -o app.wasm
javawc-cli run --module-path modules app.jar
```

`compile` and `run` accept `--add-modules MODULES`, `--add-reads MODULE=TARGETS`,
`--add-exports MODULE/PACKAGE=TARGETS`, and `--add-opens MODULE/PACKAGE=TARGETS`.
Use comma-separated targets and `ALL-UNNAMED` where appropriate. Additional
roots support `ALL-DEFAULT`, `ALL-SYSTEM`, and `ALL-MODULE-PATH`. Pass these
options when converting the archive to Wasm. `setAccessible(boolean)` and
`trySetAccessible` check whether the caller can suppress member access checks.
Opening a package also permits reflective access to its non-public members.

For executable JARs and Spring Boot JARs and WARs, Java 11 and later
profiles also read `Add-Exports` and `Add-Opens` from the outer manifest.
Each attribute takes space-separated `module/package` pairs and grants
access to all unnamed modules. For example, `Add-Opens: java.base/java.util.concurrent.atomic`
allows deep reflection on atomic classes. Unknown pairs are ignored.
These grants combine with command-line options. Dependency manifests
and named module launches do not supply these grants.
Run `bash tests/compare-manifest-access.sh` for a comparison with OpenJDK.
Pass a Spring Boot 4 loader JAR as the first argument to include both
`JarLauncher` and `WarLauncher`.

The Java 17 and later profiles accept `--enable-native-access` with a
comma-separated list of module names or `ALL-UNNAMED` during archive
conversion. `Module.isNativeAccessEnabled()` reports the resulting flags on
Java 21 (preview) and 25. The Java 25 launcher also reads
`Enable-Native-Access: ALL-UNNAMED` from an executable archive's main
manifest. Any other value stops the launch before application initialization.
A named module launch ignores this attribute. These settings affect Java
module metadata only. The runtime continues to use its existing Rust
bindings and does not load arbitrary JNI libraries.
Run `bash tests/compare-native-access.sh` to compare the resolved boot layer
with OpenJDK. Use `--transfer` to check a class defined after startup.

`Module.canRead`, `canUse`, `isExported`, and `isOpen` report the resolved
module relationships and launcher overrides. Package checks distinguish
unqualified declarations from access granted to a particular module or to
unnamed modules. A class defined with `Lookup.defineClass` consults the
application's resolved grants when it queries a module passed from another
Wasm instance. Run `bash tests/compare-module-access-transfer.sh` to check
readability, service uses, exports and opens in class-path and named-module launches.

Shared-runtime applications store the required module relationships once
in the LZ4-compressed `javawc.module-graph.lz4.v1` Wasm custom section.
Applications that define classes at runtime retain all three tables so
later classes can query them. Generated adapters reuse the original graph.
The runtime can also read the older separate JSON sections. Run
`bash tests/measure-module-access.sh` to verify output and report Wasm
sizes. Pass two CLI executable paths to compare compiler builds.

Named-module package membership includes packages recorded
in the JAR's `ModulePackages` attribute, including packages with resources
and no classes.

`Class.getPackage()` returns a shared `Package` object for classes linked to
the same runtime package. Its annotation queries read the selected
`package-info.class` from the class path or the named module. A named
archive module reads declaration annotations from `module-info.class`.
Both objects expose annotations through `AnnotatedElement`, including
repeated annotations. Annotations on system modules remain in progress.
[Package](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Package.html)
· [Module](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Module.html)

`ClassLoader.definePackage` registers explicit package metadata with the
defining loader. Loaded archive classes and classes defined through
`defineClass` share the same loader registry with `Class.getPackage()`.
On Java 11 and later, `defineClass` also registers packages that have no
explicit definition. `getDefinedPackage` and `getDefinedPackages` query
that loader, and the protected `getPackage` and `getPackages` methods search the
parent chain. `Package.getPackage` and `Package.getPackages` start that search
with the defining loader of the Java caller, including reflective calls and
method references in compiled archives. Annotations on packages defined by
runtime-loaded classes remain in progress.
[ClassLoader package APIs](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ClassLoader.html#definePackage(java.lang.String,java.lang.String,java.lang.String,java.lang.String,java.lang.String,java.lang.String,java.lang.String,java.net.URL))

On Java 11 and later, `Class.getPackageName()` returns the interned package
name from the class mirror. Arrays use the element type's package, primitive
types and `void` use `java.lang`, and the unnamed package uses the empty
string. The same representation serves classes defined through `defineClass`
and their arrays.
[Class.getPackageName](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#getPackageName())

For an unnamed-module package, `Package` obtains version information and
sealing from its defining archive. A package-specific manifest section
overrides individual main-section attributes. `isCompatibleWith` compares
dotted specification versions, and `isSealed(URL)` uses the package's code
source. For split packages, the loader keeps the metadata of the
first package definition. A sealed package rejects classes from a different
code source. Named archive modules use their module location for sealing.

The Java 8 profile supplies specification version `1.8` for built-in
`java.*` packages. Implementation vendor and version identify the JavaWC
profile. On modular releases, `ClassLoader.definePackage` interns the
package name. Run `tools/low-load bash tests/compare-runtime.sh --package-profile`
to compare package metadata, name identity and version checks. On Java 11
and later, this also checks null, empty and whitespace names for
`ClassLoader` and `URLClassLoader`.

For archive classes, sealing checks cover the superclass and inherited
interfaces before static initialization starts. A rejected load throws
`SecurityException` again on retry. Loading a marker interface during
this check does not run its initializer. Run
[`bash tests/compare-package-hierarchy.sh`](../tests/compare-package-hierarchy.sh)
to compare direct construction with `Class.forName` calls that enable or
defer initialization. The same probe checks missing dependencies, array
creation, casts and `instanceof`. Null operands skip package registration
for type checks. Reference arrays resolve their component hierarchy before
the negative-length check without initializing the component class.

Run `bash tests/compare-loader-package.sh` to compare split packages in both
load orders. With the JDK URL handler, a URL pointing inside a JAR directory
is itself the code source.
The outer manifest supplies neither attributes nor sealing for this search
root. For the default handler, Java 11 and later treat a URL ending at
`!/` as the archive itself, including its manifest class path. Java 8
treats that URL as a directory.

With Spring Boot Loader 4.2.0, a nested library cannot retroactively seal
a package that the application loader has already defined as unsealed.
For directories on `PropertiesLauncher`'s `loader.path`, package attributes
come from the enclosing archive. For example, `tools.jar!/probe` uses
the main attributes and package sections of `tools.jar`. The directory
remains the code source for sealing checks. An archive without a manifest
supplies no package attributes. The [nested path comparison](../tests/compare-boot-nested-paths.sh)
also loads a second class in that package from the application classes directory.
The system loader and external file URLs retain the JDK's sealing checks.
With a mixed `loader.path`, the loader may define a package from the manifest
of a nested copy of a class before loading the class from an external file.
Run [`bash tests/compare-boot-packages.sh /path/to/spring-boot-loader.jar`](../tests/compare-boot-packages.sh)
to compare load order, metadata, sealing errors, repeated loads and
static initialization.
[JAR package sealing](https://docs.oracle.com/en/java/javase/25/docs/specs/jar/jar.html#package-sealing)

[ModuleLayer.Controller](../tests/compare-module-controller.sh) supports
child layers whose module roots resolve entirely through the parent
configurations. The runtime snapshots the ordered parents and checks
module ownership before controller changes. Defining additional named
modules, searching external module paths and granting native access at
runtime remain pending.

`ModuleLayer.boot()` exposes the resolved modules and their defining class
loaders through `modules`, `findModule`, and `findLoader`. Lookups return the
same `Module` objects as `Class.getModule()`. The boot layer has
`ModuleLayer.empty()` as its parent. `ModuleLayer.configuration()` exposes the
resolved modules as `ResolvedModule` objects and shows the readability graph
produced by resolution. Launch options such as `--add-reads` apply to the
live `Module` objects. A resolved module's reference shares its descriptor
with `Module.getDescriptor()` and reports a `jrt:` location for a system module
or a `javawc:` URI for an embedded archive. Descriptors expose module names,
flags for open and automatic modules, packages, and service uses. Dynamic
resolution and additional descriptor methods are in progress.
[Java ModuleLayer](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ModuleLayer.html)
· [Java Configuration](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/module/Configuration.html)

[`ModuleFinder.compose`](../tests/fixtures/ModuleCompositionProbe.java) snapshots
the supplied finders in order. It caches successful name lookups, retries
misses, and retains the first reference for each module name. The immutable
result of `findAll()` is cached after all finders succeed. Application
finders can participate without installing modules into a new layer.

`ModuleFinder.ofSystem()` exposes the system module descriptors for the
target release, including modules outside the boot layer. Its `find` and
`findAll` methods share module references with the resolved graph.
[System module lookup comparison](../tests/fixtures/ModuleFinderProbe.java)

`ModuleReference.open()` opens a reader for an embedded named module or a
resolved system module. `ModuleReader` locates and lists entries in the module, opens
input streams, and returns independent `ByteBuffer` values. The reader uses
the target release's multi-release JAR view and serves declaration-only
virtual `.class` files. Resource URIs can be converted back to URLs for opening
the same embedded entries. System modules expose virtual `.class` entries
for registered Rust runtime types and a `module-info.class` generated from
the selected release's module metadata. The descriptor preserves versions,
modifiers, dependencies, packages, exports, opens, and service declarations.
Non-class system resources and general URL handlers are in progress.
[Java ModuleReader](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/module/ModuleReader.html)
· [JVM module attributes](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.25)

`ModuleDescriptor.read` accepts an `InputStream` or `ByteBuffer`, with an
optional package supplier for descriptors without a `ModulePackages`
attribute. The Rust parser creates descriptors for both system modules and
application-supplied bytes. Parsed descriptors expose the name, version
string, main class, package list, service uses, and open-module status. Both
parsed and resolved descriptors expose their dependency, export, open, and
provider declarations as immutable collections of typed Java objects. The
runtime supports directive modifiers, qualified targets, provider order,
and parsed `ModuleDescriptor.Version` values. On Java 21 and later,
`accessFlags()` exposes the JVM flags of descriptors, requirements, exports,
and opens. `AccessFlag` and `ClassFileFormatVersion` apply the selected
release's classfile flag definitions. [Descriptor builders](../tests/fixtures/ModuleBuilderProbe.java)
create independent snapshots of the builder's collections. The
[descriptor text comparison](../tests/fixtures/ModuleTextProbe.java) checks
names, versions, modifiers and individual directives.
[Java ModuleDescriptor](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/module/ModuleDescriptor.html)
· [Java AccessFlag](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AccessFlag.html)

```sh
javawc-cli compile --module-path modules --add-opens library/library.internal=app app.jar -o app.wasm
```

[Java ModuleFinder](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/module/ModuleFinder.html)
· [Java ServiceLoader](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ServiceLoader.html)

`Class` can look up and enumerate methods, constructors, and fields for linked
application classes and supported runtime classes. `Method.invoke` and
`Constructor.newInstance` call the same WasmGC bodies used by ordinary Java
calls, including the Rust-provided bodies of built-in classes. `Field` reads
and writes the same object fields and static storage as ordinary Java code.
`Class.getModifiers()` exposes classfile access flags for linked and
runtime-defined classes, including nested classes. `Modifier` provides the
predicates, masks, and text formatting used by reflection clients.
[Class modifier comparison](../tests/fixtures/ClassModifiersProbe.java)

For linked application classes, reflection resolves the erased types of
the requested group of declarations. A missing application type in one
public method can make a search for another public method fail with
`NoClassDefFoundError` caused by `ClassNotFoundException`. A public search
can still succeed when only private members reference missing types.
Field, method and constructor lookups resolve independently. Run
`bash tests/compare-runtime.sh --reflect-linkage` to compare exception
messages, causes, inherited lookup and generic type erasure with OpenJDK.
Run `bash tests/compare-runtime.sh --defined-reflect-linkage` for the same
lookups on classes defined by a separate loader from embedded resource
bytes. Constructor lookup resolves the visible constructors before matching
parameter class identities. Declared exceptions use the declaring class's
constant pool, so repeated failures follow the selected Java release's
rules for retaining the original cause.

For public method lookup, Java 8 accepts a matching superclass result
before checking interfaces introduced by a subclass. Java 11 and later
also examine those interfaces. A declaration in the requested class
itself ends the search in either case. The linkage comparisons include
missing types on different inheritance paths to check which failure the
caller sees.

Run `bash tests/compare-runtime.sh --reflection-cache` to exercise a class
literal and a constructor's declared exception that refer to the same
constant pool entry. The probe defines the missing type after the first
failure and checks that the cached failure remains local to its defining
class. It also checks constructor parameter identity across three loaders.

For a member class literal with a known definition in the same archive
loader, the compiler narrows the reflection search to that class and the
relevant ancestors. The runtime still resolves the class constant on use.
Run `bash tests/compare-runtime.sh --reflect-initialization` to compare
inherited member lookup, missing member classes, and initialization order
when an invocation has a null receiver or invalid arguments. The tests
also compare exception and cause types across the five Java profiles.
For failures during reflective class initialization, the stack trace
includes the accessor creation or native invocation frames for the
selected JDK. Source file and line information follows the OpenJDK
builds used for comparison and can vary across JDK updates.
Run `bash tests/compare-runtime.sh --reflect-validation` to compare argument
counts and receiver checks for `Method.invoke` and constructor argument
counts for `Constructor.newInstance`. Java 25 reports both receiver types
on a mismatch. Java 21 uses a fixed message. A null receiver can fail
during access checks or in the accessor after `setAccessible(true)`.
The probe also compares wrapper and cause traces when the target itself
throws `ClassCastException` or `NullPointerException`.

On Java 21 and 25, failed argument conversions produce
`IllegalArgumentException`. Both accessors retain a null unboxing failure
as the cause. For incompatible non-null arguments, the constructor accessor
retains the cast failure and the method accessor omits it. The comparison
covers null unboxing for all eight primitive types, widening conversions,
rejected narrowing conversions and incompatible reference arguments.

For classes loaded through `MethodHandles.Lookup.defineClass`, the Java 21
and 25 profiles use the same checks for argument counts, receiver types
and primitive conversions. Reference arguments are checked against the
parameter class resolved by the defining loader. Run
`bash tests/compare-defined-validation.sh` to compare the same JAR on
OpenJDK and Wasmtime, including the cause chain and each stack frame.
The runtime registers source locations from dynamically compiled Wasm
modules so a trace can span a runtime-defined method or constructor and
its caller in the original archive. When the target rethrows an exception
supplied by the caller, the reflection wrapper preserves the original
object and its trace.

Run `bash tests/compare-defined-validation.sh --initialization` to check
failed initialization through `Method.invoke`, `Constructor.newInstance`
and `Class.forName`. The runtime passes the original initialization error
across the Wasm module boundary. A later use of the erroneous class raises
`NoClassDefFoundError` with the saved initialization failure. The probe
checks the messages and stack frames of the first failure and subsequent
attempts. Initialization failure takes precedence over an incorrect
argument count or type.

Run `bash tests/compare-defined-validation.sh --order` with one or more
Java executable paths to compare the same Java 8 JAR across releases.
The [probe](../tests/fixtures/DefinedAccessorOrderProbe.java) loads
three classes from binary resources through a custom class loader.
Java 8 initializes the declaring class before checking a null receiver.
Java 11, 17, 21 and 25 reject a null receiver first unless the caller
suppresses access checks. All five releases initialize the declaring
class before validating reflective method and constructor arguments.
The probe compares initialization side effects, exception types and
successful retries. It does not compare stack traces.

Run `bash tests/compare-defined-validation.sh --field-order` to compare
[reflective field access](../tests/fixtures/DefinedFieldOrderProbe.java)
on classes defined by a custom loader. Java 8, 11 and 17 leave the declaring
class uninitialized when an instance field has an invalid receiver.
Java 21 and 25 initialize the class after access checks and before the
accessor validates the receiver. An ordinary null receiver fails the
access check first. Suppressing access checks defers the null check until
after initialization. The probe also reads and writes a valid instance,
checks the cause of a failed initializer and retries through static fields.

Run `bash tests/compare-defined-validation.sh --construction` to compare
[constructor rejection](../tests/fixtures/DefinedConstructionProbe.java)
for archive classes and the same class files defined by a custom loader.
After access checks, `Constructor.newInstance` rejects abstract classes
with `InstantiationException` and enums with `IllegalArgumentException`
even when the arguments have the wrong count or type. The probe compares
exception names and messages and detects any class initializer output.

If several arguments are invalid, javawc checks them in declaration order.
OpenJDK can report a different conversion first. The [argument order
probe](../tests/fixtures/ReflectOrderProbe.java) also produced different
first failures on OpenJDK 21 and 25 for the same four-argument call.

The constructor trace probe compares the cause chain and every frame
when a constructor throws a checked exception or an `IllegalStateException`.
`Constructor.newInstance` wraps the target failure in `InvocationTargetException`.
`Class.newInstance` propagates the original failure and records the
caller path through `Class`. The probe also covers nested construction and
calls through `Method.invoke` on OpenJDK 21 and 25.

The compiler uses known receiver classes to narrow the implicit
constructor lookup in `Class.newInstance()`. Unknown receivers keep dynamic
class selection. The linker can still restrict invocation adapters to
no-argument constructors. JAAS, Jakarta Authentication, JSON-P and Servlet
use the same optimization when they instantiate classes without arguments.
Additional reflective calls retain the overloads they require.
This can include constructors that reference
CDI request scopes. Command archives link the same request-context imports
as HTTP deployments. Their manual scopes are keyed by Java thread and
their container-managed scope is inactive. Run
`tools/low-load bash tests/compare-runtime.sh --archive-constructors` to compare
application and platform constructor lookup, initialization order and changes
to the caller's arrays. The probes also check that an unused overload is
omitted and a separately requested integer constructor remains callable.

For `Class.getConstructor`, `getDeclaredConstructor`, `getMethod` and
`getDeclaredMethod`, the compiler recognizes fresh parameter arrays filled
with class literals or primitive
wrapper `TYPE` fields immediately before the lookup in the same basic block.
It uses the ordered parameter descriptors even when the receiver class is
selected at runtime. The lookup still checks class loader identity and access.
Mutable parameter arrays retain general lookup.

For a fresh local `Class[]` initialized with up to 32 class literals, the
compiler can restrict reflective lookup to the classes stored in the array.
It can also follow `Class.getName()` into `Class.forName()`, including local
`String[]` initializers that mix class names and string literals. It retains
the actual class loading and initialization operations. An unknown producer,
a write after initialization or an escaping alias disables the array bound.

For a known list mixing installed and optional classes, the linker retains
the constructors of the installed candidates. A name absent from the archive
still goes through the initiating loader's runtime lookup. The compiler
cannot infer a complete set of binary names from the installed subset.
`bash tests/compare-optional-plugins.sh` checks a plain JAR, a Spring Boot
fat JAR and an executable WAR. Each plugin receives a value from its archive
resource through an integer constructor. Add `--defined` to compare a missing class
before and after `Lookup.defineClass` installs it from an embedded resource.

When forward branches select among class literals or constant names passed
to `Class.forName`, the compiler can retain the candidates across a stack
map frame. It keeps up to 64 distinct candidates per merged value. If a
path supplies an unknown value, or control enters a loop header or exception
handler, the compiler discards the corresponding bound. Run
`tools/low-load bash tests/compare-runtime.sh --branch-reflection` to check
constructor selection, inherited methods, initialization order, dynamic
lookup and the overloads retained in the compiled frame table.

The archive linker also tracks method and field names selected by branches
or read from local arrays of up to 32 string literals, including enhanced
`for` loops. When the parameter types are known, it keeps only overloads
with those types in that order. All matching return types remain eligible
so reflection can select a covariant override in the presence of a bridge.
If the parameter list is unknown, all overloads for each possible name remain
eligible. If the name array or a local copy can escape, be reassigned, or be used to
write an element, the linker drops the array's name constraint.
Run `bash tests/compare-runtime.sh --member-names` to compare reflection
and method handle lookups with OpenJDK.

`MethodHandles.lookup()` uses the caller's linked class for ordinary and
reflective invocation. `publicLookup()` shares the public lookup object and
reports the selected Java release's access modes.
[Lookup factory comparison](../tests/fixtures/LookupFactoryProbe.java)

Use `Lookup.in` to change the lookup class. The runtime checks the target's
visibility, class loader, package and enclosing class. On Java 17, 21 and 25
it also tracks the previous lookup class across module boundaries.
`dropLookupMode` is available on Java 11 and later profiles. It removes
dependent privileges and returns the same lookup when its modes are unchanged.
Compare lookup transitions with `bash tests/compare-runtime.sh --lookup-in`.
On Java 11 and later, `bash tests/compare-runtime.sh --lookup-drop` also
checks which static methods can be invoked after a mode change.
[Lookup transitions](../tests/fixtures/LookupInProbe.java) ·
[Mode changes](../tests/fixtures/LookupDropProbe.java)

On Java 11 and later profiles, `Lookup.findClass` resolves a binary name
through the lookup class's loader without initializing the result.
`Lookup.accessClass` checks visibility, including the component type of a
multidimensional array. On Java 17 and later profiles, `Lookup.ensureInitialized`
checks access before running the class initializer. It rejects primitive and
array classes. The generic signatures of the class-taking methods use
`Class<?>` through Java 17 and `Class<T>` on Java 21 and 25.
Run `bash tests/compare-runtime.sh --lookup-class` to compare the available
methods, their declarations, access checks and initialization order.
[Class lookup](../tests/fixtures/LookupClassProbe.java) ·
[Explicit initialization](../tests/fixtures/LookupInitializationProbe.java)

[Explicit bootstrap calls](../tests/compare-lang-runtime.sh) create method
handles at run time. StringConcatFactory accepts both plain argument
concatenation and recipes with embedded constants. SwitchBootstraps supports
class, string and integer labels for type switches and enum names and the
selector class for enum switches. Qualified enum descriptors in direct
typeSwitch calls and direct ObjectMethods.bootstrap calls remain unsupported.
Compiler-generated record and switch sites use separate lowering paths.

Method handles support constant and identity factories, plus zero and empty
handles on Java 11 and later profiles. `Lookup.findStatic` and
`findVirtual` check access and build handles that retain the target method.
`invokeExact` checks the interned call-site type. `invoke` checks conversions
against the declared call-site types. Both the array and list overloads of
`invokeWithArguments` accept boxed arguments and support primitive widening.
The linker uses known class and name arguments to narrow the search.
`Lookup.findConstructor` takes a method type returning `void` and
produces a handle returning the declaring class. Lookup checks access
without initializing the class. Each invocation creates a fresh instance
and propagates the constructor's exception directly.

For a same-class static wrapper that directly forwards its arguments to
`lookup().findConstructor`, `findStatic` or `findVirtual`, the compiler can
pass the known class and optional method name into the wrapper's internal
entry. Class resolution still takes place at the caller. A separate entry
handles unknown classes. Pass `ConstructorHandleProbe` or
`MemberLookupWrapperProbe` to `tests/compare-direct-lookup.sh` to compare
the wrapper with inline lookup. The larger `--constructor-targets` case
of `tests/compare-runtime.sh` exercises known and unknown classes together.

For `findVirtual` on `MethodHandle.invoke` and `invokeExact`, the requested
type selects the same invoker as the matching factory. VarHandle access
mode names select adapting variable invokers. The original method type and
synthetic modifiers are visible through `revealDirect`. Run
`tools/low-load bash tests/compare-runtime.sh --handle-invoker` or
`--var-handle-invoker` for [method handles](../tests/fixtures/PolymorphicLookupProbe.java)
and [variable handles](../tests/fixtures/VarHandleLookupInvokerProbe.java).

Class lookup searches for an exact descriptor through the superclass
chain, including protected and package-private declarations. It checks
access against the declaring class and preserves the requested receiver
type. For an inherited default method looked up through a class,
`revealDirect` reports that class and `REF_invokeVirtual` while
`reflectAs` returns the interface declaration. Looking up the method
through a subinterface reports the declaring interface and
`REF_invokeInterface`. The [inheritance probe](../tests/fixtures/InheritedLookupProbe.java)
covers these cases on OpenJDK 8, 11, 17, 21 and 25.

When reflection prefers a covariant return type, lookup also checks the
selected declaring class for an exact JVM descriptor. A bridge handle
retains its own return type and flags in `revealDirect`. Both forms of
`reflectAs` repeat the reflection search by name and parameter types,
which can return the more specific implementation.

When resolving a virtual method on an interface, lookup checks public
`Object` methods before superinterfaces. The handle still requires the
specified interface as its receiver. Protected `Object.clone` is excluded.
For [arrays](../tests/fixtures/ArrayCloneLookupProbe.java), public lookup
can resolve `clone` with the array receiver and an `Object` return type.
An ordinary lookup with protected access narrows the receiver to the
lookup class on Java 8, 11 and 17. On Java 21 and 25 the receiver remains
the array type. The reflected declaration retains its protected access.

The compiler can replace `lookup().findStatic(...)` and matching
`invokeExact` calls with static calls to accessible application methods.
The caller, symbolic owner and declaring class must share the same module
and loader. Inherited public static methods initialize the declaring class
after argument evaluation. A `findVirtual` site can also qualify when
the caller uses its unchanged `this` receiver and the class or method is final.
The compiler checks every use of a single-assignment local before rewriting
any call, including uses in loops and branches. Reassignment, escape or a
mismatched descriptor keeps the original handle. Supported types include
all primitive types, references and arrays, plus `void` for returns.
Class literals that can fail resolution stay at their original bytecode offsets.

A private static helper in the same class can receive fixed static handles
in any argument position. The compiler removes a handle parameter from
the specialized Wasm entry only when every read invokes it directly with
the exact type. Multiple fixed handles can share one call with dynamic
handles. The compiler preserves argument evaluation order and the helper's
Java stack frame. Other callers can still use the original entry.

Run `tools/low-load bash tests/compare-direct-lookup.sh` for the size
comparison. Pass `DirectLookupOwnersProbe` for static calls across classes
and interfaces, `DirectLookupVirtualProbe` for calls on `this`, or
`DirectLookupForwardProbe` for a helper shared between two targets.
`DirectLookupPositionsProbe` checks multiple handles, wide arguments,
overload selection and evaluation order.
Other cases include `DirectLookupArgumentsProbe`, `DirectLookupReuseProbe`,
`DirectLookupReferenceProbe` and `DirectLookupExpressionProbe`.
The `DirectLookupMissingProbe` case omits a referenced class and checks
exception ordering.
Run `tools/low-load bash tests/compare-runtime.sh --method-handle`
for bridge selection and cases that must retain runtime lookup.

For variable-arity methods and constructors, `invoke` passes an array
through unchanged when its declared type is assignable to the final
parameter. Otherwise it collects the trailing arguments into a new array.
`invokeExact` requires the declared array. Use `asFixedArity` and
`asVarargsCollector` to switch modes, or `withVarargs` on Java 11 and later
profiles.

`Lookup.findGetter`, `findSetter`, `findStaticGetter` and `findStaticSetter`
use the same field storage and access checks as field-backed VarHandles.
A getter or setter for an inherited instance field uses the lookup's
requested receiver type. Lookup rejects setters for final fields.
Run `bash tests/compare-runtime.sh --field-handle` to compare
[field access and initialization](../tests/fixtures/FieldHandleProbe.java).

`ldc` and `ldc_w` support all nine `CONSTANT_MethodHandle` reference kinds.
The linker resolves each constant to a Wasm adapter and retains virtual
dispatch where required. A special invocation selects the implementation
from the constant owner's context. Each entry caches its handle on first
use. Loading the handle leaves target initialization until active use.
Missing members and access failures raise Java linkage errors when the
instruction executes.

`DynamicCallSiteDesc.resolveCallSiteDesc` resolves the bootstrap handle
and invocation type with the supplied lookup. Extra arguments retain
their original `ConstantDesc` values. Each resolution invokes the bootstrap
again. `tests/compare-dynamic-site.sh` checks these calls, the two
`ConstantDescs` bootstrap factories, argument snapshots, equality,
formatting and exceptions against OpenJDK 17, 21 and 25.

The same comparison covers `MethodHandleDesc.asType`. An unchanged
invocation type preserves descriptor identity. Adapted descriptors expose
the symbolic operands through `DynamicConstantDesc`. Resolution applies
each adaptation in sequence, including the type checks that can throw
`WrongMethodTypeException`.

The public mode constants of `MethodHandles.Lookup` are available to
reflection. Java 8 exposes four modes. Java 11 adds `MODULE` and
`UNCONDITIONAL` to this set of supported targets. Java 17 and later
also expose `ORIGINAL`. Run `bash tests/compare-lookup-constants.sh`
to check visibility, modifiers and values.

`Lookup.revealDirect` checks access to the underlying member and returns a
`MethodHandleInfo` with the reference kind, declaring class, name, modifiers
and nominal method type. The nominal type omits the receiver and uses
`void` for constructors. `MethodHandleInfo.reflectAs` checks the supplied
lookup again. Run `bash tests/compare-runtime.sh --reveal-direct` for the
nine reference kinds, formatting, varargs, permission checks and invalid
handles. The constant-pool comparison also checks the revealed kind and
descriptor before class initialization.

The linker stores the reference kind and reflection member index in a
packed table keyed by adapter number. The runtime materializes the WasmGC
array on first use. Lookup takes constant time regardless of the number
of linked adapters.

`MethodHandles.reflectAs` returns a fresh reflection object with ordinary
access checks for direct method, constructor and field handles. The handle
retains the access granted at lookup. Run
`bash tests/compare-runtime.sh --reflect-handles` for lookup and unreflection
cases and `--handle-constant` for all nine constant-pool reference kinds.

`Lookup.findSpecial` selects a non-virtual implementation for a caller
in the linked archive. The linker uses known caller classes, reference
classes and method names to narrow the candidates. Run
`bash tests/compare-runtime.sh --find-special` for
[superclass selection, default methods and access checks](../tests/fixtures/FindSpecialProbe.java).

For named and hidden runtime-defined callers, `findSpecial` walks the
superclass chain across runtime definitions and classes in the archive.
It resolves a reference to an indirect superclass before selecting the
implementation starting at the immediate parent. This preserves intermediate
overrides and rejects names introduced only below the requested class.
A symbolic reference may name an abstract declaration when the immediate
parent supplies a concrete implementation. An interface specified as a
supertype must be a direct superinterface.

The receiver's Wasm image exposes a separate entry for the declaring method
body, so an override on a subclass still applies to ordinary reflection.
Handles retain the caller as the receiver type and report `REF_invokeSpecial`.
Archive search pages preserve the original lookup, receiver and resolution
phase. The lookup checks visibility of the symbolic class, then evaluates
member access against the declaring class. The [access comparison](../tests/fixtures/DefinedAccessProbe.java)
covers a package-private superclass and inherited protected methods for
named and hidden callers. A child defined by another class loader can call
a protected method but cannot access a package-private method even when
the package names match.

The [interface comparison](../tests/fixtures/DefinedInterfaceProbe.java)
loads a diamond of four interfaces and its implementing class from JAR
resources. Lookup selects the most specific inherited default across both
runtime and archive declarations. It excludes private and static methods
on inherited interface paths. Matching the complete JVM descriptor lets
a covariant implementation and its compiler-generated bridge retain
different dispatch behavior.

The [default conflict comparison](../tests/compare-special-conflicts.sh)
recompiles one interface after its implementors and runs the same hierarchy
as linked classes and runtime definitions. With multiple unrelated defaults,
`findSpecial` returns a handle that throws `IncompatibleClassChangeError`
on invocation. A virtual handle dispatches to a receiver override if available.
Without one, the class lookup throws `IncompatibleClassChangeError`. Interface
lookup throws `AbstractMethodError` on Java 17 and 21 and
`IncompatibleClassChangeError` on Java 25. `revealDirect` describes the
synthetic bridge on the resolving type. `reflectAs` returns the interface method in declaration order. A class
override takes precedence, and a single concrete default wins over an
unrelated abstract declaration. Run
`tools/low-load bash tests/compare-special-conflicts.sh` to repeat the check.

Run `tools/low-load bash tests/compare-defined-lookup.sh` for the
[dynamic caller comparison](../tests/fixtures/DefinedSpecialProbe.java).
The JAR carries three class definitions as binary resources. The
probe checks public, protected and private calls, exception propagation,
variable arity, an invalid static target and a missing method. It also
checks the declaring class reported by `revealDirect` and rejection of an
indirect superinterface.

`Lookup.unreflect`, `unreflectSpecial`, `unreflectConstructor`,
`unreflectGetter` and `unreflectSetter` turn reflection objects into handles.
The handle retains its access when the original member's accessibility
changes. On Java 11 and later profiles, `unreflectVarHandle` checks the
lookup's access even when the field has an accessibility override. Run
`bash tests/compare-runtime.sh --unreflect` for
[member access](../tests/fixtures/UnreflectProbe.java) and
[VarHandle access](../tests/fixtures/UnreflectVarHandleProbe.java).

`VarHandle.toMethodHandle` binds the variable and exposes the method type
of the selected access mode. Unsupported modes fail on invocation.
Run `bash tests/compare-runtime.sh --var-handle-method` to compare
[all 31 modes on integer arrays, fields and buffer views](../tests/fixtures/VarHandleToMethodProbe.java)
with OpenJDK. Java 17 and later profiles also check
[exact handles, binding and type adaptation](../tests/fixtures/ExactVarHandleToMethodProbe.java).

On Java 11, 17 and 21, `findStaticVarHandle` initializes the requested
class, including a subclass used to look up an inherited field.
`unreflectVarHandle` initializes the declaring class of a static field.
Java 25 defers initialization of the declaring class until field access.
Run `bash tests/compare-runtime.sh --var-handle-initialization` to compare
[initialization order, failures and retries](../tests/fixtures/VarHandleInitializationProbe.java).
On Java 25, [the mode generator](../tests/fixtures/GenerateVarHandleModes.java)
also checks all 31 access modes on static fields of all eight primitive
types and `String`. Unsupported operations report the requested mode name
in `UnsupportedOperationException` on Java 25. Earlier supported releases
leave the message unset.

`VarHandle.fullFence()`, `acquireFence()` and `releaseFence()` call Rust
atomic fences with sequentially consistent, acquire and release ordering.
`loadLoadFence()` uses acquire ordering and `storeStoreFence()` uses release
ordering. Run `bash tests/compare-runtime.sh --var-handle-fence` to check
direct calls and reflective invocation on the cooperative scheduler.


`MethodHandle.bindTo` fixes the first reference argument and produces a
fixed-arity handle. `Lookup.bind` preserves a variable-arity method's
collector. `MethodHandles.insertArguments` snapshots the supplied values
and removes the corresponding parameters from the handle type. Run
`bash tests/compare-runtime.sh --bind-handle` for
[receiver and argument binding](../tests/fixtures/BindHandleProbe.java).

`MethodHandles.dropArguments` accepts a class array or a list. The new
handle accepts extra arguments at the chosen position and skips them
when calling its target. Run `bash tests/compare-runtime.sh --drop-arguments`
for [combinations with argument binding](../tests/fixtures/DropArgumentsProbe.java).
On Java 11 and later targets, the same check covers
[`dropArgumentsToMatch`](../tests/fixtures/DropArgumentsToMatchProbe.java).
It keeps a prefix of the target parameters, checks the remaining types
against a slice of the supplied list and ignores arguments outside that slice.
On Java 17 and later targets,
[`dropReturn`](../tests/fixtures/DropReturnProbe.java) calls the target and
discards its result while preserving side effects and exceptions.

On Java 11 and later targets, [`MethodHandles.loop`](../tests/fixtures/GeneralLoopProbe.java)
copies the supplied clauses and checks their signatures when creating the
handle. Each invocation initializes its own state. Each step updates that
state before its predicate runs, so later clauses see the new values.
The first false predicate selects its clause's finalizer and ends the loop.
Run `bash tests/compare-runtime.sh --general-loop` for this comparison.

On Java 11 and later targets, `MethodHandles.whileLoop` checks its predicate
before the first iteration and `doWhileLoop` runs the body first. The
initializer and predicate may take a prefix of the available arguments.
A Wasm loop reuses the argument array and updates the leading state value
when the body returns a value. Run `bash tests/compare-runtime.sh --handle-loops`
for [loop execution and signature checks](../tests/fixtures/WhileLoopProbe.java).
The same command checks both [`countedLoop` overloads](../tests/fixtures/CountedLoopProbe.java).
The counter starts at zero or at the supplied start value and stops before
the upper bound. Each call evaluates the upper bound, initializer and start
once in that order, even when the body never runs.

[`MethodHandles.iteratedLoop`](../tests/fixtures/IteratedLoopProbe.java) takes
an optional iterator factory. Without one it calls `iterator()` on the
first argument, inferring `Iterable` if the body declares no external
parameters. Each call acquires its iterator before running the initializer.
The loop casts or unboxes each element to the body parameter type.

`MethodHandles.permuteArguments` takes a snapshot of the index array and
checks each selected argument against the target signature. An input can
be repeated or skipped. `guardWithTest` passes a prefix of the arguments
to a boolean predicate, then invokes the selected branch with all arguments.
Run `bash tests/compare-runtime.sh --handle-routing` for
[permutations and guard behavior](../tests/fixtures/HandleRoutingProbe.java)
and [a factory reached through reflection](../tests/fixtures/ReflectiveHandleFactoryProbe.java).

On Java 17 and later, `MethodHandles.tableSwitch` snapshots the case
handles and uses the first `int` argument to select a case in constant
time. Out-of-range selectors use the fallback. Each target receives the
original selector and all remaining arguments. Run
`bash tests/compare-runtime.sh --handle-table-switch` for the
[table dispatch comparison](../tests/fixtures/HandleTableSwitchProbe.java).

`filterArguments` transforms individual inputs and `filterReturnValue` passes
the result to a second handle. The Java 8 profile applies argument filters
from right to left. The 11, 17, 21 and 25 profiles apply them from left to
right. `collectArguments` replaces a slice of arguments with the combiner's
result. `foldArguments` also forwards the original slice. A void combiner
runs for its side effects and supplies no result argument.
Run `bash tests/compare-runtime.sh --handle-combination` for
[filter order and exception behavior](../tests/fixtures/HandleCombinationProbe.java)
and [positional folds](../tests/fixtures/FoldPositionProbe.java) on profiles
that support them.

`throwException` and `catchException` use the same Wasm exception tag as
Java bytecode. A handler receives the original exception and can request
a prefix of the target arguments. In the Java 11 and later profiles,
`tryFinally` runs cleanup after either outcome. On failure it passes the
default result value to cleanup and rethrows the original exception unless
cleanup itself throws. On success, cleanup supplies the final return value.
Run `bash tests/compare-runtime.sh --handle-exception` to compare
[catch and throw](../tests/fixtures/HandleExceptionProbe.java),
[cleanup and nested handlers](../tests/fixtures/HandleFinallyProbe.java)
and [cleanup in isolation](../tests/fixtures/HandleCleanupOnlyProbe.java).

The linker tracks which adapter factories are reachable across the deployment.
It omits unused dispatch paths for binding, permutations, guards, combiners,
exception handling, type conversions and array adapters. If linking a new
method exposes another factory, the linker updates the dispatcher at its
existing function index.

`MethodHandle.asType` checks parameter and return types when the adapter
is created. It applies value-dependent casts and unboxing when invoked.
Chained adapters preserve intermediate conversions, including the wrapper
class of a widened primitive. Each handle caches its most recent adapter.
Run `bash tests/compare-runtime.sh --as-type` for
[conversion and failure cases](../tests/fixtures/AsTypeProbe.java).

`MethodHandles.exactInvoker` requires the target handle to have the requested
method type. `invoker` adapts the target with `asType`. Both reuse handles
cached on the interned `MethodType`. `spreadInvoker` keeps the leading
parameters and expands an `Object[]` tail. It checks the JVM slot limit
after packing the tail, so a 255-parameter type can still use a fully
spread call. Run `bash tests/compare-runtime.sh --handle-invoker` for
[invocation and argument checks](../tests/fixtures/MethodHandleInvokerProbe.java).

On Java 11 and later profiles, `MethodHandles.varHandleInvoker` and
`varHandleExactInvoker` take a `VarHandle` as the first argument of the
returned handle. The exact invoker checks the access mode's method type.
The adapting invoker also requires an exact match when the supplied
`VarHandle` uses exact invocation behavior. Java 11 creates a fresh handle
on each request. The Java 17, 21 and 25 profiles reuse handles by method
type, access mode and invocation behavior.
Run `bash tests/compare-runtime.sh --var-handle-invoker` to compare
[access modes and argument limits](../tests/fixtures/VarHandleInvokerProbe.java)
and [exact receivers](../tests/fixtures/ExactVarHandleInvokerProbe.java) with OpenJDK.

`MethodHandles.arrayElementGetter` and `arrayElementSetter` operate on
primitive, reference and multidimensional arrays. The Java 11 and later
profiles also support `arrayConstructor` and `arrayLength`. Getter, setter
and length handles are cached by their interned method type. Constructor
handles are created on each call. The compiler includes dispatch code only
for the array factories used by the deployment. Run
`bash tests/compare-runtime.sh --array-accessors` to compare exact and
adapted calls, handle identity and array exceptions with OpenJDK.

`asCollector` packs arguments into an array and `asSpreader` expands an
array into separate arguments. Both support primitive and reference arrays.
The Java 11 and later profiles also support a position within the argument
list. Run `bash tests/compare-runtime.sh --array-handle` for
[trailing arrays](../tests/fixtures/ArrayHandleProbe.java) and
[positional adapters](../tests/fixtures/ArrayHandlePositionProbe.java).

`MethodHandles.explicitCastArguments` also supports narrowing conversions,
the low bit conversion to boolean and zero when unboxing null. Run
`bash tests/compare-runtime.sh --explicit-cast` for
[argument and return conversions](../tests/fixtures/ExplicitCastHandleProbe.java).
Special lookup on runtime-defined classes remains in progress.

Run `bash tests/compare-runtime.sh --handle-initialization` to compare
[initialization through method handles](../tests/fixtures/HandleInitializationTraceProbe.java)
on Java 8, 11, 17, 21 and 25. The probe uses both lookup results and
constant-pool handles to read and write static fields, invoke static
methods and call constructors. It checks the first failure and retry,
including the distinction between initialization before entry and a
failure triggered from inside the target method.

Run `bash tests/compare-runtime.sh --handle-constant` to compare
[constant identity and dispatch](../tests/fixtures/HandleConstantProbe.java).
The test uses the JDK 25 class-file API to generate a Java 8 class with
both instruction widths. Run `bash tests/compare-runtime.sh --dynamic-handle`
on JDK 25 to check the shared field and special invocation paths used by
`ConstantBootstraps.invoke`. Run `bash tests/compare-runtime.sh --handle-conversion`
to check [argument and result conversions](../tests/fixtures/HandleConversionProbe.java)
and whether rejected calls have side effects.

Run `bash tests/compare-runtime.sh --bootstrap-arguments` on JDK 25 to
compare [variable-arity handles](../tests/fixtures/DynamicConstantVarargsProbe.java)
and [application bootstraps](../tests/fixtures/ApplicationBootstrapProbe.java).
The compiler resolves nested constants in argument order before converting
arguments for the target handle. The probes check which conversion fails
when several arguments are invalid, how many times the bootstrap runs,
and the cause of each `BootstrapMethodError`.

Run `bash tests/compare-runtime.sh --varargs-handle` to compare
[argument collection](../tests/fixtures/VarargsHandleProbe.java),
[adapter identity](../tests/fixtures/VarargsAdapterProbe.java),
[constructors](../tests/fixtures/VarargsConstructorProbe.java) and
[mode changes](../tests/fixtures/WithVarargsProbe.java) with OpenJDK.

Run `bash tests/compare-runtime.sh --constructor-literal` for a known class
or `bash tests/compare-runtime.sh --constructor-handle` for dynamic lookup,
initialization order, array arguments and lookup failures.
[Constructor handles](../tests/fixtures/ConstructorHandleProbe.java) ·
[Handle comparison](../tests/fixtures/MethodHandleProbe.java)
· [Lookup and invocation](../tests/fixtures/MethodHandleLookupProbe.java)
· [Zero and empty handles](../tests/fixtures/MethodHandleEmptyProbe.java)

The implemented HTTP client and Servlet methods share their declarations
between bytecode linkage and reflection. Invoking these methods through
reflection uses the same request, response, or client object as a direct call.
The runtime also shares the declarations for its implemented `String` and
`StringBuilder` methods. A reflective `StringBuilder.append` mutates and returns
the original builder.
The runtime checks caller access during reflective use and through
`AccessibleObject.canAccess`. It performs primitive boxing and widening and
wraps exceptions raised by a method or constructor body in
`InvocationTargetException`. A class defined from bytes at runtime can invoke
static methods with reference arguments and results from its separately
compiled Wasm module. The modules share WasmGC references, so a mutable
bootstrap object or array retains its identity and updates across the call.
Method lookup resolves reference types in the defining loader. When the body
throws, the invocation wrapper retains the original throwable as its cause.
Reflection can enumerate constructors and methods of classes defined at
runtime, construct instances, and invoke their instance methods. Public method
lookup follows the superclass and direct interfaces, including covariant
returns and bridge methods. Interface mirrors and executable signature types
are resolved through the defining loader. `getClass()` returns that loader's
class mirror after garbage collection. `Class.isInstance` and reflective
invocation distinguish instances of same-named classes defined by different
loaders.
[Java Method invocation](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Method.html#invoke(java.lang.Object,java.lang.Object...))
· [Java Constructor invocation](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Constructor.html#newInstance(java.lang.Object...))
· [Java Field access](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Field.html)
· [Runtime-defined reference comparison](../tests/fixtures/DefinedReferenceMethodProbe.java)
· [Runtime-defined instance comparison](../tests/fixtures/DefinedInstanceProbe.java)
· [Runtime-defined method comparison](../tests/fixtures/DefinedMethodProbe.java)

Linked classes, methods, constructors, fields, and record components expose
their runtime-visible declaration annotations through `AnnotatedElement`.
Class lookup follows `@Inherited` along the superclass chain. Lookup by type
expands repeatable containers and searches a superclass when the queried
annotation is inheritable and the current class has no matching declaration.
`Method.getDefaultValue()` reads annotation defaults, including boxed
primitives, class literals, nested annotations, and arrays. Declaration
annotations on classes defined at runtime remain in progress.
[Java AnnotatedElement](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AnnotatedElement.html)
· [Java Method defaults](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Method.html#getDefaultValue())

`Executable.getParameters()` exposes parameter names, erased types, and
modifiers for linked and runtime-defined methods and constructors. It
supplies `argN` names when classfile names are absent and preserves implicit,
synthetic, and variable-arity flags. Each call returns a fresh array of the
executable's cached parameter objects. Java 21 and 25 also support
`Parameter.accessFlags()`.
[Java Executable](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Executable.html#getParameters())
· [Java Parameter](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Parameter.html)

Linked executables expose runtime-visible parameter annotations through
`getParameterAnnotations()` and the annotation methods on `Parameter`.
Annotation instances support declared and default element values, nested
annotations, and defensive copies of array values. Lookup by type expands
repeatable annotation containers. Constructor annotation indices follow the
selected Java release's handling of implicit parameters. Parameter annotations
for classes defined at runtime are in progress.
[Java Executable parameter annotations](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Executable.html#getParameterAnnotations())
· [Java Parameter annotation methods](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Parameter.html)

Linked classfiles expose their generic signatures through `Class`, `Field`,
`Method`, `Constructor`, `Parameter`, and `RecordComponent`. Reflection
preserves parameterized owner types, wildcards, generic arrays, and type
variables with their declaring class or executable and bounds. It also
resolves enclosing type variables referenced by local and anonymous classes.
Generic signature coverage for built-in runtime APIs and classes defined at
runtime is in progress.
[JVM Signature attributes](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.9.1)
· [Java TypeVariable](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/TypeVariable.html)

The compiler, virtual class files, and runtime reflection share
[collection signatures](../src/runtime_data/collection-signatures.tsv).
Release ranges account for changes such as the wildcard bounds on
`Optional.flatMap` after Java 8 and the sequenced interfaces added in
Java 21. Run `bash tests/compare-runtime.sh --collection-signatures` to
compare generic hierarchies and selected API calls with the reference JDK.

Linked classfiles expose runtime-visible type-use annotations on supertypes,
fields, return types, receiver types, parameters, exception types, record
components, and type variable bounds. The annotated types distinguish array
dimensions, nested class segments, type arguments, and wildcard bounds.
Receiver types for instance methods and inner class constructors preserve
the type variables of each declaring class. `TypeVariable` exposes annotations
on class and executable type parameter declarations, including repeatable
annotations. In Java 17, 21, and 25 mode, annotated type equality and hashing
account for the underlying type, annotation order, annotated owners, and
annotated components, arguments, or bounds. String formatting places array
annotations on their dimensions. Java 8 and 11 use the object identity
behavior of those releases for these methods.
[Java AnnotatedType](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AnnotatedType.html)
· [Java Executable](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Executable.html#getAnnotatedReceiverType())
· [Java TypeVariable](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/TypeVariable.html)
· [JVM type annotation attributes](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.20)

Annotation instances format explicit and default member values using the
selected release's syntax, including arrays, nested annotations, and class
literals. Java 8, 11, and 17 formatting calls enum constants' `toString()`.
The order of default-valued members with colliding hashes can differ from
OpenJDK.
[Java Annotation](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/annotation/Annotation.html#toString())

## Compile a static method from a binary archive

```java
public class ArchiveCounter {
    public static long sumSquares(int n) {
        long result = 0;
        for (int i = 1; i <= n; i++) {
            result += (long) i * i;
        }
        return result;
    }
}
```

```sh
javac --release 17 -d classes ArchiveCounter.java
jar --create --file counter.jar -C classes .
javawc-cli compile --java-version 17 --entry 'ArchiveCounter.sumSquares(I)J' counter.jar -o counter.wasm
javawc-cli run --invoke ArchiveCounter.sumSquares counter.wasm -- 5
```

The example prints `55`. `--entry` selects a public static method by name
and JVM descriptor. The compiler emits core Wasm for the entry and its
reachable calls, including calls into nested libraries in WAR and Spring
Boot archives. The compiler verifies operand and local types against
the classfile's stack maps. The supported subset includes numeric operations,
conditional branches, integer `switch`, loops, and primitive static fields.
On the first active use of a supported class, the runtime assigns its referenced
`ConstantValue` fields, initializes its superclass, and runs its
`<clinit>` once per Wasm instance. Recursive requests share the in-progress
class state.

`run --invoke` uses embedded Wasmtime when the default external executable
is unavailable.

Within the archive, object allocation uses WasmGC structs. Constructors,
instance fields, class inheritance, reference equality, and class casts
are supported. Failed `checkcast` instructions report the source and target
types in `ClassCastException`. Java 11 and later also report their modules
and class loaders. Virtual calls resolve across the classes allocated by the
compiled code. The CLI entry exposes primitive parameters and results.
The binary entry path runs on one guest thread.

At final link time the compiler inspects the verified bodies of virtual
call targets across the deployment. It can replace a call with a direct
field read or write, a constant, an unchanged argument, or a short
arithmetic expression. For setters returning the receiver or an unchanged
argument, the dispatcher writes the field and returns the requested value.
It preserves narrowing at the store and evaluates all arguments, including
unused ones, before the receiver null check. The linker compares the exact operations, field
owners, parameter positions and floating-point bits. A subclass can reuse
its parent's dispatch case when the computations match. Methods with the
same Wasm signature, receiver cases and fallback behavior can also share
a dispatcher. Integer division, extra side effects and synchronization
retain the original calls. When all possible implementations in a closed
hierarchy have the same behavior, the dispatcher emits it once. It keeps
receiver null checks, interface membership checks, and fallback paths for
classes loaded at runtime.
The compiler tracks non-null references across forward branches after
allocation, a successful dereference, a checked virtual call, or a
single-argument `Objects.requireNonNull` call. A null comparison or an
`instanceof` test can establish that a local is non-null on one branch.
At joins, the compiler keeps only facts shared by every incoming edge.
Reassigning a local invalidates its association with earlier loads.
Loop headers and exception handlers start without incoming proofs.
Array bounds checks and Java exception ordering are preserved.

Run `bash tests/compare-dispatch.sh` to compare a separately compiled
library and application in a JAR, WAR, and Spring Boot layout with
OpenJDK. The test uses `--entry` and does not start a servlet container.

After linking the deployment, the compiler follows superclass and default
interface initialization dependencies. It omits calls and state checks
when the entire chain has no initialization work. If only package name
registration remains, it preserves registration order and omits the state
machine. Verification, split packages, static constants and shared
initialization state keep the relevant paths active. Run `bash tests/compare-init-chain.sh` to compare
a separately compiled class hierarchy in JAR, WAR and Spring Boot layouts.
The probe uses `--entry` and checks initialization order and repeated use
of a subclass whose parent failed to initialize.

Interface calls select a class implementation or a maximally specific
default method. The compiler handles interface `super` calls, static and
private interface methods, and bridge methods generated by `javac` for
generics. Class initialization visits the superclass and applicable
superinterfaces in JVM order. Interface calls check the actual receiver at
runtime and throw Java exceptions when method selection fails.
Run `bash tests/compare-default-dispatch.sh` to compare conflicting defaults,
class overrides, visibility changes and missing implementations after
replacing a dependency. The probe checks how two caller classes report
access errors before and after resolving the same interface method.
On Java 21 and 25 it also compares the first stack frame. A generated
method that throws for conflicting defaults or a reabstracted method
reports the receiver class and source file without a line number. A missing
interface table entry leaves the caller at the top of the trace.
The line numbers for `Unsafe.throwIllegalAccessError` follow OpenJDK
21.0.2 and 25.0.2 and may vary across updates.

Run `bash tests/compare-default-dispatch.sh --reflect` to exercise the same
replacement JAR through `Method.invoke`. Java 21 and 25 use method handles
for these calls. A missing interface implementation can produce a bare
`AbstractMethodError`, and an inaccessible implementation can enter
`Unsafe.throwIllegalAccessError` on the first call. The runtime records
separate accessor locations for the original exception and its
`InvocationTargetException` wrapper. The probe compares both traces.
Set `JAVAWC_REFERENCE_JAVA` to the Java executable for the target release.
[JVM method resolution and selection](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.4.3.4)
· [Interface invocation](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-6.html#jvms-6.5.invokeinterface)

Assertions are disabled by default. `run` and `serve` accept the Java
launcher switches `-ea`, `-da`, `-esa`, and `-dsa` and their long forms.
`-ea` and `-da` accept a binary class name or a package selector ending in
`...`. These switches apply at runtime to archives and compiled Wasm.
`ClassLoader` settings apply to the loader that owns the class.
`Class.desiredAssertionStatus()` reflects the current settings, and compiled
`assert` statements retain the decision made during class initialization.
[Java launcher options](https://docs.oracle.com/en/java/javase/25/docs/specs/man/java.html#standard-options-for-java)
· [ClassLoader assertion status](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ClassLoader.html#setClassAssertionStatus(java.lang.String,boolean))

[Character.UnicodeBlock](../tests/compare-unicode-block.sh) and
[Character.UnicodeScript](../tests/compare-unicode-script.sh) share
release-specific tables with regular expressions. Block lookup returns
`null` outside named blocks. Script lookup returns `UNKNOWN` for unassigned
characters. The enum constants follow OpenJDK declaration order.

[Character names](../tests/compare-character-names.sh) use compressed
OpenJDK 25 name data filtered by the selected release's assigned code
points. Historical name changes can differ. [UTF-16 traversal](../tests/compare-character-traversal.sh)
respects slice boundaries when counting or skipping surrogate pairs.
[Enum.describeConstable](../tests/compare-enum-descriptor.sh) uses the
declaring enum type and the constant name even for constants with a
class body. The descriptor resolves through a guest lookup.
[Character.describeConstable](../tests/compare-character-descriptor.sh)
uses the explicit-cast bootstrap with an integer argument for each UTF-16
code unit, including unpaired surrogates.

`String.indexOf` and `lastIndexOf` search UTF-16 code units. Integer arguments
can match supplementary code points, and Java 21 and later support the
bounded `indexOf` overloads without allocating a substring.
[String search](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html#indexOf(int,int,int))

`Pattern` and `Matcher` compile and run Java regular expressions in the Rust
runtime. Match regions and capture offsets use UTF-16 units, including
unpaired surrogates. The runtime supports lookahead, lookbehind,
backreferences, greedy and reluctant quantifiers, possessive quantifiers,
and atomic groups. `String` regex methods and NIO path matchers share the
engine. `Pattern.asPredicate()` tests for a matching substring. Java 11 and
later also expose `asMatchPredicate()` for full matches. Both predicates
create an independent matcher on each call and work with `Stream.filter`.
Java 11 and later support `\N{character name}` using the runtime's
`Character.codePointOf` tables. The `\b{g}` assertion uses adjacent code
points on Java 11 and the grapheme boundary following the previous match
on Java 17, 21 and 25. Java 8 rejects both forms. Run
`bash tests/compare-runtime.sh --regex-unicode-escapes` to compare UTF-16
offsets, transparent region bounds, syntax errors and end-of-input flags.

Canonical equivalence, parts of Java's Unicode property vocabulary,
regex streams, and function-based replacements remain in progress.
[Pattern](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Pattern.html)
· [Matcher](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Matcher.html)

For frequently used patterns or long inputs, the runtime translates a
nonempty ASCII subset of the Java syntax tree to Rust byte regexes. Full
matches and searches use separate cache entries. Each non-ASCII UTF-16 unit
occupies one nonmatching byte, preserving Java offsets. An immutable String
matcher can replay its last search in the Java engine when the caller first
asks for `hitEnd()` or `requireEnd()`. Mutable inputs and restricted regions
continue through the Java engine. Run `bash tests/compare-runtime.sh --regex-ascii`
and `bash tests/compare-runtime.sh --regex-predicates` for OpenJDK comparisons.

String uppercase and lowercase conversion use the selected OpenJDK
release's Unicode mappings and the explicit or default locale. The runtime
preserves unpaired UTF-16 surrogates and returns the original string when the
mapping leaves its units unchanged. `Character` uses the same release's
simple case mappings and case predicates. Case-insensitive comparisons and
`regionMatches` use the release's rules for supplementary characters.
The final-sigma check uses the bundled word-boundary rules. Dictionary
segmentation and locale-provider overrides remain in progress.
[String case conversion](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html#toUpperCase(java.util.Locale))
· [Character](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Character.html)

`Locale` parses and renders BCP 47 tags, including Unicode extensions,
private-use subtags, and legacy aliases. Language, script, country, variant
and composite display names use data for the selected Java release. The
[qualifier generator](../tools/locale-qualifiers.py) records localized
patterns and translations from each reference VM. Java 11 and later include
Unicode locale extensions in composite names. The runtime loads localized
time-zone qualifiers only when a `tz` key occurs. Unlisted types fall back
to the localized key and raw type. Custom locale providers are unsupported.
`Locale.getAvailableLocales()`
returns a fresh array using [provider data](../tests/generators/AvailableLocales.java)
generated from each OpenJDK profile. Enumeration order can differ between runs.
[Available locales](../tests/fixtures/AvailableLocalesProbe.java) · [Locale tag comparison](../tests/fixtures/LocaleParsingProbe.java)
· [Locale display-name comparison](../tests/fixtures/LocaleDisplayNamesProbe.java)
· [Scripts, variants and Unicode extensions](../tests/fixtures/LocaleQualifiersProbe.java)

`Locale.availableLocales()` uses the locale provider inventory on Java 21
and later. Java 25 also exposes `Currency.availableCurrencies()` and both
`TimeZone.availableIDs` overloads. The streams use the same data as the
array and set accessors.

`ZoneId.getAvailableZoneIds()` returns a fresh set of region IDs.
`TimeZone.getAvailableIDs()` includes legacy aliases. Its offset overload
sorts the matching names. The runtime stores the names and raw offsets
from the reference JDKs in [zone-ids.txt](../src/runtime_data/zone-ids.txt).
Regenerate the snapshot with `tools/low-load python3 tools/zone-ids.py`
followed by the five Java executable paths in release order (8, 11, 17,
21, 25). Jiff resolves offsets at specific instants. Those can differ
from a reference JDK when time-zone rules change between database releases.
Run `tools/low-load bash tests/compare-runtime.sh --available-streams`
to compare inventories and offset queries with the selected reference VM.

`TimeZone.getDisplayName` uses separate short and long names for standard
and daylight time. The bundled [names](../src/runtime_data/legacy-zone-names.zip)
cover 25 locale tags per release. Lookup tries script, region and language
before falling back to English. Custom GMT offsets retain their IDs.
For unknown IDs, the runtime uses the zone's raw offset and optional daylight
saving adjustment. Regenerate the tables with
`tools/low-load python3 tools/zone-names.py --legacy` followed by the same
five executable paths. Run the [comparison](../tests/fixtures/TimeZoneDisplayProbe.java)
with `tools/low-load bash tests/compare-runtime.sh --zone-display`.

`SimpleTimeZone` stores user-defined transition rules in the Rust runtime.
The rules support fixed dates, positive and negative weekday occurrences,
and weekdays on or before or after a date. `GregorianCalendar` uses these
rules when converting between wall time and an instant. The
[comparison](../tests/fixtures/SimpleTimeZoneProbe.java) covers wall,
standard and UTC transition clocks, southern hemisphere seasons, and
changes to cloned zones. Run it with
`tools/low-load bash tests/compare-runtime.sh --simple-zone`.
The hash algorithm follows the reference builds used here, including
the maintenance update in the Java 17 build. Other patch levels may differ.

`Currency` provides canonical ISO currency values with release-specific
numeric codes, minor units, locale symbols, and display names. `WeekFields`
returns the locale-specific first weekday and minimum days in the first
week, including the Unicode weekday and region overrides where supported.
Its temporal fields compute localized week values and ranges for ISO local
dates. Week-based-year and quarter-year arithmetic uses the same date rules.
[Currency comparison](../tests/fixtures/CurrencyProbe.java)
· [Week definition comparison](../tests/fixtures/WeekFieldsProbe.java)
· [Computed week comparison](../tests/fixtures/ComputedWeekFieldsProbe.java)

Primitive and reference arrays use WasmGC array storage. The binary path
supports array loads and stores, rectangular and partially allocated
multidimensional arrays, covariant casts, `Cloneable`, `Serializable`,
and shallow array cloning. `System.arraycopy` handles overlapping ranges
and preserves the copied prefix if an element fails the destination type
check. [JVM array instructions](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-6.html)
· [System.arraycopy](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/System.html#arraycopy(java.lang.Object,int,java.lang.Object,int,int))

Run `bash tests/compare-arraycopy-failures.sh` to check the order of
argument checks, overflow of the exclusive end index, overlapping ranges,
incompatible primitive and reference arrays, partial copies and
`PushbackReader.unread`. Java 8 omits the detailed bounds and type
messages that later releases include.

`Arrays.copyOf` and `Arrays.copyOfRange` preserve the original array class
unless the caller supplies a destination class. The runtime also supplies
whole-array and ranged `fill` and `equals`, and computes content hashes and
deep equality for nested arrays. Java 11 and later targets include the
ranged and comparator-based `equals` overloads. Whole-array and ranged
`sort` and `binarySearch` cover primitive and reference arrays, including
floating-point NaN ordering, signed zero, and reference comparators.
[Arrays](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Arrays.html)
· [Array ordering comparison](../tests/fixtures/ArraysOrderProbe.java)

`Collections.binarySearch` supports natural and custom ordering. Large
sequential lists use one list iterator, while indexed lists use `get`.
[List search comparison](../tests/fixtures/CollectionsBinarySearchProbe.java)

`Collections.indexOfSubList` and `Collections.lastIndexOfSubList` find the
first and last contiguous match, including overlapping matches and null
elements. For sources of 35 elements or more, the choice between indexed
access and a list iterator follows OpenJDK's `RandomAccess` checks.
Run `bash tests/compare-runtime.sh --sublist-search` to compare
[search results, method calls and reflection](../tests/fixtures/SubListSearchProbe.java)
with the selected reference JDK.

`Collections.fill`, `copy`, `replaceAll`, and `rotate` select indexed access
or list iterators using the selected Java release's thresholds. Changes
through a list view apply to its backing list.
[List mutation comparison](../tests/fixtures/CollectionsEditProbe.java)

`Collections.nCopies` stores one reference and a count. Its sublists
use the same representation. Computing the list hash takes logarithmic
time and calls the element's hash function at most once. Run
`bash tests/compare-runtime.sh --copies-list` to compare list operations,
lazy traversal and primitive stream spliterator characteristics with OpenJDK.
To test dispatch across archive boundaries, run
`bash tests/compare-boot-copies.sh /path/to/spring-boot-loader.jar`.
This places the element class in a nested library in both a Spring Boot
JAR and an executable WAR.

`Collections.asLifoQueue` exposes a live view of a deque. It inserts at
the front and preserves the deque's distinct behavior for `addFirst` and
`offerFirst` when full. `Collections.checkedQueue` checks the element type
before `offer` and `add`, and validates the entire input before `addAll`.
Run `bash tests/compare-runtime.sh --queue-views` to compare both views
and their composition with OpenJDK.

`Collections.synchronizedList` preserves the backing list's `RandomAccess`
marker. Sublists share the original wrapper's monitor. Synchronize on that
wrapper when traversing a list iterator. Java 25 caches the synchronized
reverse view and shares the monitor with it. Java 21 uses the default
`List.reversed()` implementation. Run
`bash tests/compare-runtime.sh --synchronized-list` to compare mutations,
monitor contention, exception handling and reverse views with OpenJDK.

The map returned by `Collections.synchronizedMap` shares its monitor
with its live key, value and entry views. The sorted and navigable map
and set wrappers also share the original monitor with range and descending
views. Hold the original wrapper's monitor when iterating over a view.
Run `bash tests/compare-runtime.sh --synchronized-map` to compare callbacks,
view updates and lock contention with OpenJDK.

`Collections.shuffle` supports the default generator and an explicit
`Random` on all five target releases. Java 21 and 25 also accept a
`java.util.random.RandomGenerator`. Sequential lists with at least five
elements are shuffled in a temporary array before write-back through a
list iterator. Smaller lists and `RandomAccess` lists use indexed swaps.

From Java 17, `HexFormat.toHexDigits` formats byte, char, short, int and
long values with fixed widths or a selected number of digits for a long.
[HexFormatProbe](../tests/fixtures/HexFormatProbe.java) compares case,
truncation, invalid widths, equality, hashing and string representations.
Run `bash tests/compare-hex-codec.sh` to compare `parseHex` on character
sequences, ranges and character arrays, as well as `formatHex` and
`toHexDigits` writing to an `Appendable`. The probe records calls to a
custom sink so that differences in call order and partial writes are visible.

`SplittableRandom` supports seeded draws, bounded values, `split()` and
sized and unsized primitive streams. Java 11 adds `nextBytes`. From Java 17
the runtime supports `SplittableGenerator`, including `split(source)` and
lazy generator streams. The runtime delegates `rngs` to `splits`, so
spliterator characteristics may differ. The no-argument constructor uses
a counter initially seeded from the clock or, with
`-Djava.util.secureRandomSeed=true`, eight host random bytes. Run `bash tests/compare-splittable-random.sh` to compare sequences.

From Java 17, `RandomGeneratorFactory.of` and `RandomGenerator.of` accept
`Random`, `SplittableRandom`, `SecureRandom`, `L32X64MixRandom`,
`L64X128MixRandom`, `L64X128StarStarRandom`, `L64X256MixRandom`,
`L64X1024MixRandom`, `L128X128MixRandom`, `L128X256MixRandom`,
`L128X1024MixRandom`, `Xoroshiro128PlusPlus` and `Xoshiro256PlusPlus`.
The splittable and streamable interfaces accept `SplittableRandom`
and all eight LXM generators. Both `RandomGeneratorFactory.getDefault()` and
`RandomGenerator.getDefault()` select `L32X64MixRandom`.
[The factory comparison](../tests/compare-random-generator-factory.sh)
covers metadata, seeding and lookup errors. The [default generator
comparison](../tests/compare-l32x64-mix-random.sh) checks long and byte
array seeds, bounded values, splitting and lazy streams. The
[L64 and L128 comparison](../tests/compare-l64x128-mix-random.sh)
also checks zero-state recovery and splitting with a separate source for
the 128-bit, 256-bit and 1024-bit XBG variants. For `L128X256MixRandom`,
OpenJDK 17 falls back to unseeded construction when given a byte array.
JavaWC follows this behavior on target 17. Targets 21 and 25 use the supplied
bytes.

`RandomGeneratorFactory.all()` streams all thirteen registered factories.
The [discovery comparison](../tests/compare-random-generator-all.sh) checks
the generic return type, metadata and seeded output independently of encounter
order. The [jump comparison](../tests/compare-jump-generators.sh) checks
both leapable generators and an application-defined arbitrarily jumpable
generator, including lazy streams, copy independence and byte-array seeds.
LXM and xoroshiro/xoshiro generators use the same secure seeding option as
`SplittableRandom` when constructed without a seed. The setting is read
on first use of each no-argument constructor.

From Java 17, `Random` implements `RandomGenerator`. An application can
supply `nextLong()` and inherit `nextBytes`, `nextBoolean`, and the
unbounded and bounded forms of `nextInt`, `nextLong`, `nextFloat` and
`nextDouble` that the interface provides as defaults. The default
`nextBytes` consumes one long per eight bytes, including a final partial
group. The `Random` override uses four bytes per integer.

On Java 21 and 25, `Random.from(generator)` preserves the identity of a
`Random` instance and wraps other generators. The wrapper forwards draws
and stream creation to the source and rejects attempts to reseed it.
This includes both Gaussian overloads and exponential draws.
OpenJDK 21 and 25 fail while serializing the wrapper's superclass with a
`NullPointerException`. The comparison checks the exception and message,
excluding bytes written before failure. The
[distribution probe](../tests/fixtures/RandomDistributionProbe.java)
also compares seeded sequences and generator state after drawing samples.
From Java 22, `equiDoubles` checks the interval before creating the stream
and samples a grid lazily with bounded `nextLong` calls. The Java 25
comparison includes open and closed intervals, signed zero, subnormal
values and the largest finite magnitudes. The optional `--methods` mode
checks public method descriptors across the seven random generator types.
Run `bash tests/compare-random-wrapper.sh` to check these calls and
`RandomGenerator.isDeprecated()`.

The Java 17 profile rejects floating-point intervals whose width overflows
and uses that release's bit adjustment when a float rounds to the upper
bound. Java 21 and 25 rescale wide intervals and use `Math.nextDown`.
Run `bash tests/compare-runtime.sh --random-ranges` to compare
[range boundaries, exceptions and draw order](../tests/fixtures/RandomRangeProbe.java).
Other generator defaults and factories are still incomplete. Run
`bash tests/compare-runtime.sh --shuffle` to compare
[seeded permutations and failures](../tests/fixtures/ShuffleProbe.java),
[generator defaults](../tests/fixtures/RandomGeneratorProbe.java) and
[method references](../tests/fixtures/ShuffleGeneratorProbe.java) on the
selected JDK.

Seeded `java.util.Random` instances preserve Java's primitive sequences,
including byte filling, bounded integer rejection sampling, and the cached
Gaussian result. User subclasses can override the protected `next(int)`
and use the inherited sampling methods.
[Random sequence comparison](../tests/fixtures/RandomProbe.java)

The `ints`, `longs` and `doubles` overloads draw lazily. The Java 8 profile
traverses a sized `Random` source for `count()`. Later profiles can return
its known length without advancing the generator. The Java 17+ interface
defaults on `RandomGenerator` use unsized sources and dispatch to overrides
of the corresponding primitive methods. Run
`bash tests/compare-runtime.sh --random-streams` to compare
[seeded streams](../tests/fixtures/RandomStreamProbe.java) and
[custom generators](../tests/fixtures/GeneratorStreamProbe.java) with OpenJDK.

[`String.translateEscapes()`](../tests/fixtures/StringTextProbe.java) reports
the offending UTF-16 code unit in the exception message, including isolated
surrogates. A trailing backslash uses the zero code unit.

On Java 11 and later, `String.lines()` reads the backing UTF-16 array on
demand. Its spliterator splits at line boundaries and reports
`ORDERED | IMMUTABLE | NONNULL`. LF, CR and CRLF terminate lines. A final
terminator adds no extra line. The backing array remains live while the
source is reachable. Run `bash tests/compare-runtime.sh --string-text` for
[traversal and splitting](../tests/fixtures/StringLineTraversalProbe.java).

`String.chars()` and `String.codePoints()` read the guest's UTF-16 storage
through an `IntStream`. Code point traversal combines surrogate pairs and
preserves unpaired surrogates. The `CharSequence` defaults bind the length
when traversal or a size query starts and read UTF-16 units through `charAt`.
Integer streams share the primitive pipeline
used by `LongStream`.
[Unicode stream comparison](../tests/fixtures/IntStreamUnicodeProbe.java)

`java.lang.reflect.Array` allocates primitive and reference arrays, including
multidimensional arrays up to Java's 255-dimension limit. Reflective getters
and setters apply Java's boxing and primitive widening rules. Runtime-created
array types retain their class mirrors across garbage collection and work with
bytecode array instructions, cloning, and `System.arraycopy`.
`ArrayList.toArray(T[])` preserves the supplied array's runtime type.
[java.lang.reflect.Array](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/Array.html)

Class mirrors use the linked type hierarchy for `isAssignableFrom`,
`isInstance`, `cast`, and `asSubclass`, including primitive mirrors and array
covariance. `Class.getSimpleName()` reads the classfile metadata for linked
and runtime-defined classes. It returns the empty name for anonymous classes
and appends brackets for each array dimension. `getCanonicalName()` uses the
enclosing classes for member names and the component type for array names.
Local and anonymous classes, hidden lambda classes in Java 17 and later, and
arrays of those classes return null. `getDeclaringClass()` and
`getEnclosingClass()` distinguish member declarations from local and anonymous
classes. Runtime definitions resolve enclosing classes through their
defining loader. `getEnclosingMethod()` and `getEnclosingConstructor()` use
the full classfile descriptor to select the enclosing declaration of a local
or anonymous class. Runtime-defined enclosing classes currently expose their
primitive-signature static methods through this lookup. Direct calls to
`Class.newInstance()` check constructor access
from the calling class and propagate the exception thrown by the constructor.
`Object.clone()` copies the fields of a `Cloneable` object's concrete class
without calling its constructor.
[Class](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html)
· [Object.clone](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Object.html#clone())

Class literals, literal member names, and the verified class bound of an
`Object.getClass()` receiver limit the member metadata and invocation adapters
generated by the archive linker. Public lookups include inherited members.
Newly reached subclasses extend the lookup during linking. Receivers and names
without a proven constraint use the general search.
[Reflection lookup comparison](../tests/fixtures/BoundedReflectionProbe.java)

Reflective methods and constructors with the same parameter list share the
lookup checks for that list. Invocation adapters share argument conversion,
receiver and arity checks, and the wrapper for exceptions thrown by the target.
[Reflection invocation comparison](../tests/fixtures/ReflectionInvocationProbe.java)

The linker recognizes literal interface lists at proxy factory calls.
When a list can change, it retains single-interface candidates from the
application. Wasmtime creates other platform proxies on demand for the
requested loader and ordered list of interfaces. Standalone images without
the runtime factory retain platform candidates at compile time. Run
`bash tests/measure-object-stream.sh` to measure the Wasm generated for
an application that selects its proxy interfaces at run time. Run
`bash tests/compare-proxy-factory-scope.sh` to compare literal calls and
a mixture of literal and mutable arguments, including proxy class identity,
interface order and invalid inputs.

`Class.accessFlags()` uses the raw classfile flags for top-level classes
and the reflected modifiers for nested classes and arrays. Primitive
types use their public, final and abstract modifiers. Run
`bash tests/compare-class-access-flags.sh` to compare Java 21 and 25
with OpenJDK, including generated lambdas, proxies and a Java 8 class
loaded through `defineClass`. On earlier targets the probe checks that
the method is absent.

`Field`, `Method`, and `Constructor` expose the `Member` interface, including
their declaring class, name, modifiers, and synthetic flag. On supported
releases, `accessFlags()` follows the Java rules for the member kind and
classfile version.
[Reflection member comparison](../tests/fixtures/ReflectMemberProbe.java)

The linker caches each type's reflection access metadata and shares export
decisions across members in the same module and package. It also reuses parsed
generic signatures and type annotations during a scan. Queries with identical
default results share one Wasm fallback.
[Generic annotation comparison](../tests/fixtures/AnnotatedProbe.java)

Reflection dispatch shares equivalent receiver checks and failing field
accessors. It checks access permissions for the specific member and runs the
declaring class initializer when the field operation requires it.
[Final field exception comparison](../tests/fixtures/ReflectFinalFieldProbe.java)

While linking an archive, the compiler keeps large method bodies in Wasm
byte encoding with separate records for instructions it rewrites at final
emission. Call and allocation dependencies and Java source offsets remain
available during linking.

Reflection adapters and lazy string constructors share Wasm functions in
bounded dispatch groups. The linker keeps each arm's dependencies and
initialization behavior. String literals and concatenation recipes share
passive UTF-16 data segments.
Each reflection operation shares one adapter-selection function. Compact
permission tables retain caller-specific access decisions. Class member
lookup, enumeration, and enclosing executable lookup read per-class ranges
from passive data. Member names and types use indexed references to the
existing Java string and class mirror factories.

[XMLDecoder](../tests/compare-bean-xml-reader.sh) uses the fastxml SAX
bridge and JavaBeans expressions. It resolves classes through the supplied
loader and evaluates statements in the guest. XML input can invoke methods
and should come from a trusted source. [XMLEncoder](../tests/compare-bean-xml-writer.sh)
writes bean properties, lists, arrays and shared references. Custom
persistence delegates, explicit statement output, alternate encodings
and error recovery are incomplete. XML formatting and identifiers can
differ from OpenJDK.

[`Beans.instantiate`](../tests/fixtures/BeanFactoryProbe.java) falls back to
public class construction when the serialized resource is absent, yields
null or fails with an I/O error before returning an object. If class lookup
also fails, the original I/O exception takes precedence. A second failure
while closing the resource is attached to the first as a suppressed exception.
Constructor exceptions become the cause of a `ClassNotFoundException`.
Errors propagate to the caller.

[Statement and Expression](../tests/fixtures/BeansStatementProbe.java)
resolve primitive names for single-argument `Class.forName` calls.
They consult the context loader without initializing the class.
The `new` operation also considers static `newInstance` factories and
preserves the original method name for `getMethodName()`.
Their `toString()` output keeps the enclosing class name and `$` for nested
classes and appends `Array` once per dimension for arrays.
Fixed-arity resolution compares the parameter types of applicable candidates
after boxing primitives. Null arguments do not participate in the comparison.
For equivalent signatures, a non-synthetic method takes precedence over
a synthetic bridge. Unresolved ties yield no matching member.

For variable-arity methods and constructors, the resolver first checks
the declared array type, then considers the component type at each
trailing argument position. Reflection receives the original arguments.
Passing an explicit array can succeed where passing individual elements
selects the same member and raises `IllegalArgumentException`.

[EventHandler](../tests/compare-bean-event-handler.sh) uses guest dynamic
proxies and reflection. Method selection shares the JavaBeans statement
resolver. Ambiguous overloads and exception details can differ from OpenJDK.

[PropertyEditorManager](../tests/compare-bean-editor-manager.sh) stores
registrations and the search path per runtime. Lookup checks explicit
registrations, editor naming conventions and the configured packages.
Built-in Boolean, numeric and String editors handle text conversion.
The Boolean editor retains arbitrary objects passed to `setValue` and
returns null from `getAsText` unless the value is a Boolean.
String initialization expressions escape individual UTF-16 code units.
[Enum editors](../tests/compare-bean-enum-editor.sh) use constant names
for tags and text, even when a constant overrides `toString()`. They report
the old and new values only on a change. AWT-specific editors remain pending.

`FeatureDescriptor` and `PropertyDescriptor` support metadata and validation
for named and explicit accessor methods, including `@java.beans.Transient`.
Java 8 uses the later accessor-selection and update behavior for covariant
setters and rejected or cleared accessors.
[JavaBeans comparison](../tests/fixtures/BeanPropertyDescriptorProbe.java)
`Introspector.getBeanInfo(Class)` discovers ordinary inherited accessor
properties, with release-specific handling of interface defaults.
[Indexed property discovery](../tests/fixtures/BeanIndexedDiscoveryProbe.java)
accepts `getX(int)` and `setX(int, T)` even without bulk accessors.
When a bulk property exists, its array component type must match the
indexed type. Either writer can declare `PropertyVetoException` to mark
the property as constrained.
[BeanProperty annotations](../tests/fixtures/BeanAnnotationsProbe.java)
on eligible indexed accessors contribute flags and descriptions. Within
each accessor pair an annotated reader takes precedence over the writer.
A nonempty bulk description overrides the indexed description. Enumeration
constants on indexed accessors are checked against the element type.
For `enumerationValues`, an unqualified field is resolved on the accessor's
declaring class. A short class name such as `Levels.LOWER` refers to a
sibling in the same package or enclosing class. The compiler retains
archive classes referenced only by these annotation strings. A fully
qualified name can select a different class with the same simple name.
The cached `BeanInfo` retains its `BeanDescriptor` until the cache entry
is flushed. Direct descriptors also accept a customizer class.
[BeanInfo lookup](../tests/compare-bean-search.sh) checks sibling classes,
the bean itself and packages in the runtime search path.
[Additional BeanInfo](../tests/fixtures/BeanAdditionalProbe.java) contributes
property, event and method descriptors. Parameter types distinguish method
overloads. Duplicate descriptors combine feature flags and copy custom
attributes into an independent table. Later values take precedence for
duplicate keys. When a read-only property is combined with a writable
property of the same type, the writer's metadata takes precedence.
Default properties and events are located by name after merging.
For [ordinary accessor conflicts](../tests/fixtures/BeanAccessorProbe.java),
an existing `isX` reader takes precedence over `getX`. An unrelated
write-only descriptor does not replace a readable property. For a
`Number` reader paired with an `Integer` writer, Java 8 retains the
writer and later profiles discard it. The
[indexed property comparison](../tests/fixtures/BeanIndexedMergeProbe.java)
covers matching and mismatched array components, partial readers and
writers, and the assertion caused by replacing a reader with one
incompatible with an existing indexed writer.
[Explicit superclass metadata](../tests/fixtures/BeanInheritedProbe.java)
is inherited separately for properties, methods and events. A provider
returning an empty array suppresses inherited entries for that category.
A null answer keeps the inherited entries and adds local declarations.
The stop class is excluded. `IGNORE_IMMEDIATE_BEANINFO` skips the current
provider and `IGNORE_ALL_BEANINFO` skips providers throughout the hierarchy.
Property editor construction
prefers a public `(Object)` constructor when a bean is supplied.
A subclass of `SimpleBeanInfo` can override individual getters and supply
method and parameter descriptors. When the provider is absent or returns
`null`, `getMethodDescriptors()` discovers public methods on demand and
caches the array. Discovery includes static methods, respects the stop
class and includes inherited interface defaults in the Java 17, 21 and 25
profiles. The [method comparison](../tests/fixtures/BeanMethodsProbe.java)
compares signatures independently of descriptor order.
`MethodDescriptor.toString()` includes the method and distinguishes
omitted parameter descriptors from an empty array or an array with null entries.
Event sets are discovered on demand from
public listener registration pairs and cached per bean info. The event
comparison covers inherited methods, stop classes, optional getters and
unicast declarations. [Explicit event descriptors](../tests/compare-bean-event-set.sh)
accept listener method names, methods and method descriptors. Generic type
substitution remains pending. SimpleBeanInfo.loadImage
resolves resources against the concrete subclass and decodes synchronously
through ImageIO. Asynchronous toolkit notifications for broken images are
unsupported.
[Event set comparison](../tests/fixtures/BeanEventsProbe.java)
· [Image comparison](../tests/compare-bean-image.sh)
· [BeanInfo comparison](../tests/fixtures/BeanInfoProbe.java)
· [Bean descriptor comparison](../tests/fixtures/BeanDescriptorProbe.java)
· [SimpleBeanInfo comparison](../tests/fixtures/SimpleBeanInfoProbe.java)
· [ConstructorProperties comparison](../tests/fixtures/ConstructorPropertiesProbe.java)

An archive can link a record whose component type is missing. Querying its
components throws `NoClassDefFoundError` with a `ClassNotFoundException`
cause. [Missing record component comparison](../tests/fixtures/MissingRecordComponentProbe.java)

An archive can retain code that creates objects and arrays of optional types.
With a missing dependency, the instruction reports the linkage error when
Java executes it. The exception identifies the missing class or the
symbolic array type, with causes that follow the target release.
[Optional array resolution comparison](../tests/fixtures/OptionalArrayResolutionProbe.java)

Class mirrors report annotation and enum flags for linked classes and
runtime class definitions. `Class.isAnnotationPresent` checks declaration
annotations with runtime retention and follows superclasses for
`@Inherited`. It resolves annotation types through the defining loader.
Standard annotation types such as `Documented`, `Retention`, and `Target`
have runtime declarations. `ElementType` exposes the constants available
in the selected release. Archive classes also expose annotation instances
and element defaults through reflection. Retrieval of instances for classes
defined at run time is in progress.
[Annotation](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/annotation/Annotation.html)
· [AnnotatedElement](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/reflect/AnnotatedElement.html)

The `Class.forName` overloads resolve binary names against the archive and
classes implemented by the JavaWC runtime. The single-argument overload uses
the caller's loader.
The explicit-loader overload initializes the class when requested, and the
module overload checks module identity without initializing the class.
For a custom loader the module lookup acquires the class loading lock
and checks the initiating loader's cache before calling
`findClass(moduleName, name)`. A class from another module yields null.
The linker retains built-in classes identified by literal names, including
array component names, for explicit-loader and module lookups.
Run `tools/low-load bash tests/compare-runtime.sh --module-lookup` to compare
[platform modules](../tests/fixtures/ModuleClassLookupProbe.java) and
[custom loader callbacks](../tests/fixtures/ModuleLoaderProbe.java).
When the compiler proves that the explicit-loader overload receives `false`,
that call resolves the class without retaining its initializer.
Literal names and calls fed by fully initialized, nonescaping local string
arrays use direct lookup when the compiler can resolve every candidate and
preserve loader behavior. Array reads retain their usual bounds checks.
Array names create canonical mirrors through their component types, including
dimensions discovered at runtime. Runtime classes retain their standard Java
module identities. Loading new classfile definitions into a running Wasm
deployment remains in progress.
[Class.forName](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Class.html#forName(java.lang.String,boolean,java.lang.ClassLoader))

Java exceptions use a shared Wasm exception tag carrying the exception
object. Exception handlers follow the classfile table order, including
the catch-all handlers used by `finally`. Null dereferences, invalid
casts, integer division by zero, invalid array lengths, indices and
stores, and explicit `athrow` use this path.

For Java 17, 21 and 25, implicit `NullPointerException` messages identify
the failed field access, invocation, array operation, monitor entry or
`throw`. The compiler uses `LocalVariableTable` names when available.
At forward branches it retains the expression if all paths carry the value
from the same bytecode instruction. For example, `s.substring(flag ? 1 : 2)`
keeps the name of `s`. A choice between two independent loads in
`(flag ? s : t).length()` omits the ambiguous name. Field and array paths
show up to five levels. Java 8 and 11 preserve the older message behavior.
Run `bash tests/compare-runtime.sh --null-detail` and
`bash tests/compare-runtime.sh --null-flow` to compare classes built with
and without debug information.

`Throwable.getCause()`, `addSuppressed()` and `getSuppressed()` synchronize
on the throwable. On Java 8 and 11, `ExceptionInInitializerError`,
`ClassNotFoundException`, `UndeclaredThrowableException` and
`PrivilegedActionException` declare their own unsynchronized `getCause()`.
On Java 17, 21 and 25 they inherit the synchronized method.
Run `bash tests/compare-runtime.sh --initialization-failure` to compare
reflection, exception chains and lock contention. The [class resource
comparison](../tests/compare-throwable-declarations.sh) checks these
declarations in the virtual class files returned by the system loader.

A failed class initializer propagates an `Error` or wraps another throwable
in `ExceptionInInitializerError`. Later uses throw `NoClassDefFoundError`.
For Java 17, 21, and 25, repeated failures for the same class share a cause
with the original exception's type, detail message, stack trace, and
initializing thread name. The saved message follows HotSpot's modified
UTF-8 length limit and excludes implicit null diagnostics. Java 8 and 11
leave the cause unset.
For virtual threads, the saved message identifies the carrier. The
cooperative scheduler models a single carrier named `ForkJoinPool-1-worker-1`.
Run `bash tests/compare-runtime.sh --thread-text` to compare thread display
names and states, including virtual thread initialization failures on
Java 21 and 25.

For Java 17, 21, and 25, `bash tests/compare-runtime.sh --lookup-class` also
checks `Lookup.ensureInitialized` stack frames for invalid arguments,
denied access, failed initialization and retries.
Run `bash tests/compare-runtime.sh --initialization-failure` to compare
repeated uses of a failed class, including failures inherited from a superclass
and exceptions that override `getStackTrace()`.
The [reentrant initialization probe](../tests/fixtures/InitializationReentryProbe.java)
also checks a child initialized successfully while its parent is still
initializing. The child keeps its copied field value after the parent fails.
Run `bash tests/compare-runtime.sh --initialization-reentry` to isolate this
case and the saved diagnostics for long messages and thread names.
For hidden classes, the retry message includes the definition-specific suffix
returned by `Class.getName()`. [Compare hidden class initialization](../tests/compare-hidden-initialization.sh)
checks two definitions of the same class bytes, their array types, and the
saved causes observed by reflection and `Lookup.ensureInitialized`.

Incompatible archive dependencies raise catchable linkage errors when the
affected field access, method invocation, or class literal executes. This
includes removed application members, absent archive classes, access changes,
and changes to whether a member is static. Argument evaluation still occurs
before an invocation fails.

Archive exceptions retain their detail message, cause, and suppressed
exceptions on the WasmGC object. `Throwable.getLocalizedMessage()` and
`toString()` dispatch to overrides in the application. The runtime preserves
the cause when reflection and `CompletableFuture` wrap a thrown exception.
Integer division by zero, missing archive classes, and failed class
initialization supply runtime-generated messages.
[Throwable semantics](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Throwable.html)
· [Class initialization](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.4.2)

[StackWalker](../tests/compare-stack-walker.sh) captures Wasmtime frames at
the call site. Application frames use classfile method descriptors and
bytecode positions mapped to Wasm calls. Generated platform frames can
lack these details. The runtime snapshots the stack eagerly and resolves
declaring classes through the system loader. Hidden and reflection frame
visibility can differ from OpenJDK.

The archive runtime implements `getStackTrace()`, `fillInStackTrace()`, and
`setStackTrace()`. Wasmtime frames resolve to Java class names, methods,
source files, and line numbers from classfile attributes. A rethrow preserves
the original snapshot. Stack trace arrays are copied on read and write.
The trace map can also describe several Java frames for one Wasm function.
For the one-argument and explicit-loader overloads of `Class.forName`,
this preserves the native `forName0` frame and the Java calls above it
when initialization fails. The platform frames use source locations from
the reference builds, which can vary across JDK updates. The Java 17
reference image lacks debug information for `Class`, so the Java frames
show `Unknown Source`. The module version comes from the target profile's
`java.base` descriptor. Run
`bash tests/compare-runtime.sh --initialization-traces` to compare
[initialization traces](../tests/fixtures/InitializationTraceProbe.java) and
[module information](../tests/fixtures/PlatformFrameProbe.java).

`Throwable.printStackTrace()` writes to
standard error by default and accepts a `PrintStream` or a Servlet response
`PrintWriter`. It prints suppressed exceptions before the cause, abbreviates
shared frames, and detects cycles by Java object identity. For ordinary JARs, if the launch class fails to initialize or its
constructor throws, the launcher calls `printStackTrace()` directly. Exceptions escaping `main`
follow the thread's uncaught exception handler, with the thread group and
default handler as fallbacks. Both launch failures and exceptions escaping
`main` result in exit status 1 even when a handler returns normally. Frames in Rust runtime methods, dynamic class definition, and
additional generated exception messages require further support.
[StackTraceElement](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/StackTraceElement.html)
[JVM classfile and verification specification](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html)
· [JVM initialization procedure](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.5)

## Link existing Wasm artifacts

Use `javawc-cli run --module NAME=PATH` to load a Wasm provider for an artifact
that imports it. List providers before their consumers when passing multiple
modules. Previously generated components that share a core WasmGC heap can
exchange references while preserving identity and mutations.

## WASI HTTP

### Servlets from binary WARs

Compile a WAR and open the resulting core Wasm deployment in the embedded
Wasmtime host. A WAR can declare its own servlets or contain only static
resources. Use `--servlet app.Hello` to select an explicit entry servlet.

```sh
javawc-cli compile --java-version 21 app.war -o app.wasm
javawc-cli serve --listen 127.0.0.1:8080 app.wasm
```

Use `--wasi-http-component` to package the same Servlet deployment as a
WASI HTTP 0.2 Component. The Component exports `wasi:http/incoming-handler`
and imports JavaWC's versioned Servlet runtime handler. `javawc-cli serve`
provides that runtime import and transfers the request and response resources,
including streaming bodies and trailers.

```sh
javawc-cli compile --wasi-http-component app.war -o app.component.wasm
javawc-cli serve --listen 127.0.0.1:8080 app.component.wasm
```

Use the core Wasm deployment for Servlets that take ownership of a raw
connection through `HttpServletRequest.upgrade()`.
[Servlet Component comparison](../tests/fixtures/ServletComponentIngressProbe.java)

The binary path discovers `@WebServlet`, `@WebFilter`, and `@WebListener`
on classfiles in `WEB-INF/classes` and included `WEB-INF/lib` JARs.
`web.xml` and web fragments take precedence during registration and can
suppress deployment annotations with `metadata-complete`. Annotated
registrations supply URL patterns, servlet-name mappings, initialization
parameters, and servlet startup order.

The host preserves each instance across requests and calls its Servlet
lifecycle methods. It supports initialization
parameters, request paths, headers and query parameters, blocking reads
from `getInputStream()`, and buffered text responses from `getWriter()`.
Filters can implement `Filter` or extend `GenericFilter` or `HttpFilter`.
`GenericFilter.init(FilterConfig)` stores the configuration before calling
the no-argument `init()` hook. `HttpFilter` dispatches HTTP requests to the
protected `doFilter` overload. Its default implementation continues the
chain. Run `bash tests/compare-servlet.sh --filter-bases` to compare a WAR
with three filters against Tomcat in both core Wasm and WASI HTTP component
form. The test also covers early responses and non-HTTP wrappers.

JavaWC serves one context per deployment. The default is the root context.
Use `javawc-cli serve --context-path /shop app.wasm` to mount a binary
Servlet deployment under `/shop`. The same option works
with a packaged WASI HTTP component. Supply a decoded UTF-8 path such as
`--context-path '/team/東京 shop'`. Omit the trailing slash. Empty segments,
`.`, `..`, control characters, backslashes and the delimiters `%`, `?`, `#`
and `;` are rejected. Use `/` for the root context. Recompile older artifacts
to expose the configured path to `ServletContext` during initialization.

The request URI includes the mount path. Servlet and filter mappings,
static resource lookup and dispatch targets use context-relative paths.
The servlet context exposes the decoded mount. The initial request preserves
the incoming spelling of the prefix, including percent escapes and path
parameters. The default session cookie path uses the encoded mount. Run
`bash tests/compare-servlet.sh --context-path` and repeat with
`--context-utf8` to compare both deployments with Tomcat 11.

`--legacy-context-path` compares the same javax WAR with Tomcat 9.
`--legacy-context-utf8` compares the remapped javax WAR with the equivalent
Jakarta WAR on Tomcat 11. For the Japanese mount with a space, JavaWC follows
Tomcat 11 in two cases where Tomcat 9 differs. The include context attribute
keeps the encoded path, and URL rewriting adds the session ID to local links.

`ServletContext.getContext` returns the current context for absolute
paths in the deployment, including paths without a matching servlet.
Null and relative paths return null. The virtual server name is
`JavaWC/localhost`. The request and its HTTP wrapper return null from
`newPushBuilder()` because this ingress does not offer server push.
`HttpServlet.isSensitiveHeader` checks the same case-insensitive prefixes
as Tomcat 11. Run `bash tests/compare-servlet.sh --context-lookup` to
compare context identity, shared attributes, push availability and header
classification over HTTP/1.1.

`ServletContext.getJspConfigDescriptor()` exposes the tag libraries and JSP
property groups merged from `web.xml` and included web fragments. It returns
null when neither is present. Collection getters return independent mutable
copies. Scalar properties retain null for unspecified settings. Run
`bash tests/compare-servlet.sh --jsp-descriptor` to compare the merged
configuration with Tomcat.

### JSP compilation

The WAR compiler translates a subset of JSP at build time. A Rust parser
reads pages from the web root and library `META-INF/resources` directories.
The classfile writer emits servlet methods into an in-memory archive that
the bytecode compiler links into the application Wasm. No JDK, Jasper or
Java source compiler is required on the server. Rebuild the WAR to update a
page. The original resources remain available through `ServletContext`.
Because pages are compiled at build time, `jsp_precompile` is an ordinary
query parameter. It never suppresses rendering or requests recompilation.

The generated [page](../tests/fixtures/pageApi.jsp) implements `HttpJspPage`.
The runtime supplies the HTTP dispatch and calls `jspInit` after storing the
servlet configuration, then `jspDestroy` at shutdown. Each page supplies
its own `_jspService` method. A page directive's `info` attribute sets the
value returned by `getServletInfo()`. Java declarations inside JSP source
remain unsupported. The [hook test](../tests/compare-jsp-lifecycle.sh)
uses an overriding Java class to observe the order of calls.

Supported inputs include template text, page and static include directives,
JSP comments, simple `param`, `header`, `pageScope`, `requestScope`,
`sessionScope`, `applicationScope`
and `initParam` properties, selected Servlet properties through `pageContext`,
`jsp:include` and `jsp:forward` actions, and XML pages with or without
a `jsp:root` wrapper. Deployment supports `<jsp-file>`, property group
patterns, preludes and codas. EL supports null, boolean, signed 64-bit integer
and quoted string literals. In quoted literals and map keys, a closing brace
is ordinary text. A backslash can escape the matching quote or another
backslash. The compiler rejects invalid escapes.
The `empty` operator accepts literals and
string-valued properties such as `${empty param.name}`. Both `${not empty param.name}`
and `${!empty param.name}` negate the result. For request and application
attributes, `empty` checks null, strings, reference arrays, collections and
maps. A zero-length primitive array evaluates to false, as it does on Tomcat.
[Classic JSP and JSP XML dispatch actions](../tests/fixtures/jsp-dispatch)
accept nested `jsp:param` elements with a static name. Both
[`jsp:include`](../tests/fixtures/namedDispatch.jsp) and
[`jsp:forward`](../tests/fixtures/namedDispatch.jspx) can take their target
from `<jsp:attribute name="page">`. In that form, wrap parameters in
`jsp:body`. The named body runs once before parameter evaluation and can
use JSTL tags. The target path
and parameter values can combine literal text and EL expressions. The compiler folds constant URL fragments and appends
parameters in source order after the target's existing query. The Servlet
dispatcher prepends these values to the caller's parameters and restores
the original view after an include. Parameter encoding uses the request
charset, defaulting to ISO-8859-1. With no explicit request encoding, the
dispatcher may reject non-UTF-8 escapes such as `%E9` when the destination
reads the parameters. Set the request charset to UTF-8 to round-trip
Unicode. The page and parameters are evaluated before `flush="true"`
commits output.

The [attribute scopes](../tests/fixtures/scopes.jsp) `requestScope`,
`sessionScope` and `applicationScope` can be saved as writable maps.
They read current Servlet attributes. Assigning a property with
`c:set target` updates the underlying attribute and assigning null removes
it. On a [sessionless page](../tests/fixtures/dynamicScope.jsp), reading
`sessionScope` sees an empty map. Writing a non-null attribute through
that map obtains an HTTP session without making the session visible to
the page.

The compiler resolves [known Servlet getters](../src/java/compiler/emit/jsp/servlet_properties.rs)
on `pageContext.request`, `response`, `out`, `session`, `servletConfig` and
`servletContext` directly. A literal property such as
`${pageContext.response.status}` or `${pageContext.request['method']}`
does not require a page map. Integer, long and boolean properties retain
their types in EL expressions. Saved Servlet references support the same
literal getters after a receiver type check. On a sessionless page,
`${pageContext.session.id}` yields null without creating a session.

The [page scope](../tests/fixtures/scopes.jsp) supports assignment to
a variable, computed writes, iteration over a snapshot and lookup of
attributes created at runtime. Removing an entry through this map clears
the name in all available scopes. An explicit `c:remove scope="page"`
clears only the page binding. A page using the whole map, the EL
`pageContext` object or a literal JSP implicit attribute name uses a
per-render map for all its page variables. The EL context exposes
`request`, `response`, `session`, `page`, `out`, `servletConfig` and
`servletContext` through a read-only map. The resolver attribute has a
page-local identity and exposes no Jasper methods. Java `PageContext`
support remains incomplete.

Each generated page writes through a [JspWriter](../src/wasm/bytecode/servlet/page_writer.rs).
The default capacity is 8,192 UTF-16 code units. The page directive
`buffer` overrides the JSP property group's default. Use `none` for direct
output or an integer followed by `kb` for multiples of 1,024 code units.
The backing array grows on demand. EL exposes `pageContext.out.bufferSize`,
`autoFlush` and `remaining`. When a string fills the buffer, automatic
draining writes to the servlet writer without explicitly flushing it.
With `autoFlush="false"`, filling the buffer raises an IOException that
can be handled by the [error page](../tests/fixtures/jsp-dispatch/writerStrict.jsp).
Combining that setting with `buffer="none"` fails at translation time.
A forward discards pending page output. An [include](../tests/fixtures/jsp-dispatch/writerInclude.jsp)
writes through the parent page buffer. In a [captured JSTL body](../tests/fixtures/capture.jsp)
its output goes to the captured value, even with `flush="true"`.
A forward in a captured body exits the entire page. A forward inside
a discarded tag body remains unsupported.
<a id="jsp-runtime-factory"></a>

The servlet runtime supplies a JSP 4.0 factory. Standalone archives start
with no default factory and can [install their own](../tests/compare-jsp-factory.sh).
Factory-created page contexts bind the servlet, request, response, optional
session and application to the page. Releasing the context drains buffered
output. The [WAR comparison](../tests/fixtures/JspFactoryServlet.java)
checks both session modes, scoped attributes, EL context notifications,
exception propagation and output ordering. The expression factory supports
type coercion and value expressions created from objects. Parsing arbitrary
EL strings at runtime, creating method expressions and selecting an EL
provider through properties remain unsupported. Declaration counts do not
measure these behaviors.

[Application subclasses](../tests/fixtures/JspWriterProbe.java) can extend
`JspWriter` and `BodyContent`. The latter exposes the enclosing writer,
rejects explicit flush and converts an IOException from `clear()` into
an Error when called through `clearBody()`.

[Custom tag classes](../tests/fixtures/JspTagProbe.java) can use
`SimpleTagSupport`, `TagSupport`, `BodyTagSupport` and `TagAdapter` directly.
Ancestor lookup follows the parent chain and the simple tag API unwraps
adapted parents. `TagSupport.getValues()` returns null before the first
assignment and after release. Removing the final entry leaves an empty
enumeration.

[JSTL API comparisons](../tests/compare-jstl-api.sh) cover conditional
and loop tags, indexed and iterated expressions, and direct calls to
`PermittedTaglibsTLV` and `ScriptFreeTLV`. Both validators consume
the XML view from `PageData` with the runtime StAX reader. Malformed XML
diagnostics can differ from the reference SAX implementation.
The `--jsp-jstl-api` WAR checks [configuration lookup](../tests/fixtures/JstlConfigProbe.java)
across four scopes and context parameters, plus [localized messages](../tests/fixtures/JstlLocaleProbe.java).
Invalid locale names can produce different diagnostics.

The [tag metadata probes](../tests/compare-jsp-tagext.sh) exercise the
runtime classes without packaging the JSP API into the application.
`TagData` shares a supplied attribute table and exposes the same
`REQUEST_TIME_VALUE` object through direct access and reflection.
`TagInfo` delegates variable discovery and validation to application
`TagExtraInfo` overrides. Applications can use `TagLibraryValidator`
directly. The page translator does not automatically run TLD validators.
For handlers implementing `JspIdConsumer`, generated pages call
`setJspId` with a stable identifier for each tag occurrence.
The identifier format is specific to javawc.

Classic JSP and JSPX resolve local [TLD functions](../tests/fixtures/pageFunctions.tld)
at build time. Explicit `web.xml` mappings take precedence over discovery
for custom libraries. The compiler also accepts absolute WAR paths, indexes
URI declarations under `WEB-INF` and searches `META-INF` in included web
libraries in deployment order. A [JAR path](../tests/fixtures/pageArchive.jsp)
selects `META-INF/taglib.tld`. The compiler never fetches the URI.
The declared static overload is bound once. The [typed function cases](../tests/fixtures/pageTypes.jsp) cover primitive
conversions, boxed numbers, decimal values, enums and string arrays. Application methods run when the expression is evaluated.
A null return stays null until conversion to text.

[Simple tags](../tests/fixtures/PageGreeting.java) with `body-content=empty`
receive a per-page context, the declared attributes and a `doTag()` call.
The handler shares page variables, Servlet scopes and the current output
writer with the generated page. Attribute setters run in page order.
[PageContext subclasses](../tests/fixtures/ServletPageContext.java) inherit
`getErrorData()` with the Servlet error attribute lookups and casts.
For `body-content=scriptless`, [literal bodies](../tests/fixtures/pageRepeat.jsp)
and [bodies containing EL, JSTL or nested tags](../tests/fixtures/pageDynamic.jsp)
run on each call to `JspFragment.invoke`. They share page variables and use
the supplied writer or the current output. Skipping the body also skips its
side effects. An uncaught `SkipPageException` ends rendering and preserves
output already written. Tags with `dynamic-attributes=true` can receive
unqualified attributes through `DynamicAttributes`. The translator checks
the handler's interfaces before generating the page.

[Classic handlers](../tests/fixtures/PageClassic.java) receive a page context,
a parent and their declared attributes before `doStartTag`. The runtime
supports direct output, skipped and repeated bodies, buffered `BodyTag`
output and `TryCatchFinally` callbacks. A handler is created for each use.
The page context supports `include`, `forward` and a stack of output writers.
[Buffered bodies](../src/wasm/bytecode/servlet/page_writer/buffered.rs)
start with 512 logical UTF-16 units. A supplied writer receives output
directly. The [fragment error case](../tests/fixtures/pageFragmentError.jsp)
checks writer restoration and the exception chain on failed forwarding.
[PageContext.getELContext()](../src/wasm/bytecode/servlet/tag_context/page_el.rs)
lazily creates a context for the page with a variable mapper and a composite
resolver. [A custom tag](../tests/fixtures/PageElTag.java) exercises scoped
attributes, implicit maps, read-only parameters and JavaBean properties.
The public JSP resolvers support implicit objects, scoped attributes,
imported classes and static fields, and unknown identifiers. The
[standalone probe](../tests/fixtures/JspElResolverProbe.java) checks
resolution flags and strict lookup with the JSP 4.0 and EL 6.0 APIs.
A generated page supplies the live maps used by `ImplicitObjectELResolver`.
A standalone application supplying its own `PageContext` does not yet
get these maps. Strict lookup uses the English exception message.
The initial function mapper resolves an unknown name to null. After a
regular inline expression such as `${param.el}`, the mapper itself is null.
The `--jsp-el` suite checks both states in one request. Dynamic property
lookup combined with a larger tag library can substantially increase the
linked Wasm size and cold startup time.

The translator expands [local tag files](../tests/fixtures/jsp-files/pageFile.jsp)
from `/WEB-INF/tags` and [TLD entries](../tests/fixtures/jsp-files/pageFileJar.jsp)
from the WAR or the declaring JAR's `META-INF/tags`. Each invocation has
a separate page scope. The body and named fragments retain their caller's
variables. `jsp:doBody` and `jsp:invoke` can capture output in a string
(`var`) or reader (`varReader`). [Dynamic attributes](../tests/fixtures/jsp-files/pageFileExtra.jsp)
are collected in a page-local map. Recursive expansion and scripting
inside tag files are unsupported. The [variable cases](../tests/fixtures/jsp-files/pageFileVars.jsp)
cover `NESTED`, `AT_BEGIN`, `AT_END` and names supplied by a static attribute.
On exceptional exit, nested variables regain their original bindings.

[Page declarations and scriptlets](../tests/fixtures/pageJava.jsp) and their
[XML equivalents](../tests/fixtures/pageJava.jspx) use the built-in Java
compiler during WAR conversion. A scriptlet can share local variables and
control flow with Java expressions across static text. Intervening EL and
JSP actions separate the Java blocks. Scripting in a tag body is unsupported.
The `scripting-invalid` property also applies to static includes.

[Bean actions](../tests/fixtures/pageBean.jsp) perform a scoped lookup and
run the initialization body only for a new bean. Parameter assignment skips
missing and empty scalar inputs. [Wildcard assignment](../tests/fixtures/pageBeanAll.jsp)
enumerates request parameters in order and considers setters on the declared
bean hierarchy. [Top-level useBean variables](../tests/fixtures/pageBeanLocal.jsp)
retain their Java references in subsequent scriptlets even after the page
attribute is removed. Dynamic `beanName` resolution is unsupported.

The [implicit maps](../tests/fixtures/dynamicScope.jsp) `param`,
`paramValues`, `initParam`, `header` and `headerValues` support assignment
and iteration as read-only maps. Named reads call the Servlet getters
directly. Saved maps also call the getters on each lookup, preserving
case-insensitive header lookup and the Servlet's array sharing behavior
[after a forward](../tests/fixtures/objects.jsp). Repeated request
parameters contribute one entry per name. Use `param.x` for the first
value and `paramValues.x` for the full string array.
Static includes are limited to 64 nested files
and 16 MiB of expanded input per page. Scriptlets remain unsupported.
EL, JSP buffering and the Pages API have partial coverage.

Classic JSP pages can declare `jakarta.tags.core` and `jakarta.tags.functions`
or their `http://java.sun.com/jsp/jstl/` equivalents. The compiler resolves
the declared prefixes, including those from static includes.
[JSPX pages](../tests/fixtures/tags.jspx)
can use the same subset of Core tags and functions through XML namespaces,
including the [legacy URIs](../tests/fixtures/legacyTags.jspx). A prefix
declared on an element is visible only on that element and its descendants.
XML comments and whitespace-only text between tags are ignored. Use
`jsp:text` to preserve spaces or include CDATA.

[Literal result elements](../tests/fixtures/markup.jspx) may contain
JSTL actions and EL expressions. Only the static portions of attribute
values are XML-escaped. Use `fn:escapeXml` for untrusted values in attributes
and `c:out` for untrusted body text. The compiler limits XML nesting to
128 levels inside the wrapper. The default response type is `text/xml`.
A [page without a wrapper](../tests/fixtures/document.jspx) emits an XML
declaration by default. Use `jsp:output` to override this with
`omit-xml-declaration` or to emit a DOCTYPE using `doctype-root-element`,
`doctype-system` and optionally `doctype-public`. These are output strings.
The compiler does not load the referenced DTD.

Both [classic JSP](../tests/fixtures/element.jsp) and
[JSPX](../tests/fixtures/element.jspx) support `jsp:element` with direct
attributes, nested `jsp:attribute` actions and an optional `jsp:body`.
Named attribute bodies run in source order before their `omit` tests.
The default `trim` applies to template text around expressions. Set
`trim="false"` to retain those spaces. With named attributes, put any
element content in `jsp:body`. An explicit empty body produces separate
start and end tags. The compiler folds literal element names and constant
attributes into text. Dynamic names are evaluated again for the closing
tag, so changes made by the body are visible. Dynamic elements do not
automatically escape attribute values. [Custom tags](../tests/fixtures/pageNamed.jsp) also accept named attributes
and `jsp:body`. Each named attribute is rendered once before its setter.
The translator checks required attributes after reading the children and
rejects duplicate names. Named attributes on `jsp:param` remain unsupported.

The compiler lowers
`c:out` and JSTL function calls to servlet bytecode at build time. These operations
require no tag library JAR at runtime. `c:out` escapes XML by default and
accepts literal or dynamic `escapeXml` values. It evaluates the escape
flag before rendering the body. A missing or null value selects the
`default` attribute or the trimmed body. An empty string remains empty.

[Composite attributes](../tests/fixtures/composite.jsp) can mix literal
text with multiple EL expressions in JSTL and JSP actions. A single
expression preserves its type, so `value="${paramValues.x}"` can pass an
array. In a composite such as `value="[${param.x}]-${param.y}"`, expressions
are evaluated once from left to right and null contributes an empty
string. Static variable names and scope names are still required.

The compiler also supports nested `c:if` and `c:choose` actions. The first
matching `c:when` runs, with an optional final `c:otherwise` as fallback.
[Arithmetic expressions](../tests/fixtures/arithmetic.jsp) support unary minus,
`+`, `-`, `*`, `/` or `div`, `%` or `mod`, and `+=` for string concatenation.
The compiler folds numeric literals with Java long or double semantics.
An integer remainder by zero stays in the generated code so a surrounding
`c:catch` can intercept it. Dynamic arithmetic recognizes decimal points and
exponents in numeric strings. Division produces a double for ordinary
numbers and integer zero for two nulls. A BigInteger or BigDecimal operand
selects decimal division with half-up rounding. Decimal remainder uses
double arithmetic. [Numeric conversions](../tests/fixtures/objects.jsp)
preserve integer precision when converting a BigInteger to BigDecimal and
use the exact binary value for floating-point inputs. Character operands
convert through a signed short.

[Comparisons](../tests/fixtures/comparisons.jsp) support `eq`, `ne`, `lt`, `le`,
`gt`, `ge` and their symbolic forms. Two strings compare lexicographically.
An integral operand selects signed 64-bit comparison unless either operand
is floating point. Numeric comparisons convert an empty string to zero.
The compiler preserves the types of numeric literals, loop counters and
JSTL function results through comparisons and scoped assignments.
Boolean equality accepts case-insensitive strings. A null left operand of
`<` or `>` skips evaluation of the right operand. Two nulls satisfy `<=`
and `>=`. BigDecimal equality includes scale, while ordering compares the
numeric values. Enum and application object conversions remain incomplete.

[Stored lambdas](../tests/fixtures/closures.jsp) retain the enclosing lambda
arguments and read page variables at invocation time. Immediate lambda calls
compile directly to helper methods. For a computed Bean property, the
compiler can resolve both alternatives of a conditional expression when
each is a literal name. Fully dynamic Bean property names remain unsupported.
[Logical expressions](../tests/fixtures/logical.jsp) support parentheses,
`!` / `not`, `&&` / `and`, `||` / `or` and nested `?:`. The compiler emits
branches so that skipped operands and unselected alternatives never run.
A conditional can return a null or an array to `c:out` or `fn:length`.
EL nesting is limited to 64 levels.
With a static `var`, `c:if` records its Boolean result before executing the
body.

[Scoped variables](../tests/fixtures/scopes.jsp) support `c:set`, `c:remove`
and `c:if` with a literal variable name and an optional scope. An unqualified
name searches page, request, session and application attributes in order.
Outside the whole-map path, static names use method locals.
[Computed page keys](../tests/fixtures/dynamicScope.jsp) such as
`${pageScope[param.key]}` use a per-render array and a compiler-generated
lookup by Java string hash and exact name. A missing page key yields null
even if a request attribute has that name. Sessionless pages skip
session lookup and reject explicit writes to session scope. A non-null
assignment defaults to page scope. A null assignment or removal without
a scope clears the name in every available scope. The [target form of `c:set`](../tests/fixtures/objects.jsp)
updates a Map or a JavaBean. A null value removes a map entry. For a bean,
the WAR compiler uses literal property names and generates direct calls
to public instance accessors found in the deployment. It prefers boolean
`isX` getters and matches overloaded setters to the getter type when
unambiguous. EL can read a property through an unqualified or scoped
name such as `${settings.title}` or `${requestScope.settings.title}`.
[Indexed expressions](../tests/fixtures/objects.jsp) can chain map lookups,
bean getters, list elements and primitive or reference array elements.
For example, `${requestScope.settings.numbers[1]}` retrieves an array from
a bean and reads the second element. A missing receiver skips evaluation
of the index expression. Negative and out-of-range positions yield null.
Map subscripts retain the key type, so `${keyed[1]}` and `${keyed['1']}`
can refer to different entries. Request parameters, headers, initialization
parameters and request, session and application attributes accept computed
keys. Bean accessors still require static names. The `headerValues` implicit
object exposes repeated HTTP headers as string arrays in request order,
including for computed header names. A missing header yields an empty array.
Custom BeanInfo and full EL coercion remain incomplete.

[Cookie expressions](../tests/fixtures/cookies.jsp) such as
`${cookie.id.value}` and `${cookie[param.key].name}` look up the first
case-sensitive match in the request's cookie array. Missing cookies yield
null. Literal cookie property names resolve to Servlet accessors at build
time. A `c:set` targeting a cookie updates the same request object.
`fn:length(cookie)` counts duplicate names. A variable holding the entire
implicit object exposes a read-only map. Its size includes duplicate
names, while iteration yields the first cookie of each name once.
For example, `id=first; id=second; flag=` has length three and yields
two entries. Only WARs using the whole map need the generated helper class.

[`c:catch`](../tests/fixtures/catching.jsp) catches a Throwable in the page
method. An optional static `var` receives the exception in page scope on
failure and is removed on success. Earlier output and assignments remain
visible. A loop that exits exceptionally clears its iteration variable.
The compiler does not yet reproduce every Jasper exception wrapper or
message.

[Buffered tag bodies](../tests/fixtures/capture.jsp) in `c:set` and `c:out`
can contain template text, EL expressions and nested supported Core tags.
A `c:set` assignment takes effect after its body finishes. A `c:out` body
runs only when the value is null and no default is specified. Both trim
the rendered string before assignment or XML escaping. Updates to page
variables in the body remain visible outside it. The compiler folds short
constant bodies and emits a single expression directly. It rejects
`jsp:include` and `jsp:forward` inside a buffered body.

[JSTL URLs](../tests/fixtures/urls.jsp) support `c:url`, `c:param` and
`c:redirect`. The runtime encodes names and values with the response
charset, including [ISO-8859-1](../tests/fixtures/urlLatin.jsp). It inserts
new parameters in source order before an existing query. Relative URLs
pass through the response's [session URL encoder](../tests/fixtures/urlSession.jsp).
Absolute URLs bypass session rewriting. A redirect ends page execution.

[Local imports](../tests/fixtures/imports.jsp) use
a response wrapper to isolate the included servlet's output. Repeated
imports of the same static file differ on Tomcat 11.0.27, which can send
the final body directly to the page even with `var` set. javawc stores
the text in the scoped variable. [Absolute
imports](../tests/fixtures/importRemote.jsp) open a URL connection at request
time. A literal scheme or an unambiguous literal prefix selects the generated
path at build time. The tag supports nested parameters, scoped results and a
body-scoped reader. Rebuild the runtime with the compiler for the new
`jstl-url` modes.
Tomcat 11.0.27 sends an empty redirect body. The current javawc Servlet
response sends a plain-text note. The comparison checks these bodies
separately and compares the status and Location directly. Invalid explicit
context paths currently raise `IllegalArgumentException`. Rebuild the
runtime alongside pages using the new `jstl-url` import.

[JSTL iteration](../tests/fixtures/iteration.jsp) supports numeric ranges
with `begin` and `end`, `c:forEach` over comma-separated strings and
[Servlet attributes](../tests/fixtures/objects.jsp), and `c:forTokens`
with a delimiter string. Arrays are indexed directly. Collections, map
entries, iterators and enumerations are traversed incrementally. The end
index is inclusive. A positive `step` skips intervening elements before
the body runs. The loop exposes `var`, map entry `key` and `value`, and
direct `varStatus` properties (`current`, `index`, `count`, `first`, `last`,
`begin`, `end`, `step`). These properties use local variables. The
[status object probe](../tests/fixtures/loopStatus.jsp) covers passing
`LoopTagStatus` to a JavaBean, aliases, computed properties and scope cleanup.
Deferred expressions and full JSP
exception mapping for invalid dynamic bounds remain unsupported.

[JSTL SQL updates](../tests/fixtures/sqlUpdate.jsp) accept an existing JDBC
`DataSource` and bind ordinary and date parameters to a prepared statement.
[Queries](../tests/fixtures/sqlQuery.jsp) and [ResultSupport](../tests/compare-jstl-result.sh)
materialize named and indexed rows, including SQL nulls. [Transactions](../tests/fixtures/sqlTransaction.jsp)
share one connection and restore its isolation level. Dynamic isolation and
[URL-based data sources](../tests/fixtures/sqlSource.jsp) await verification.
String lookup by JNDI name with a comma-delimited JDBC fallback is
implemented and awaits verification.

[JSTL XML](../tests/fixtures/xmlTags.jsp) translates parsing, XPath output,
assignment, conditionals and iteration into DOM and XPath calls.
[Transformation tags](../tests/fixtures/xmlTransform.jsp) call the JAXP
transformer described below. For `x:forEach step="2"`, javawc visits the first
and third nodes as specified by [Jakarta Tags](https://jakarta.ee/specifications/tags/3.0/tagdocs/x/foreach).
Tags 3.0.1 on Tomcat visits the second and third in this fixture. [XML filters](../tests/fixtures/xmlFilter.jsp) use
the SAX reader supplied to the JAXP identity transformer, pending comparison.

The Formatting library supports `fmt:requestEncoding` in
[classic JSP](../tests/fixtures/requestEncoding.jsp) and
[JSPX](../tests/fixtures/requestEncoding.jspx) using `jakarta.tags.fmt`
or `http://java.sun.com/jsp/jstl/fmt`. An explicit value calls the Servlet
request setter. Without a value, the tag preserves an existing encoding
or looks up `jakarta.servlet.jsp.jstl.fmt.request.charset` in the session,
defaulting to ISO-8859-1 if the attribute is absent. A sessionless page
cannot perform that lookup. Set the encoding before reading parameters.
The [Servlet request contract](https://jakarta.ee/specifications/webprofile/11/apidocs/jakarta/servlet/ServletRequest.html#setCharacterEncoding(java.lang.String))
makes later calls ineffective. Tomcat 11.0.27 changes the reported name
after form parsing but retains the decoded values. Unsupported encodings
raise the Servlet exception directly without a JSP exception wrapper.

[`fmt:setTimeZone`](../tests/fixtures/setTimeZone.jsp) accepts a zone ID
or an existing `TimeZone` object. Null, blank and unknown IDs resolve to
GMT. Existing objects retain their identity. The default scope is page.
Without `var`, the tag writes `jakarta.servlet.jsp.jstl.fmt.timeZone`
with the appropriate `.page`, `.request`, `.session` or `.application` suffix.
With `var`, it stores the object under that name in the selected scope.
EL can read `ID`, `rawOffset` and `DSTSavings` and write the first two.
The [JSPX comparison](../tests/fixtures/setTimeZone.jspx) checks the
public `TimeZone.setRawOffset` call independently because reflective
access to the JDK's internal `ZoneInfo` setter can fail on Tomcat.

[`fmt:formatDate`](../tests/fixtures/formatDate.jsp) and
[`fmt:timeZone`](../tests/fixtures/formatDate.jspx) use the runtime's
`DateFormat` and `TimeZone` APIs. An explicit nonempty time zone takes
precedence over the innermost enclosing tag, followed by the page,
request, session and application settings and the context parameter.
A null date removes the named result in its scope or produces no output.
The compiler resolves literal `type`, `dateStyle` and `timeStyle` values
at build time. The pattern and zone can be EL expressions.
Without a configured locale, the first request locale is used if
`Accept-Language` is present. When no locale or fallback is available,
the output is `Date.toString()`. The [locale comparison](../tests/fixtures/formatLocale.jsp)
checks request preferences in order and the configured fallback locale.

The translator also lowers [locale selection, date
parsing and dynamic styles](../tests/fixtures/parseDate.jsp), [number
formatting and parsing](../tests/fixtures/numbers.jsp), and [message bundles
and parameters](../tests/fixtures/messages.jsp). The [bundle selection probe](../tests/fixtures/bundleLocale.jsp) covers
ordered request preferences, configured fallback, root and missing bundles.
The runtime implements the three public constructors and both getters of
`jakarta.servlet.jsp.jstl.fmt.LocalizationContext`. EL reads bundle entries
through `ResourceBundle.getObject`, including dynamic keys.

Date and number parsing failures retain their cause in `JspException`.
The default language selects English or Japanese diagnostics independently
of the parsing locale. The same rule applies to invalid dynamic types
and styles. Set `JAVAWC_JSP_LANGUAGE=ja` for the Japanese JSP comparison.
Negative dynamic loop bounds and nonpositive steps raise `JspTagException`
before the [loop body](../tests/fixtures/iteration.jsp) runs.
Compiled JSTL integer arguments preserve the distinction between a
numeric object and a string. For example, the number `1.9` narrows to
`1`, while the string `"1.9"` raises `ELException` as a loop bound.
Null and the empty string both convert to zero.

The Functions library supports nested calls on string expressions. The
compiler recognizes `contains`, `containsIgnoreCase`, `endsWith`, `escapeXml`,
`indexOf`, `join`, `length`, `replace`, `split`, `startsWith`, `substring`,
`substringAfter`, `substringBefore`, `toLowerCase`, `toUpperCase` and `trim`.
String lengths and offsets count UTF-16 code units. A negative substring
end means the end of the string. [`split`](../tests/fixtures/functions.jsp)
returns a fresh `String[]` that can be assigned with `c:set`, indexed,
iterated with `c:forEach`, tested with `empty` or passed to a Bean setter.
An empty input gives one empty string. An input containing only delimiters
gives an empty array. A direct `fn:length(fn:split(...))` counts tokens
without allocating the result array. Use
`${fn:join(fn:split(param.tags, ',;'), '|')}` to render the tokens.
For request and application attributes, `length` counts array elements,
collection items or map entries. It consumes iterators and enumerations.
`join` accepts arrays, including repeated parameters such as
`${fn:join(paramValues.x, '|')}`. The comparison covers `String[]`, `Object[]`
and `int[]`. General EL coercion and invalid argument exceptions remain
incomplete.
Calls are limited to 64 expression levels, including the leaf argument.

Run `bash tests/check-jsp.sh` to check translation and error locations.
`bash tests/compare-servlet.sh --jsp-only` and `--jsp-pages` compare the same
WAR on Tomcat 11.0.27, core Wasm and a WASI HTTP component. The reference
server uses tomcat-embed-jasper and tomcat-embed-el 11.0.27 and ECJ 3.46.100
from the local Maven repository. Set `JAVAWC_JASPER` and `JAVAWC_ECJ` to
override the reference JAR paths.
`bash tests/compare-servlet.sh --jsp-tags` also packages Jakarta Tags API
3.0.2 and the GlassFish implementation 3.0.1 for Jasper. Override their
paths with `JAVAWC_TAGS_API` and `JAVAWC_TAGS_IMPL`.

During startup, `ServletContext.addJspFile(name, path)` copies the class
and initialization parameters of the servlet named `jsp`, sets `jspFile`
to the context-relative path starting with `/`, and returns a dynamic
registration. Without a configured handler, the registered class name
defaults to `org.apache.jasper.servlet.JspServlet`. A WAR can provide its own
handler. This dynamic registration does not trigger JSP translation.
Run `bash tests/compare-servlet.sh --dynamic-jsp-file` or `--legacy-jsp-file`
to compare dispatch and parameter isolation with Tomcat 11 or 9.
The `--startup-servlets` case checks the default registration.

Each servlet registration tracks its own `UnavailableException` state.
For direct requests, the failure that starts a temporary outage returns
503 with a dated `Retry-After` header. A permanent failure returns 404
and unloads the initialized servlet. Subsequent requests during either
outage return 404, matching Tomcat 11.0.27. After a temporary outage,
the next request retries failed initialization or reuses the initialized
servlet. Run `bash tests/compare-servlet.sh --unavailable` to compare
startup, lazy initialization, service failures and recovery in both Wasm
formats against the same WAR on Tomcat.
Use `--dynamic-unavailable` for Jakarta Servlet on Tomcat 11 and
`--legacy-unavailable` for javax.servlet on Tomcat 9. These cases also
check that two registrations of one servlet class can recover independently.

Registered filters participate in direct request dispatch. URL mappings
run first, followed by servlet-name mappings. A filter can wrap the
request or response, or finish the response
itself. The wrapper classes delegate the request and response operations
provided by the binary runtime.

`getOutputStream()` supports blocking byte and byte-array writes, `flush()`,
`close()`, and the Servlet `print()` and `println()` overloads. Those overloads
encode ISO-8859-1 and `println()` appends CRLF. A response can select either a
writer or a binary stream. `resetBuffer()` preserves that selection and
`reset()` clears it along with the status and headers. A flush or an
overflowing response buffer commits the status and headers and starts
sending body frames while the Servlet continues to run. Writes wait for
space in the transport queue and can process ready HTTP callbacks on the
same WasmGC store in the meantime.
[Jakarta ServletResponse](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/ServletResponse.html)

`ServletContext` exposes the application's default response charset from
`web.xml` and can update it during startup. Explicit response charset settings
take precedence before `getWriter()` or commit. The writer retains its selected
charset across `resetBuffer()`. A full `reset()` clears the writer selection
so the next writer uses the effective response charset.
[Servlet response encoding comparison](../tests/fixtures/ServletResponseEncodingProbe.java)

`HttpServletRequest.getCookies()` exposes the incoming cookies, including
multiple values with the same name. `HttpServletResponse.addCookie()` writes
individual `Set-Cookie` fields with expiry and Servlet cookie attributes
such as `SameSite` and `Partitioned`. `Cookie` supports cloning and equality.
Its read-only attribute map reflects subsequent changes and performs
case-insensitive key lookup. The `Cookie` value API also works in a normal JAR command.
[Servlet cookie comparison](../tests/fixtures/ServletCookieProbe.java)
· [Standalone cookie comparison](../tests/compare-servlet-cookie-standalone.sh)

`HttpServletRequest` can enumerate header names and repeated values.
`getIntHeader()` reads signed decimal integers and `getDateHeader()`
accepts the three HTTP date formats, including dates before the Unix epoch.
The shared date parser handles numeric offsets, common time zone names
and lenient calendar normalization. Compare the response and error text
using `bash tests/compare-servlet.sh --date-headers` for Tomcat 11 and
`--legacy-date-headers` for Tomcat 9.
The Wasmtime server exposes header names in lowercase.
[Servlet request header comparison](../tests/fixtures/ServletRequestHeaderProbe.java)

`getLocale()` and `getLocales()` share the same request-local preferences.
Use `javawc-cli serve --max-locales COUNT` for Tomcat's connector
`maxLocaleCount` behavior. The default is 10. The host reads one more
positive-weight entry than the limit across all `Accept-Language` fields,
then sorts by decreasing quality with header order breaking ties. On
overflow, the first accessor throws `IllegalArgumentException`. Later
calls return the cached preferences up to the limit. Zero reports any
positive-weight preference and falls back to the default locale after
the exception. A request without usable preferences returns the default
locale directly. Use `-1` for unlimited entries within the HTTP header
limits. Recompile older WAR images that import `servlet-request-locales`
to change their fixed limit.

By default, scripts such as `Hant` are stored as legacy variants. Pass
`-Dorg.apache.tomcat.util.http.parser.StandardAcceptLanguageParser=true`
to `javawc-cli serve` to use the runtime's `Locale.forLanguageTag` parser.
The deployment reads the flag once at startup. This mode preserves script,
Unicode locale extensions and private-use subtags. Run
`bash tests/compare-servlet.sh --standard-locales` to compare both
deployment formats with Tomcat. Use `--locale-limits` to exercise
positive, zero and unlimited settings.

`Locale.LanguageRange.parse(String)` handles weighted language priorities and
returns a mutable list. The application parser and the Servlet container
parser have separate rules for invalid input. The two-argument
`parse` applies `mapEquivalents` after expanding built-in aliases. Rust
selects the longest matching subtag prefix. The guest reads the original
map key and preserves each replacement's order, the unmatched suffix,
and the original weight. Unmatched ranges retain their object identity.
Keys and input ranges are read through collection snapshots, so custom
collections that distinguish iteration from `toArray()` can observe a
different access pattern.

The alias tables track specific OpenJDK updates. Java 8 also retains
suffixes from earlier expansions of multi-valued aliases within a runtime.

| Target | OpenJDK data source | Registry date | Keys |
| --- | --- | --- | ---: |
| 8 | [8u472-b08](https://github.com/openjdk/jdk8u/blob/jdk8u472-b08/jdk/make/data/lsrdata/language-subtag-registry.txt) | 2019-09-16 | 257 |
| 11 | [11.0.29+7](https://github.com/openjdk/jdk11u/blob/jdk-11.0.29%2B7/make/data/lsrdata/language-subtag-registry.txt) | 2025-05-15 | 783 |
| 17 | [17.0.17+10](https://github.com/openjdk/jdk17u/blob/jdk-17.0.17%2B10/make/data/lsrdata/language-subtag-registry.txt) | 2025-05-15 | 783 |
| 21 | 21.0.2+13 `lib/src.zip` | 2023-05-11 | 773 |
| 25 | 25.0.2 `lib/src.zip` | 2025-05-15 | 783 |

Regenerate the tables with the two source archives and the registry files
linked above. The generator verifies that the Java 11 and 17 outputs match
the Java 25 table byte for byte before sharing it. Other patch levels may
have different aliases.

```sh
python3 tools/locale-equivalents.py "$JDK21/lib/src.zip" "$JDK25/lib/src.zip" \
  --registry 8 "$REGISTRY8" --registry 11 "$REGISTRY11" --registry 17 "$REGISTRY17"
```

`Locale.filter` and `filterTags` implement all five filtering modes.
`lookup` and `lookupTag` shorten each range at subtag boundaries and skip
dangling extension keys. The Java 8 profile lowercases ordinary matches.
For a wildcard filter, Java 8 retains duplicates, Java 11 and 17 restart in
candidate order, and Java 21 and 25 keep prior matches first. The comparison
option for parsing and matching is `tests/compare-runtime.sh --locale-ranges`.
The three probes passed on OpenJDK 25.

`Locale` uses fixed-width ISO tables extracted from OpenJDK 25 with
`python3 tools/locale-iso.py "$JAVA_HOME/lib/src.zip"`. Java 8 adds AN (ANT)
for the Netherlands Antilles. The array methods return defensive copies.
Java 9 and later expose cached immutable country sets for all three
`IsoCountryCode` constants. The runtime represents the constants with a
single enum class. Reflection on constant-specific subclasses differs from
OpenJDK. The comparison with `tests/compare-runtime.sh --locale-iso` passed
on OpenJDK 8 and 25.

The runtime stores each `Locale.Builder` in a Wasmtime external reference.
Each call to `build()` creates a separate snapshot. The builder keeps private
use subtags until that point, so `clearExtensions()` also removes any variant
introduced by `x-lvariant`. The [builder comparison](../tests/fixtures/LocaleBuilderProbe.java)
in `tests/compare-runtime.sh --locale-builder` passed on OpenJDK 25.

Java 21 and 25 expose `Locale.caseFoldLanguageTag`. It checks the full tag
and preserves variant spelling and extension order. Invalid tags raise
`IllformedLocaleException`. The Java 21 profile uses the original message
prefix and an error index of -1. Java 25 includes the position of the first
invalid subtag. The comparison in `tests/compare-runtime.sh --locale-case-fold`
passed on OpenJDK 21 and 25.

The same extension lookup serves request locales and ordinary Java locales.
`getUnicodeLocaleType` distinguishes missing keys from empty types and keeps
multi-subtag values intact. Extension keys, Unicode attributes and Unicode
keyword names are exposed as unmodifiable sets. Private-use subtags do
not contribute additional keys. The [standalone comparison](../tests/fixtures/LocaleExtensionProbe.java)
passed on OpenJDK 25 with `tests/compare-runtime.sh --locale-extensions`.
Run `bash tests/compare-servlet.sh --locales` to compare
[the same WAR](../tests/fixtures/ServletRequestLocaleProbe.java) on Tomcat,
the core Wasm server, and the WASI HTTP component.

Binary Servlet requests expose the HTTP protocol, authority, request URL, and
local and remote socket addresses and ports. The request URL follows the
effective dispatch path. Legacy Servlet 2.2 and 2.3 deployment descriptors
set the effective Servlet version. The built-in server currently accepts
cleartext HTTP.
[Servlet request origin comparison](../tests/fixtures/ServletOriginProbe.java)

`getContentLengthLong()` reports the declared request body length without
reading the body. It returns `-1` for unknown length. `getContentLength()`
also returns `-1` for sizes at or above `Integer.MAX_VALUE`, matching Tomcat.
Unauthenticated binary requests expose no authentication type, user,
or principal, and role checks return false.
[Servlet request metadata comparison](../tests/fixtures/ServletRequestMetadataProbe.java)

`ServletContext.setInitParameter()` and `setSessionTimeout()` can be
used by authorized startup callbacks. Existing init parameters keep their
values. New sessions receive the final context timeout, and existing sessions
retain their own setting.
[Servlet context settings comparison](../tests/fixtures/ServletContextSettingsProbe.java)

`ServletContext.getServletRegistration()`, `getServletRegistrations()`,
`getFilterRegistration()`, and `getFilterRegistrations()` expose registrations
from merged deployment descriptors and annotations. Applications can inspect names,
class names, init parameters, mappings, and the descriptor's Servlet run-as
role. Returned collections are detached from the deployment registry.
[Servlet registration comparison](../tests/fixtures/ServletRegistrationProbe.java)

During startup, Servlet and Filter registrations accept `setInitParameter()`
and `setInitParameters()`. The corresponding config sees successful updates.
A bulk update with any conflict leaves the parameter map intact. Both setter
methods reject changes after context initialization.
[Registration initialization comparison](../tests/fixtures/ServletRegistrationInitProbe.java)

`ServletRegistration.addMapping()` adds URL patterns to a registered Servlet
during startup. Routing and `getMappings()` share the updated mapping table.
A batch with a pattern owned by another Servlet leaves the routes intact.
[Dynamic mapping comparison](../tests/fixtures/ServletDynamicMappingProbe.java)

`FilterRegistration` accepts startup mappings for servlet names and URL
patterns. Its dispatcher types and before or after setting control filter
selection and order. The registration getters return independent snapshots
of the current mappings.
[Filter mapping comparison](../tests/fixtures/ServletFilterMappingProbe.java)

During startup, servlet and filter registrations accept `setAsyncSupported()`.
Servlet registrations also accept `setLoadOnStartup()`. The final startup
settings control eager initialization and asynchronous dispatch eligibility.
[Dynamic lifecycle comparison](../tests/fixtures/ServletDynamicLifecycleProbe.java)

`ServletContext.createServlet()`, `createFilter()`, and `createListener()`
construct deployment classes through public no-argument constructors.
Registration and initialization remain separate operations. Listener
creation validates the Servlet listener interfaces.
[Servlet component factory comparison](../tests/fixtures/ServletComponentFactoryProbe.java)

During startup, `ServletContext.addServlet` accepts an existing servlet,
a class, or a binary class name. The runtime sorts eager registrations with
descriptor entries by load-on-startup priority. It initializes lazy servlets
on first dispatch. Supplied instances go directly to `Servlet.init` without
another `@PostConstruct` call. Class and name registrations use public
no-argument constructors from the deployment. Dynamic registrations support
URL mappings, named dispatch, filter mappings and programmatic security.
A supplied servlet receives `destroy()` on permanent failure. Its
`@PreDestroy` callbacks run only for declaring classes whose lifecycle
metadata the container has already processed for a managed instance.

Use `bash tests/compare-servlet.sh --dynamic-servlets` or `--legacy-servlets`
to compare with Tomcat 11 or 9. The `--startup-servlets` case registers all
servlets from a container initializer in a WAR without `web.xml`.

During startup, `ServletContext.addFilter` accepts a filter instance, class,
or binary class name. For class and name registrations the runtime constructs
a filter from the deployment using a public no-argument constructor. Supplied
instances retain their state. Dynamic filters share the registration catalog
and request chain with descriptor filters. URL matches run before servlet-name
matches, and a filter matching both runs once per dispatch.
Run `bash tests/compare-servlet.sh --dynamic-filters` or
`bash tests/compare-servlet.sh --legacy-filters` to compare with Tomcat 11 or 9.

During startup, `ServletContext.addListener` accepts an existing listener,
a class, or a binary class name. The compiler resolves public concrete listener
classes with public no-argument constructors in the deployment. The runtime
retains each instance across requests and delivers context, request, session,
attribute and session ID events. Context listeners must be added before
`contextInitialized` begins. Run `bash tests/compare-servlet.sh --dynamic-listeners`
or `bash tests/compare-servlet.sh --legacy-listeners` to compare startup,
request ordering and shutdown with Tomcat 11 or 9.

`HttpServlet` dispatches through the application override of
`getLastModified()`. A conditional GET can return 304 before `doGet()`.
HEAD still dispatches to `doHead()`. The runtime preserves an existing
`Last-Modified` response field and formats dates set by
`setDateHeader()` or `addDateHeader()` in GMT.
[Conditional Servlet comparison](../tests/fixtures/ServletConditionalRequestProbe.java)

`HttpServlet` dispatches PATCH to `doPatch()` and OPTIONS to `doOptions()`.
Default OPTIONS reports the methods implemented or inherited by the servlet.
HTTP 405 responses provide `Allow` and preserve an application-supplied value.
[Servlet method comparison](../tests/fixtures/ServletHttpMethodsProbe.java)

`HttpServletResponse` exposes named fields and snapshots of header names
and values. Lookup is case-insensitive. Name enumeration retains the
spelling set by the application and value snapshots preserve insertion
order. `setIntHeader()` and `addIntHeader()` write signed decimal values.
[Servlet response header comparison](../tests/fixtures/ServletResponseHeaderProbe.java)

Ordinary HTTP/1.1 response headers use Latin-1 bytes. Header getters
expose values outside Latin-1 until commit. At commit the runtime drops
each unrepresentable occurrence and keeps the other values for the same
name. Control character checks still apply. Run
`bash tests/compare-servlet.sh --header-octets` for Jakarta and Tomcat 11
or `--legacy-header-octets` for the javax alias and Tomcat 9.

Run `bash tests/compare-servlet.sh --fixed-length` or `--legacy-fixed-length`
to compare declared lengths with the bytes sent on close. A short servlet
response retains its declared length so clients can detect truncation.
With a persistent connection JavaWC closes immediately after the short
body. Tomcat 11 kept the connection open for the full 1.5-second probe.

Run `bash tests/compare-servlet.sh --session-cookie-order` or
`--legacy-session-cookie-order` to compare the order of generated and
application cookies. For repeated session cookies in a request the runtime
selects the first ID of a live session. When every ID is stale,
`getRequestedSessionId()` exposes the last one. The container replaces
matching response session cookies in place. An existing session can change its ID after commit without sending
another cookie.

Run `bash tests/compare-servlet.sh --writer-surrogates` or
`--legacy-writer-surrogates` for byte comparisons against Tomcat. The host
holds a high surrogate across writes and flushes. Reset clears it and a
dangling final high surrogate contributes no bytes at response completion.

Run `bash tests/compare-servlet.sh --response-reset` or `--legacy-response-reset`
to compare session cookies after session creation and ID rotation. A full
response reset discards a pending cookie and keeps the session alive.
Buffer resets and failed resets after commit preserve the cookie.

`ServletResponse.setLocale()` preserves the supplied locale and selects a
charset from the deployment's locale mappings when the response encoding
and Writer are still configurable. The response writes `Content-Language`
when it commits.
[Servlet response locale comparison](../tests/fixtures/ServletResponseLocaleProbe.java)

The binary runtime implements `Buffer`, `ByteBuffer`, `CharBuffer`, `IntBuffer`,
`LongBuffer`, and `ByteOrder` with state and storage in WasmGC. `ByteBuffer` supports
array-backed and direct allocation, shared slices and duplicates, read-only
views, and primitive and bulk reads and writes. `CharBuffer` supports
array backing, live read-only `CharSequence` backing, shared views, and
character transfers. [`CharBuffer.chars()`](../tests/fixtures/IntSourcesProbe.java)
binds a shared slice on first use. Traversal reads UTF-16 code units without
advancing the buffer position, including for byte-backed character views.
[`ByteBuffer.alignmentOffset` and `alignedSlice`](../tests/fixtures/BufferAlignmentProbe.java)
use the logical byte address of the view in WasmGC. The Java 11, 17 and 21
profiles allow heap alignment up to eight bytes. Java 25 permits only a
one-byte unit for heap buffers. Direct buffers use virtual base addresses,
so offsets for large alignment units can differ from a native allocation.
Native memory mapping remains in progress.
[Java ByteBuffer](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/ByteBuffer.html)

`ByteBuffer.asIntBuffer()` and `asLongBuffer()` share the underlying bytes and
capture the byte order and starting offset. Both buffer types support element
access, bulk transfers, read-only views, slicing, and compaction. Transfers
across overlapping views preserve the original source elements.
[IntBuffer comparison](../tests/fixtures/IntBufferProbe.java)
· [LongBuffer comparison](../tests/fixtures/LongBufferProbe.java)

`MethodHandles.arrayElementVarHandle` and the `ConstantBootstraps.arrayVarHandle`
bootstrap support plain `get` and `set` on all eight primitive array types,
reference arrays and multidimensional arrays. They access the same WasmGC
array as Java array instructions. Reference stores check the actual array
component type. On Java 17 and later profiles, `withInvokeExactBehavior()`
checks the entire call signature, including the index type. Run
`bash tests/compare-runtime.sh --array-var-handle` to compare the selected
profile with OpenJDK.

Field and array element handles support volatile, acquire/release and opaque
reads and writes, `compareAndSet`, the weak comparison variants and
`compareAndExchange` with its acquire and release variants. The cooperative
scheduler runs the comparison and conditional write without switching guest
threads. Weak comparisons use the same strong operation. References compare
by identity and floating-point values compare by raw bits. Java 11, 17 and
21 also support aligned comparisons on byte-array views of int, long, float
and double. The Java 25 profile limits these views to plain access.
Run `bash tests/compare-runtime.sh --var-handle-compare` to exercise these
operations and a two-thread retry loop.

`getAndSet`, `getAndAdd` and the three `getAndBitwise` operations return the
previous value. Each supports acquire and release variants. Numeric handles
support addition, including wrapping arithmetic for narrow integers.
Boolean and integral handles support bitwise updates. Reference handles
support exchange. Run `bash tests/compare-runtime.sh --var-handle-update`
to compare all 15 methods, including the byte-array view restrictions
and the values returned to two cooperating threads.

`VarHandle.AccessMode` exposes all 31 constants in Java enum order.
`methodName()` and `valueFromMethodName()` map between modes and method
names. `isAccessModeSupported` checks the handle kind, variable type,
field modifiers and Java profile. `accessModeType` returns the call
signature even when the handle does not support the selected operation.
Run `bash tests/compare-runtime.sh --var-handle-modes` to compare these
queries for nine handles with OpenJDK.

`MethodHandles.byteBufferViewVarHandle()` uses absolute byte indices and
the byte order supplied to the factory. Reads and writes respect the buffer
limit and preserve its position. Slices, duplicates and mapped views share
the underlying storage. Ordered access checks alignment including the
slice or mapping offset. On the Java 25 profile, ordered operations on
heap buffers throw `IllegalStateException`. Direct buffers support aligned
ordered operations. Read-modify-write operations run without a guest thread
switch. This does not guarantee atomic updates across processes mapping
the same file. Run `bash tests/compare-runtime.sh --buffer-var-handle` to
compare the output and mapped file bytes with OpenJDK.

`MethodHandles.byteArrayViewVarHandle()` supports plain typed reads and writes
of `char`, `short`, `int`, `long`, `float`, and `double` over a byte array. The
view captures its byte order. The runtime checks alignment-independent bounds
and adapts typed call sites, including exact invocation on Java 17 and later.
[Byte-array VarHandle comparison](../tests/fixtures/ByteArrayVarHandleProbe.java)
· [Java CharBuffer](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/CharBuffer.html)

Servlet input and output streams support blocking `read(ByteBuffer)` and
`write(ByteBuffer)`. Output advances the buffer's position to its limit.
Input leaves the position unchanged and sets the limit to the end of the
bytes read. The runtime streams use the buffer's existing storage, and
application stream wrappers can continue to override their byte-array methods.
[Jakarta ServletInputStream](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/ServletInputStream.html)
· [Jakarta ServletOutputStream](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/ServletOutputStream.html)

Binary Servlet and HTTP body streams share a host frame buffer and copy
validated byte ranges in bulk across the WasmGC boundary. A Servlet request
read or an HTTP response stream read can process ready HTTP uploads,
downloads, and completion stages while it waits. Callbacks run on the owning
WasmGC store, and Java retains control of buffer positions and limits.

The binary Servlet runtime exposes query parameters and URL-encoded POST
forms through `getParameter`, `getParameterValues`, `getParameterNames`,
and `getParameterMap`. It preserves repeated values in query-then-form order
and returns an unmodifiable map. The request charset takes precedence over
the `Content-Type` charset and the deployment default. During application
startup, `ServletContext.setRequestCharacterEncoding` can update the
default from `web.xml`. Clearing the request override restores the header
charset when it is present. Selecting `getInputStream()` before parameter access
leaves the form body available to the application. The parser accepts up to
1,000 parameters and 2 MiB of form data.
[Jakarta Servlet request parameters](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#when-parameters-are-available)
· [Servlet context encoding comparison](../tests/fixtures/ServletContextEncodingProbe.java)

Each Servlet dispatch retains its own parameter map. A target query adds new
names after the original names and prepends values for repeated names.
Returning from an include restores the caller's map. For example, forwarding
`?x=one&y=two` to a target with `?z=three&x=four` yields keys `[x, y, z]` and
values `[four, one]` for `x`. The original request returns fresh arrays from
`getParameterValues`. A dispatched request exposes the arrays in its map.
Names inherited without new values share their arrays with the parent.
When a dispatch supplies additional values, it creates a new array using
the parent's current elements, including any edits made by the application.

The runtime parses each dispatch query once. It encodes literal characters
in the target query using the request charset before decoding percent
escapes. With no charset set, Tomcat 11 uses ISO-8859-1 for this encoding
step and UTF-8 for decoding. In that case a literal `é` can fail where
`%C3%A9` succeeds.
Run `bash tests/compare-servlet.sh --parameters` to compare the same WAR on
Tomcat, core Wasm, and a WASI HTTP component.

With `@MultipartConfig`, a deployment descriptor, or startup registration,
`getParts()` and `getPart()` expose multipart fields and file uploads.
`ServletRegistration.Dynamic.setMultipartConfig()` applies the supplied
element's settings at request time. Text fields also appear in the request
parameter APIs. The runtime enforces the configured size limits and spills
parts above the threshold. The default upload directory is the deployment's
`ServletContext.TEMPDIR`. A relative multipart location selects an existing
directory beneath it. Absolute guest locations require a matching WASI
preopen. `Part.write()` resolves relative filenames in the upload directory.
Explicitly saved files survive request cleanup.

Each `Part.getInputStream()` has its own cursor. After a successful write or
deletion of a disk-backed part, existing streams remain readable but opening
another stream fails. In-memory parts remain readable. Request cleanup
releases any remaining temporary storage. Multipart text parameters use
Java's replacement rules for malformed Unicode sequences. The corresponding
`Part` stream still exposes the original bytes. Run
`bash tests/compare-servlet.sh --uploads` or use `--legacy-uploads` to compare
these behaviors with Tomcat 11 or 9.

Multipart parsing claims the
request's byte stream. If `getReader()` already owns the body, multipart access
raises `IllegalStateException` and leaves query parameters and unread body data
available.
[Jakarta Servlet file uploads](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#file-upload)
· [Multipart registration comparison](../tests/fixtures/ServletMultipartRegistrationProbe.java)
· [Multipart body comparison](../tests/fixtures/ServletMultipartBodyProbe.java)

The binary runtime supports synchronous `RequestDispatcher.forward` and
`include` for absolute paths, request-relative paths, and servlet names.
The target runs through its `FORWARD` or `INCLUDE` filters on the active
request and response, including application wrappers. The request exposes
`DispatcherType`, `HttpServletMapping`, and the forward or include path
attributes. Dispatch query parameters take precedence during the call.
During redispatch, `getAttributeNames()` includes the visible forward,
include, and async attributes alongside application attributes. A nested
named include hides the enclosing include attributes until it returns.
Forward clears uncommitted output. A successful synchronous forward commits
the result. When the target starts an async cycle, the response stays open
for that cycle's tasks and redispatch. Include appends output and preserves
the outer status and headers. The runtime restores request routing state
when a nested dispatch returns or throws.
[Jakarta Servlet request dispatching](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#dispatching-requests)
· [Dispatch attribute comparison](../tests/fixtures/ServletDispatchAttributeProbe.java)
· [Async forward comparison](../tests/fixtures/ServletForwardAsyncProbe.java)

`ServletException.getRootCause()` preserves the original constructor
cause across later `initCause` calls and overrides of `getCause()`.
For older callers the runtime also supports the servlet-taking
`UnavailableException` constructors and `getServlet()`.
Run `bash tests/compare-servlet-exceptions.sh` with the reference API JARs
in the local Maven repository.

Binary WARs use `web.xml` error pages for `sendError()`, unmapped paths, and
exceptions that escape the request's filter chain. The closest declared
exception type takes precedence, with a second lookup using a
`ServletException` root cause when needed. Status-specific and default pages
provide the fallback. Before commitment, the error servlet receives a GET
request and the original method and request information in
`RequestDispatcher.ERROR_*` attributes. Filters mapped for
`DispatcherType.ERROR` run on that dispatch. If an exception page fails,
the runtime preserves its status and buffered output. Responses without
a matching servlet error page can use the runtime's escaped HTML report.

After commitment, a synchronous exception can trigger an include of the
error page. This keeps the original HTTP method, output stream or writer,
status and headers. The page runs through `INCLUDE` filters. For HEAD,
flushing the response preserves an explicit content length and prevents
later writes from changing the headers.

Run [`bash tests/compare-servlet.sh`](../tests/compare-servlet.sh) with OpenJDK 25
and the Tomcat Embed Core 11.0.27 and Jakarta Annotation API 3.0.0 JARs in
the local Maven repository. The test deploys the same
[error dispatch WAR](../tests/fixtures/ServletCommittedErrorProbe.java) to a
separate Tomcat process and to JavaWC as both core Wasm and a WASI HTTP 0.2
component. It compares HTTP/1.1 responses, incomplete bodies and connection
reuse on loopback.
[Jakarta Servlet error handling](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#error-handling)

Run `bash tests/compare-servlet.sh --libraries` to compare
[WAR library discovery](../tests/fixtures/ServletLibraryProbe.java) with Tomcat.
The test checks class loading, classpath streams, web resources, and directory
listings. A JAR in a subdirectory of `WEB-INF/lib/` remains accessible through
`ServletContext.getResourceAsStream` but contributes no classes to the web
application class loader.

Class files under a library's `META-INF/resources/` appear in
`ServletContext.getResourcePaths`. Servlet context URLs, streams and
class loader lookups expose the same virtual class declaration. The
default servlet excludes these class files from static HTTP responses.

Run `bash tests/compare-servlet.sh --library-loader` to compare isolated
`URLClassLoader` instances created from `ServletContext.getResource()`.
The test uses the application classes directory and two JARs directly under
`WEB-INF/lib`, including a name containing a space. It checks resource
visibility, class identity, code sources and package sealing. Each request
creates three fresh loaders. Two reflective calls to each class's static method
return counter values 41 and 42 on both requests. This checks initialization
and static state across successive loads of the same binary name.

Both comparisons move the WAR and its staging directory away before starting
javawc. Core Wasm and the WASI HTTP component each matched Tomcat 11.0.27
on OpenJDK 25 for 11 library requests and two loader requests.

The default servlet serves embedded files from the WAR and from
`META-INF/resources` in `WEB-INF/lib` JARs. WAR files take precedence over
library files at the same path. The default servlet uses the deployment's
welcome files and MIME mappings. It serves bytes on GET and POST, returns the
corresponding headers on HEAD, and redirects directory URLs to a trailing
slash. Static targets can run through request, forward, include, and error
filters. A response wrapper can override the content metadata and intercept
the byte writes. If text output was already selected, the default servlet
can pass a UTF-8 text file through the response writer. A static `web.xml`
error page preserves the error status.
Direct requests to `WEB-INF` and `META-INF` receive a 404. An application may
explicitly dispatch to an embedded file in those directories.
[Jakarta Servlet web application directory structure](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#directory-structure)

Missing static resources also pass through mapped request, forward and
include filters. A filter may supply the response itself. Otherwise the
default servlet calls `sendError` through the active response wrapper or
throws `FileNotFoundException` for a missing include. Recompile the WAR
to use this routing. Older artifacts keep their previous behavior.
Run `bash tests/compare-servlet.sh --default-missing` to compare
[missing static resources](../tests/fixtures/ServletDefaultMissingProbe.java)
with Tomcat.

When a request listener fails, subsequent callbacks in that phase stop.
The request retains the original throwable in
`RequestDispatcher.ERROR_EXCEPTION`. Initialization failure skips the
servlet. Synchronous destruction failure before commit produces a default
500 response. A committed response and a response at asynchronous completion
keep their original status, headers and body. Run
`bash tests/compare-servlet.sh --request-listener-failure` or
`--legacy-request-listener-failure`. The comparison normalizes differences
in the formatting of default HTML error pages.

During servlet startup and shutdown, path-based dispatcher lookup on
`ServletContext` returns null. Named lookup is available during startup.
An initializer can save a named dispatcher and use it later to include a
servlet. Empty and relative paths raise `IllegalArgumentException` even
before routing starts. Recompile existing WARs for the empty-path check.

Programmatically registered context listeners share a restricted
`ServletContext` across startup and shutdown. Declared listeners receive
the ordinary context. Both views share attributes. The restricted view
rejects registration changes and access to registration and session
configuration. For effective Servlet versions below 6, it also restricts
effective version, class loader and session timeout queries. javawc uses
the deployment descriptor version for this decision. An old descriptor
on a newer container can therefore give different results. Run
`bash tests/compare-servlet.sh` with `--legacy-listener-context`,
`--servlet5-listener-context` or `--dynamic-listener-context` to compare
these callbacks with Tomcat 9, 10.0 or 11 respectively.

Servlet lifecycle and attribute events share the same `java.util.EventObject`
as JavaBeans and SSL session events. Subclasses can read the inherited
`protected transient source` field. Run
`bash tests/compare-servlet.sh --event-source` or `--legacy-event-source`
to compare listener callbacks, field access, string rendering and null
source errors with Tomcat.

The default `HttpServletRequest.getHttpServletMapping()` on an application
request returns a fresh mapping with three empty strings and a null match
type. Container requests and delegating wrappers retain the actual mapping.
Run `bash tests/compare-servlet.sh --default-mapping` or
`--legacy-default-mapping` for the Jakarta and javax comparisons.

Asynchronous dispatch to the default servlet also runs the mapped filters
when the target is missing. If a configured error page is absent, an error
filter can supply the response. Otherwise the original status is retained
with an empty body. Recompile the WAR for this behavior. Run
`bash tests/compare-servlet.sh --default-redispatch` to compare
[asynchronous and error dispatch](../tests/fixtures/ServletDefaultRedispatchProbe.java)
with Tomcat.

Static responses use a strong ETag derived from the file's bytes and a
`Last-Modified` date from the WAR or library ZIP entry when available.
The default servlet checks request preconditions before handling `Range`.
GET supports single byte ranges and `multipart/byteranges`, including suffix
and open-ended ranges. A strong matching ETag in `If-Range` allows a partial
response. Timestamp-only `If-Range` requests receive the full file because
ZIP timestamps can be reused across deployments. Partial responses pass
through the response wrapper's status, header, and output methods. Range
selection uses the headers received by the host. Includes and error pages
use the whole resource.
[HTTP request preconditions](https://www.rfc-editor.org/rfc/rfc9110.html#section-13) · [HTTP range requests](https://www.rfc-editor.org/rfc/rfc9110.html#section-14)

`ServletContext.getResource()` and `getResourceAsStream()` use the same
document root as static HTTP. They also expose files reserved for application
code, including JSP sources and resources under `WEB-INF/classes`. Entries for
WAR classfiles contain virtual declarations. For a class under
`WEB-INF/classes`, the servlet context and class loader return identical
bytes, including the digest that identifies the linked implementation.
Archive URLs open independent streams and expose content length and type
through `URLConnection`. Run `bash tests/compare-servlet.sh --libraries` to
compare class and library lookups with Tomcat and check that direct HTTP
requests for those private entries return 404.
For files supplied by a library, the servlet context URL identifies the
embedded JAR and its `META-INF/resources/` entry. For example, a lookup of
`/icons/logo.png` can return
`jar:javawc:/deployment/WEB-INF/lib/assets.jar!/META-INF/resources/icons/logo.png`.
Opening the URL as a `JarURLConnection` gives access to that library's
`JarEntry` and the file contents.
Servlet context lookups take literal filenames, including spaces, plus signs
and percent signs. HTTP requests still use URL encoding. For example,
`getResourceAsStream("/assets/a b.txt")` reads the file served at
`/assets/a%20b.txt`. `getResourcePaths()` returns a snapshot of immediate
children with a trailing slash for each directory. If a WAR file and a
library directory have the same path, both names appear in the listing.
The WAR file wins at that path and the library's children remain accessible.
`ServletContext.getMimeType()` and static GET and HEAD responses use the
deployment's MIME mappings first. The fallback is a sorted Rust table
of 1,021 extensions derived from Apache Tomcat 11.0.27
([attribution and license](../third_party/tomcat-mime/NOTICE)).
The table is checked in. Building and running javawc require no Tomcat JAR.
To refresh the data, run `python3 tools/servlet-mime-types.py /path/to/tomcat-embed-core-11.0.27.jar`.
Recompile existing WARs to update the content types stored for static files.
Run `bash tests/compare-servlet.sh --mime-types` to compare both Wasm
formats with the reference container.
`getRealPath()` returns `null` for embedded files.
[Jakarta ServletContext resource APIs](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/ServletContext.html#getResource(java.lang.String))

Request attributes hold Java object references in WasmGC, so filters and
servlets can modify the same object within one request. Attribute names are
enumerated from a snapshot that remains usable while attributes are removed.
The runtime also enumerates Servlet and filter initialization parameter names.

For mapped requests, registered `ServletRequestListener` and
`ServletRequestAttributeListener` instances receive the guest request and its
shared `ServletContext`.
Initialization and attribute notifications follow descriptor order, and
request destruction runs in reverse order, including after a servlet or filter
throws. Replacement and removal events carry the previous attribute value.
The context exposes its display name, path, class loader, Servlet version, and
descriptor initialization parameters.

During initial dispatch, if a request attribute listener throws, the runtime
stores the exception in `RequestDispatcher.ERROR_EXCEPTION` and continues
notifying the remaining listeners. A later failure replaces the exception.
Run `bash tests/compare-servlet.sh --request-attribute-failure` or use
`--legacy-request-attribute-failure` for Tomcat 9. Both comparisons cover
asynchronous recovery and explicit completion. The legacy comparison omits
an idle request with an unhandled asynchronous error because Tomcat 9.0.118
closed the connection in that case.

`ServletContextListener` runs before filter and servlet initialization and
after their destruction. If listener construction or initialization fails,
the container attempts the remaining callbacks in that phase, logs the
causes and rejects deployment. A failing destruction callback is logged
and the remaining listeners still run. See the
[context lifecycle comparison](../tests/fixtures/ServletContextListenerFailureProbe.java).
Context attributes retain guest object references
across requests, and `ServletContextAttributeListener` receives changes in
descriptor order. The context remains available to the shutdown callbacks.
When a context or session attribute listener throws, the container keeps
the change, reports the exception and calls the remaining listeners.
These failures leave the request error attribute alone. Run
`bash tests/compare-servlet.sh --scope-attribute-failure` or use
`--legacy-scope-attribute-failure` for Tomcat 9.

`HttpSession` resumes a deployment's session through a cookie or a URL path
parameter. The embedded host retains the WasmGC session object across requests,
including the Java objects stored as attributes. The binary runtime handles
session ID rotation, invalidation, inactivity timeouts, and the cookie
and tracking settings in `web.xml`. The default enables both tracking modes,
with cookie IDs taking precedence. `encodeURL` and `encodeRedirectURL` add
the current session ID to same-origin links when URL tracking is needed.
`sendRedirect` accepts those links, preserves relative locations, and
commits the response with the selected status.

WARs can declare `HttpSessionListener`, `HttpSessionAttributeListener`, and
`HttpSessionIdListener`. Creation, attribute changes, and ID changes notify
listeners in descriptor order. Destruction notifies them in reverse order
while the session is still accessible. The runtime then invalidates the
session and reports removal of its attributes. Idle expiration and server
shutdown use the same guest callbacks as explicit invalidation.
Session attribute objects that implement `HttpSessionBindingListener` receive
`valueBound` before insertion and `valueUnbound` after replacement or removal,
including invalidation, timeout, and shutdown. These callbacks require no
descriptor registration and run on the same Java object stored in the session.
If a binding callback throws during insertion or replacement, the container
logs the failure and continues. On explicit removal, a failing unbind leaves
the attribute removed and propagates the exception without an attribute
removal event. Invalidation still processes other attributes. On replacement,
`valueUnbound` receives an event whose value is null. On removal or
invalidation the event carries the departing value. As in Tomcat 9 and 11,
attribute listeners reuse the event from `valueBound` for additions and
replacements and from `valueUnbound` for removals. When a new object
receives `valueBound`, `attributeReplaced` therefore sees the new value.
Setting the same object again skips both binding callbacks and sends a
fresh event to `attributeReplaced`.
Run `bash tests/compare-servlet.sh --session-binding-failure` or use
`--legacy-session-binding-failure` for Tomcat 9.

For a WAR with `<distributable/>` in `web.xml` and all included web
fragments, `HttpSession.setAttribute` checks `java.io.Serializable` before
changing the mapping or notifying binding listeners. A rejected replacement
leaves the previous value in place. The check applies to the outer object.
Request and context attributes remain unrestricted. The runtime follows
Tomcat's exclusion for the crawler session manager valve.
`HttpSessionActivationListener` and both default methods are available.
Sessions stay in memory. Automatic passivation, restoration after restart,
and replication across servers remain unimplemented.
[Session attribute comparison](../tests/fixtures/ServletDistributableProbe.java)

Servlet 6.1's `HttpSession.Accessor` lets application code use the same
session and attributes outside the original request. The runtime keeps the
session active through the callback, including nested calls, and propagates
the callback's exception to the caller. Invalidation, expiration, and ID
rotation make previously obtained accessors stale.

During startup, `ServletContext.declareRoles` extends the set of roles
matched by a descriptor's `*` constraint. If an array contains an invalid
element, earlier declarations remain in effect. Calls after startup throw
`IllegalStateException`. Declaring `**` during startup makes
`isUserInRole("**")` check membership in that literal role. A descriptor
that already used `**` to admit any authenticated user keeps that meaning.

With annotation scanning enabled, JavaWC reads `@DeclareRoles` on registered
servlets, filters and listeners. A servlet's `@RunAs` value is available from
`ServletRegistration.getRunAsRole()`. This provides registration metadata.
It does not switch the identity used for downstream calls. Run
`bash tests/compare-servlet.sh --declare-roles` to compare a WAR with Tomcat
using a temporary BASIC realm. The `--legacy-roles` comparison also needs
`javax.annotation:javax.annotation-api:1.2` in the local Maven repository.

### Jakarta XML Binding

The archive compiler maps legacy `javax.xml.bind` references, including
annotation descriptors, to `jakarta.xml.bind` by default. JAXP types such as
`javax.xml.namespace.QName` and `javax.xml.stream.XMLStreamReader` keep their
Java SE names. The compiler uses class file metadata to generate field access and
method calls. The runtime uses StAX for XML input and output.

Class-based contexts support `@XmlRootElement`, attributes, elements, text,
transient members and property order. The compiler pairs JavaBeans getters
and setters by descriptor within each declaring class. It reads annotations
on either accessor and preserves virtual dispatch for inherited properties.
The [property comparison](../tests/fixtures/JaxbPropertyProbe.java) covers
`PROPERTY`, `NONE`, default public member access, boolean getters, overloaded
setters and a getter returning a mutable list without a setter.

The compiler follows element types from annotated roots, including
recursive declarations. A child can omit its own root annotation. The
field or property supplies the child element name and namespace. Reading a bean requires a
no-argument constructor. Writing a shared instance produces a separate
element for each occurrence. A reference to an ancestor raises
`MarshalException`.

For `List<T>`, `ArrayList<T>` or `Collection<T>`, the compiler reads the item
type from the generic signature of the field or getter. Repeated
elements preserve order and duplicates. An optional `@XmlElementWrapper`
can have its own namespace. Reading the first item or an empty wrapper
clears an existing mutable collection or initializes an absent one with
an `ArrayList`. Missing XML leaves constructor defaults intact.

The compiler selects `@XmlJavaTypeAdapter` on a field first, then a matching
rule in the declaring package's `package-info.class`, then the annotation on
the bound type. Package rules can be grouped in `@XmlJavaTypeAdapters`.
The compiler resolves `XmlAdapter<Value, Bound>` through generic superclass
signatures. The bound type determines whether conversion applies to a list
as a whole or to its items. The [selection comparison](../tests/fixtures/jaxbrules/JaxbRulesProbe.java)
covers overlapping rules and reordered type parameters.

Each marshaller and unmarshaller has its own adapter registry. A supplied instance takes precedence over
lazy construction with a no-argument constructor. The
[adapter comparison](../tests/fixtures/JaxbAdaptedProbe.java) exercises
application code, built-in whitespace and hexadecimal adapters, and a
structured XML representation.

For explicit element choices, the compiler reads `@XmlElements` and
`@XmlElement(type = ...)` from the class file. The writer chooses the most
specific matching class for each item. The reader matches the local name
and namespace before constructing the selected class. The
[choice comparison](../tests/fixtures/JaxbChoiceProbe.java) mixes parent
and child instances with strings and integers in a wrapped list.

The [static JAXB methods](../tests/fixtures/JaxbFacadeProbe.java) accept
character streams, byte streams and stream-backed JAXP sources and results.
They use the same class-based contexts as the instance API. The writer
requests formatted output and infers a root name for unannotated beans.
An explicit `JAXBElement` retains its own name. Binding and I/O exceptions
become the cause of a `DataBindingException`.

The [location overloads](../tests/fixtures/JaxbLocationProbe.java) open
files through the runtime's mounted filesystem and use Java URL handlers
for URLs and URIs. A string is parsed as a URI first. Only URI syntax
errors trigger a literal file path fallback. JAXB closes streams it opens,
including on binding failure. The comparison checks file round trips, a
custom output connection and rejection of output through a `file:` URL.
The instance API accepts files for reading and writing and URLs for reading.

An explicit [JAXBElement root](../tests/fixtures/JaxbWrappedProbe.java)
supplies the element name and namespace for a bean without
`@XmlRootElement`. The compiler also discovers unannotated beans from class
literals in binding clients. The reader accepts a `StreamSource` backed by a
`Reader` or `InputStream`, including the overload with a declared class.
The comparison covers plain beans, substituted values, null roots and
strings. Arbitrary scalar wrappers and nil elements that retain attributes
on a non-null bean remain open.

For [SAX and stream inputs](../tests/fixtures/JaxbSourceProbe.java), a
character stream takes precedence over a byte stream. With neither stream,
the runtime opens the system ID through a URL handler or the mounted
filesystem. SAX sources with a custom XML reader remain unsupported.
Pass an `XMLStreamReader` directly. The reference implementation rejects
a `StAXSource` wrapper with `IllegalArgumentException`.

The [loopback HTTP comparison](../tests/fixtures/JaxbHttpProbe.java) checks
requests recorded by the peer. In this test the buffered connection used by
`JAXB.marshal(value, httpUrl)` sends no POST on either runtime. For explicit
delivery, marshal to a byte stream and send the bytes with `HttpClient`.
The comparison checks the POST method, XML content type, parsed request
body and the unmarshalled response. Run it separately with
`tools/low-load bash tests/compare-jaxb.sh JaxbHttpProbe` on a host that
permits loopback sockets.

For bound beans, the compiler follows superclass and `@XmlSeeAlso` links.
The writer emits `xsi:type` when a nested value has a different registered
class from the declared element type. The reader resolves the QName against
the namespace bindings at the start tag. It selects an assignable class
known to the current context using its `@XmlType` name and namespace.
The [subtype comparison](../tests/fixtures/JaxbSubtypeProbe.java) covers
abstract roots, sibling types sharing a local name, inherited namespace
declarations, typed `JAXBElement` results and context isolation.

The compiler reads `@XmlSchema`, `@XmlAccessorType` and `@XmlAccessorOrder`
from `package-info.class`. The package namespace supplies the default for
roots and XML types. Element and attribute qualification use independent
defaults on the declaring package. Explicit namespace annotations take
precedence, including the empty namespace. The
[package comparison](../tests/fixtures/jaxbschema/JaxbSchemaProbe.java)
checks namespace URIs and local names with StAX, including a wrapper and
a nested type with a distinct namespace. Prefix preferences in
`@XmlSchema.xmlns` remain unsupported.

Each marshaller and unmarshaller stores its own [attachment callback](../tests/fixtures/JaxbAttachmentProbe.java).
For [MTOM byte arrays](../tests/fixtures/JaxbMtomProbe.java), an XOP-enabled
marshaller passes the MIME type and element name to the application.
A returned content ID becomes an XOP Include. A null result or
`@XmlInlineBinaryData` keeps the Base64 text inline. An XOP-enabled
unmarshaller reads the referenced content through the application's
`DataHandler` stream. The application owns MIME transport and content ID
resolution. The runtime provides object-backed DataHandler access and
byte-array streams for JAXB. It does not provide a full Activation service.

Raw and wildcard collections, sets, accessor pairs split across classes,
schema validation and automatic SwA reference binding remain open.

The [JAXB comparisons](../tests/compare-jaxb.sh) compile the same fixtures
against Jakarta XML Binding 4.0.5 and JAXB 2.3.1. API tests use the corresponding
reference JAR. Both binding runs compare observable values with GlassFish JAXB
4.0.9 on OpenJDK. Only application classes enter the compiled archive.

### Jakarta Validation

The runtime exposes all 22 Jakarta Validation 3.1 standard constraint
annotations, their repeatable containers and the seven `Pattern.Flag`
constants. Applications can inspect constraint attributes, groups, payload
classes and group conversions. Custom validators can implement
`ConstraintValidator` and call its default `initialize` method.

[Provider bootstrap](../tests/compare-validation-spi.sh) supports an
application resolver, an explicit provider class, and service declarations
in the application archive. A custom resolver returning an empty list
causes generic bootstrap to throw `NoProviderFoundException`.
The built-in configuration exposes its programmatic settings through
`ConfigurationState`. The built-in validator consumes archive XML mappings.
It does not yet compile mapping streams passed to `addMapping` or interpret
arbitrary provider-specific properties. [Traversal checks](../tests/fixtures/ValidationTraversalProbe.java)
run before property access and cascading. Validator context overrides
take precedence over factory settings.

When the application has no registered validation provider,
`Validation.buildDefaultValidatorFactory()` supplies a built-in validator.
The linker indexes field and getter constraints. The validator checks
inherited declarations, selects groups and returns nested property paths,
invalid values, message templates and English messages. `validateValue`
uses the supplied value without constructing a bean. [Numeric constraints on
character sequences](../tests/fixtures/ValidationNumericTextProbe.java) use
`BigDecimal` for signs, bounds and digit counts. Malformed numbers fail validation.
The validator reads
the clock at validation time and reuses compiled patterns.

`validate` follows `@Valid` references to individual beans and container
elements. Each branch tracks its own ancestors. Two properties referencing the same object can
therefore report distinct paths. `@ConvertGroup` changes the requested
groups only for the annotated branch. A single requested group sequence
can include nested sequences. The first failed step stops that sequence.
[Class-level group sequences](../tests/fixtures/ValidationDefaultSequenceProbe.java)
redefine the default order locally. Cascaded beans receive the original group
unless a group conversion applies.
`validateProperty` and `validateValue` check a direct property only.

The linker reads type-use annotations on fields and getter return types.
[Container checks](../tests/fixtures/ValidationContainerProbe.java) cover
lists, sets, collections, map keys and values, nested generic arguments,
optional values and cascading through object arrays. Violation paths expose
the element kind, index or key, container class and type argument.
`OptionalInt`, `OptionalLong` and `OptionalDouble` provide their boxed value
or null by default. `Unwrapping.Skip` keeps the wrapper. Explicit unwrapping
of generic containers currently uses the erased element type.

[`ConstraintViolationException`](../tests/fixtures/ValidationViolationProbe.java)
copies the supplied set. Without an explicit message it joins the paths and
messages in the original iteration order. Equal violations on the same path
collapse in a set. [Violation descriptors](../tests/fixtures/ValidationDescriptorProbe.java)
expose the annotation, attributes, groups, payload, composition and unwrapping
policy. Application validators appear in the validator class list. Built-in
constraints use Rust implementations and return an empty class list.

[Bean descriptors](../tests/fixtures/ValidationBeanInfoProbe.java) expose
class and property constraints, nested container element types, cascading
and group conversions. The lookup merges inherited fields and getters for
the same property without calling application code.
[Constraint searches](../tests/fixtures/ValidationFinderProbe.java) filter
by declaration type, local or inherited scope and validation groups.
When a parent and child declare identical constraints on fields of the
same name, the reference provider can return either zero or one local match.

[Executable descriptors](../tests/fixtures/ValidationExecutableInfoProbe.java)
cover constructors, getters, overloaded methods, parameters, return values
and nested type arguments. Metadata inspection does not invoke the executable.
[Explicit validation](../tests/fixtures/ValidationExecutableProbe.java)
via `Validator.forExecutables()` checks parameter arrays, individual
arguments and return values without invoking the method or constructor.
Violation paths identify the executable signature, parameter index and
nested properties or container elements. Cross-parameter validators can
attach a violation to a specific argument.
[Primitive arguments](../tests/fixtures/ValidationArgumentProbe.java) allow
widening conversions during signature checks. Validators receive the original
boxed object. [Overridden methods](../tests/fixtures/ValidationOverrideProbe.java)
with matching parameter types inherit parameter constraints and combine
return constraints. For [generic overrides](../tests/fixtures/ValidationBridgeProbe.java),
the linker follows simple javac bridge methods. The erased and specialized
signatures select the same constraints and count as one method.
[Inherited methods without a bridge](../tests/fixtures/ValidationInheritedProbe.java)
retain the erased parameter and return types of the declaring class, including
the upper bound of a type variable.
[Invalid overrides](../tests/fixtures/ValidationOverrideErrorProbe.java)
include changed parameter requirements and duplicate cascading return values.
[Dual-target constraints](../tests/fixtures/ValidationTargetProbe.java) accept
explicit targets. The validator infers an implicit target for a method with
no arguments or no return value. Ambiguous declarations throw
`ConstraintDeclarationException`. Generic substitutions and parallel interface declarations
remain incomplete.

[Factory services](../tests/fixtures/ValidationProviderProbe.java) expose
the default parameter name provider and constraint validator factory.
Default parameter names come from reflection, including synthetic names
such as `arg0` when the compiler omits names.
[A custom parameter name provider](../tests/fixtures/ValidationNamesProbe.java)
can be set on a configuration or validator context. The chosen names appear
in method and constructor parameter descriptors and in violation paths,
including container elements, cascaded beans and cross-parameter errors.
[Default services](../tests/fixtures/ValidationServiceIdentity.java) share one
clock provider. Factories from the same configuration also share default
parameter name and constraint validator providers. The default constraint
validator factory creates a fresh validator
using its public no-argument constructor. Failures preserve the reflective
exception as the cause of `ValidationException`.

For [custom constraints](../tests/fixtures/ValidationLinkedProbe.java), the linker
selects the most specific applicable `isValid` overload declared by a validator
in `@Constraint(validatedBy=...)`. An application can supply a
[constraint validator factory](../tests/fixtures/ValidationFactoryProbe.java)
through `Configuration` or `ValidatorContext`. The validator factory caches
initialized instances by provider identity, constraint, declared type and
validator class. Closing it returns the instances to their providers once.
Built-in constraints still use direct checks without a factory callback.
Hibernate Validator 9.1.6.Final also calls the factory for its internal
`@NotNull` and `@Min` validators. [Callback failures](../tests/fixtures/ValidationCallbackProbe.java)
preserve the cause and failed initializations can be retried. Each call receives a fresh context with the default template,
a clock provider and support for disabling the default violation and adding
messages at the current path. [Custom paths](../tests/fixtures/ValidationPathProbe.java)
can also select property, bean and container element nodes with keys or indices.
[Composed constraints](../tests/fixtures/ValidationCompositionProbe.java)
support attribute overrides, repeated declarations and single violation reports.

For literal templates, the linker resolves keys in the application's
[root ValidationMessages.properties](../tests/fixtures/ValidationMessagesProbe/ValidationMessages.properties)
before substituting constraint attributes. The original template remains
available on the violation. [Localized bundles](../tests/fixtures/ValidationLocaleProbe.java)
use the default locale at factory creation. A region can override the language
bundle and both inherit missing keys from the root.
[Script-specific bundles](../tests/fixtures/ValidationScriptProbe.java)
inherit regional values, including the inferred Chinese regions for
`zh-Hans` and `zh-Hant`. Changing the locale between factory creations
does not retain [a previous region](ISSUES_OpenJDK.md#bundle-script-parent).
[Literal message expressions](../tests/fixtures/ValidationInterpolationProbe.java)
are compiled at link time. Supported terms include `${validatedValue}`,
annotation attributes, null checks, integral and string comparisons and
[nested conditional expressions](../tests/fixtures/ValidationExpressionProbe.java).
Logical AND and OR short-circuit. Only the selected branch reads its
properties. [The EL `empty` operator](../tests/fixtures/ValidationEmptyProbe.java)
accepts null, zero-length strings and reference arrays, and empty collections
and maps. Empty primitive arrays evaluate to false, as in the reference EL implementation.
[EL string concatenation](../tests/fixtures/ValidationConcatProbe.java)
uses `+=`, evaluates arithmetic before joining operands and treats null as
an empty string.
[Numeric expressions](../tests/fixtures/ValidationArithmeticProbe.java)
support addition, subtraction, multiplication, unary minus, division and
remainder. The linker folds constant integer subexpressions. Division
(`/`, `div`) uses double precision for primitive numbers. For remainder (`%`, `mod`), an integer
zero divisor preserves the expression text, while floating-point zero
produces NaN. [Calculated values](../tests/fixtures/ValidationCalculationProbe.java)
can be compared in conditions and passed to the formatter as numeric
arguments. [BigInteger and BigDecimal](../tests/fixtures/ValidationBigNumberProbe.java)
operands with known types use per-operation promotion. Division rounds
half up to the left operand’s scale. Decimal equality includes scale.
[Property comparisons](../tests/fixtures/ValidationComparisonProbe.java)
evaluate both getters once in order and distinguish null from zero.
Inserted values are never evaluated
as expressions. [Property paths](../tests/fixtures/ValidationPropertyProbe.java)
on the validated value use public JavaBeans getters resolved from the
declared application type. Validation invokes the getter on the current
object each time, including overrides. For [subtype getters](../tests/fixtures/ValidationDynamicPropertyProbe.java)
the linker indexes public methods on the application classpath and checks
the receiver type at runtime. A null intermediate value yields empty text.
A null root or a missing getter preserves the original property expression.
[Subscripts](../tests/fixtures/ValidationIndexedPropertyProbe.java) accept
integer literals, quoted keys and string or integral annotation attributes.
Nested lists, arrays and maps can be accessed through erased values. Map
lookups distinguish an integer annotation attribute from a long literal.
Arithmetic on values whose numeric type is unknown at link time is limited.
[Formatter calls](../tests/fixtures/ValidationFormatProbe.java)
with a literal pattern pass the value, its properties and supported attributes to
`String.format` using the factory's original locale. A formatting failure
leaves the affected expression intact. Unknown expressions remain literal.
Dynamic templates
resolve bundle keys before simple annotation parameters such as `{value}`.

A [custom message interpolator](../tests/fixtures/ValidationInterpolatorProbe.java)
can be configured on a factory or overridden on a validator context. Passing
`null` to the context restores the factory setting. The two-argument callback
receives the original template, the current value and access to the constraint
descriptor. The default expression is evaluated only if requested.
A callback that throws `ValidationException` keeps that exception. Other
runtime exceptions become the cause of a `ValidationException`.
[Delegation](../tests/fixtures/ValidationDelegateProbe.java) to the default
interpolator supports the original declaration's compiled expressions and
an explicit locale for application bundles. A replacement template uses
dynamic substitution. An application-created interpolation context supports
bundle lookup only. Built-in constraint messages use English fallbacks.

[Compare bean validation](../tests/compare-validation-beans.sh) against
Hibernate Validator 9.1.6.Final. Coverage is partial.
[Email checks](../tests/fixtures/ValidationEmailProbe.java) cover internationalized
domains, length limits after IDN conversion and bracketed IPv4 and IPv6
literals. Like the reference provider, validation accepts three-digit
components above 255 in bracketed IPv4 addresses.
[Custom extractors](../tests/fixtures/ValidationExtractorProbe.java) can be registered
as services or through
[Configuration](../tests/fixtures/ValidationConfigurationProbe.java) and
[ValidatorContext](../tests/fixtures/ValidationContextProbe.java).
`Validation.byDefaultProvider().configure()` accepts extractors, a clock, a parameter name provider, a constraint validator factory and a message interpolator.
Each factory snapshots its configuration. A validator context can override
factory settings, which in turn override service registrations. Resetting
the context clock to null restores the factory clock. Service registration also follows
`ValueExtractor` declarations on parent classes and interfaces.
Callbacks validate values synchronously
and preserve node names, indexes and keys. [Unwrapping](../tests/fixtures/ValidationUnwrapProbe.java)
supports `@UnwrapByDefault` and explicit `Unwrap` and `Skip` payloads.
A [custom clock](../tests/fixtures/ValidationClockProbe.java) applies to both
temporal constraints and the clock exposed to custom validators.

[CDI injection](../tests/compare-servlet-validation.sh) provides default
`ValidatorFactory` and `Validator` beans when CDI finds no matching application
bean. The defaults are shared within a deployment. The comparison covers
constructor, field and initializer injection, `Provider`, `Instance` and
application producers. BeanManager lookups return the same default instances
as direct injection. Explicit `@Any` also finds qualified producers. An
unqualified programmatic selection uses the default beans and retains its
type restrictions when a subsequent selection supplies qualifiers.
[CDI method validation](../tests/fixtures/ServletValidationMethodProbe.java)
uses the executable validator. Argument violations prevent the method call.
Return value violations are reported after the method returns. Both paths
throw `ConstraintViolationException`. [Constructor validation](../tests/fixtures/ServletValidationConstructorProbe.java)
checks the selected injection constructor and can cascade into the constructed
object. Validation runs at priority 4800. For inherited constraints, the
execution settings on the declaring interface or superclass apply.
Run `tests/compare-servlet-validation.sh` with `VALIDATION_EXECUTABLES` set
to `default`, `all`, `none` or `disabled` to compare both Wasm outputs.
The exception message currently uses
the standard javawc violation summary. Hibernate Validator’s CDI extension
also includes argument values and the bean representation.
[REST dispatch](#rest-resource-dispatch) invokes
validation automatically on constrained endpoints.

[XML bootstrap settings](../tests/fixtures/ValidationXmlProbe.java) are read
from a single UTF-8 `META-INF/validation.xml` at link time. Supported namespaces
and versions cover Validation 2.0, 3.0 and 3.1. The factory can instantiate
a message interpolator, constraint validator factory, parameter name provider,
clock provider and value extractors by public no-argument constructors.
Programmatic registrations override XML. The factory still instantiates
the declared services. [Constructor failures](../tests/fixtures/ValidationXmlConstructorProbe.java)
retain the original exception through `InvocationTargetException`.
The message for a missing class omits the reference JVM's loader identity.
`getBootstrapConfiguration()` still
exposes the descriptor after `ignoreXmlConfiguration()`. Set and map accessors
return independent copies. [An invalid descriptor](../tests/fixtures/ValidationXmlErrorProbe.java)
can be bypassed when building a factory. Parsing checks the supported
structure and values and does not perform full XSD validation. REST dispatch
uses executable settings. Properties remain available as metadata.

[Constraint mappings](../tests/fixtures/ValidationMappingProbe.java) come
from classpath resources named by `constraint-mapping`. The linker resolves
class, field and getter constraints, groups, cascades and annotation overrides.
[Executable mappings](../tests/fixtures/ValidationMappingMethodsProbe.java)
use parameter types to distinguish overloads and support constructors,
cross-parameter constraints and return values. [Container mappings](../tests/fixtures/ValidationMappingContainerProbe.java)
use generic signatures to locate nested type arguments. The same test covers
group conversion and a bean's default group sequence.
[Custom constraints](../tests/fixtures/ValidationMappingCustomProbe.java)
can supply nested annotation arrays, enum values and payloads.
[REST dispatch](../tests/compare-rest-validation.sh) also recognizes XML-only
parameter and return constraints. Direct return validation for an XML getter
can differ from Hibernate Validator 9.1.6.Final, which can invoke the getter on
the supplied return value and throw `IllegalArgumentException`.
Factories built with `ignoreXmlConfiguration()` retain the annotation-only
view, including for property metadata and validators created via `usingContext()`.
[Unknown fields](../tests/fixtures/ValidationMappingErrorProbe.java) cause
`ValidationException` when building the configured factory. Bootstrap metadata
still exposes the resource paths.

[Validator definitions](../tests/fixtures/ValidationMappingDefinitionProbe.java)
can extend the validators of application constraints. Setting
`include-existing-validators="false"` replaces validators for application
and built-in constraints. Composed descriptors and executable metadata use
the corresponding factory's definitions. [An annotation type mismatch](../tests/fixtures/ValidationMappingMismatchProbe.java)
raises `ConstraintDefinitionException` at factory construction.
[Validator selection](../tests/fixtures/ValidationValidatorTypeProbe.java)
follows type variables across generic superclasses and interfaces, ignoring
unrelated overloads of `isValid`. Extending a built-in constraint while
retaining the provider's validators and selecting the default provider via
validation.xml remain unsupported.

Requests mixing group sequences with other
groups, general EL evaluation and some provider-specific configuration remain unsupported.
External provider registration currently causes bootstrap to throw
`ValidationException`. Escaping and nested interpolation remain incomplete.

[Compare annotation metadata and direct calls](../tests/compare-validation-constraints.sh)
with Jakarta Validation API 3.1.1 on Java 17, 21 or 25. Only the reference VM
and Java compiler use the API JAR.

### Dependency injection and CDI

The runtime provides Jakarta Annotations 3.0 and Dependency Injection 2.0
types, including annotation defaults and the `Provider<T>` interface.
With annotation scanning enabled, javawc links `@Inject` fields and methods
on container-created servlets before `@PostConstruct`. Dependencies can use
an `@Inject` constructor or a no-argument constructor. The linker resolves
interfaces against deployment classes and accepts explicit `@Named` values
and application annotations marked with `@Qualifier`. Candidates must match
all requested qualifiers, including defaulted annotation members.
For standalone servlet injection the compiler reports missing and ambiguous
bindings and eager cycles.

For a field, constructor parameter or method parameter of type `Provider<T>`,
the compiler reads the target from the class file's generic signature.
Calling `get()` creates an unscoped instance or retrieves the deployment
singleton. This supports a dependency cycle through a provider when the
application calls `get()` after initialization.
With CDI discovery active, an injected `Provider<T>` uses the same candidate
selection as `Instance<T>`. Each `get()` throws `UnsatisfiedResolutionException`
for an empty selection or `AmbiguousResolutionException` for a tie. The
owning creational context releases dependent instances returned by the
provider. For an initializer parameter marked `@TransientReference`, this
lifetime ends when the initializer returns. Run
`bash tests/compare-servlet-cdi-provider-resolution.sh` to compare these
cases with Weld.

Unscoped dependencies are constructed per injection. `@Singleton` instances
are shared within the deployment and receive `@PreDestroy` at shutdown.

Run `bash tests/compare-servlet-injection.sh` to compare both namespaces with
Spring on OpenJDK. The script uses local Maven jars and accepts
`JAVAWC_TOMCAT9` for the legacy servlet API jar. The WAR contains only the
application classes. For the generic constructor comparison, the Spring
reference explicitly registers two typed factories. javawc derives both
from the class file signatures in the WAR.

Direct injection and providers distinguish exact generic arguments such as
`Codec<String>` and `Codec<List<Integer>>`. The linker substitutes inherited
type variables through superclasses and interfaces, including nested types
in constructor parameters. A concrete `Holder<String>` can therefore inject
a different codec from `Holder<Integer>` while both retain the same JVM class.
When matching implementations, the linker also checks upper and lower
bounds in requests such as `Codec<? extends CharSequence>` and
`Provider<Codec<? super ArrayList<Integer>>>`. A qualifier can disambiguate
`Codec<?>`. Raw providers, unresolved type variables and a wildcard directly
inside `Provider<?>` remain unsupported.

Servlet injection recognizes implicit and explicit `@Default`, `@Any` and
qualifier members marked `@Nonbinding`. For repeatable qualifiers, an injection
point matches when the bean supplies every required value, regardless of order.
The same rule applies to producer methods, producer fields and event observers.
Run `bash tests/compare-servlet-cdi-repeat-qualifiers.sh` to compare these
cases against Weld. The linker skips classes and packages marked
`@Vetoed` during dependency selection. Run `bash tests/compare-servlet-cdi.sh`
with the jars listed in the script in the local Maven repository. The
reference process uses Weld SE 6.0.3.Final on OpenJDK. The WAR contains only
application classes.

The linker indexes superclass and interface relationships across the WAR.
It considers subclasses for concrete injection points and applies `@Typed`
to restrict the bean types available for injection. Among matching classes,
an enabled `@Alternative` takes precedence over ordinary beans. The highest
`@Priority` wins. A tie at a direct injection point fails compilation. Nested
`@Stereotype` annotations can supply the alternative marker, priority and
default scope. A class can override the priority or scope directly.
Alternatives without a priority are disabled unless explicitly selected with XML alternatives enabled.

For interface injection, the linker wraps the selected bean in enabled
concrete `@Decorator` classes. Lower `@Priority` values run first, followed by
the classes listed under `<decorators>` in the bean archive's `beans.xml`.
A decorator must have one `@Delegate` injection point on a field, constructor
parameter or initializer parameter. Qualifiers and concrete type arguments
restrict which beans the decorator wraps. Decorators without either activation
mechanism do not participate in selection. Injection through a concrete class
and automatic subclass generation for abstract decorators remain unsupported
for decoration.

`BeanManager.resolveDecorators` matches a set of exposed types and delegate
qualifiers without instantiating the decorators. An empty qualifier list
supplies `@Default`. Explicit `@Any` participates in matching like other
qualifiers. Descriptors expose the delegate type and qualifiers, decorated
interfaces and injection points. Calling `create` directly on a decorator
descriptor without a delegate raises `CreationException`. See
`tests/compare-servlet-cdi-manager-decorators.sh` for the Weld comparison.

Run `bash tests/compare-servlet-decorator.sh` for the
[Weld SE comparison](../tests/fixtures/ServletDecoratorProbe.java).
It covers `jakarta.decorator` and its `javax.decorator` aliases, direct
injection and `Provider.get()`, dependent and application-scoped state,
and rejection of missing or duplicate delegates.

`Instance.select(TypeLiteral, ...)` matches the exposed bean types, including
generic interfaces inherited through a superclass and parameterized producer
results. Both class and literal selection honor `@Typed`. The linker records
matching type sets without invoking bean constructors or producers. Further
qualifier selections narrow the current view. Run
`bash tests/compare-servlet-cdi-instance-selection.sh` for the Weld comparison
of exact types, wildcard matches, ambiguity and unsatisfied selections.

`Instance.select`, `Event.select` and `BeanManager.getBeans(Type, ...)`
validate the supplied qualifier array even when no bean matches. A null
element raises `NullPointerException`. A non-qualifier or two occurrences
of a non-repeatable qualifier type in the same call raise
`IllegalArgumentException`, regardless of member values. Repeated
`@Repeatable` qualifiers are accepted. Run
`bash tests/compare-servlet-cdi-select-validation.sh` for the Weld comparison.
Across chained `Instance.select` calls, a non-repeatable qualifier must
equal its earlier value, including any value supplied at the injection
point. This comparison uses Java annotation equality, including
`@Nonbinding` members. Bean matching itself still ignores those members.
Selection retains the annotations independently of the caller's array
and checks conflicts even when no candidates remain. Separate
`Event.select` calls can add different values of the same qualifier type.

Each `Instance.select` filters all eligible beans before applying alternative
priorities. Further selections can therefore resolve an ordinary bean or a
lower-priority alternative. Iteration and handles expose only the highest
matching group. When several beans share that priority, `isAmbiguous()`
returns true and `get()` throws `AmbiguousResolutionException`. Dependent
objects obtained through a child selection can be destroyed through its
parent. Run `bash tests/compare-servlet-cdi-instance-alternatives.sh` to
compare these cases with Weld.

The linker considers static and
instance `@Produces` fields and methods alongside managed beans. It matches
qualifiers on the producer and uses generic return types to distinguish
products such as `Product<Integer>` and `Product<String>`. Producer method
parameters use the same injection rules as constructor parameters.
For dependent products, each `Provider.get()` evaluates the producer again.
Instance producers use
the current declaring bean, releasing a dependent declaring bean after
the call or field read.

All eight primitive types can be produced and injected. A primitive and its
wrapper share the same candidates, so an `int` producer can satisfy
`Provider<Integer>`. A primitive producer does not automatically supply
`Number`. A null wrapper yields the Java default at a primitive injection
point and stays null at a reference injection point.

Application, request and session scopes on producers use lazy client
proxies. The runtime stores a separate product for each producer in each
context. A call through the proxy dispatches to the actual implementation
returned by the producer. Null products in normal scopes and nonserializable
session products raise `IllegalProductException`.

Dependent arguments of a producer method are released with the product.
The comparison script checks this directly for a request product declared
by an application-scoped bean. In that case Weld SE 6.0.3.Final did not
release the argument at request completion. See the dependent object rules
in [CDI 4.1, section 6.4.1](https://jakarta.ee/specifications/cdi/4.1/jakarta-cdi-spec-4.1.html).

The compiler matches `@Disposes` parameters to producer fields and methods
on the same bean by type, generic arguments and qualifiers. It rejects
unmatched disposers, multiple disposers for one producer and multiple
disposed parameters on one method during CDI resolution. At destruction
the runtime passes the original product to the disposer and releases
dependent objects injected for that invocation. The same rules apply to
`javax.enterprise.inject.Disposes` with default namespace mapping enabled.

When a constructor, initializer or producer fails, javawc releases the
dependencies created for that attempt. Earlier successful `Provider.get()`
results stay alive. Cleanup continues if a destruction callback throws,
and the original creation exception reaches the caller. This timing differs
from Weld SE 6.0.3.Final, which retained dependencies after failed lookups
in a comparison probe. Run `bash tests/compare-servlet-cdi-failure.sh`
to check the javawc behavior directly.

For [CDI Lite](https://jakarta.ee/specifications/cdi/4.1/jakarta-cdi-spec-4.1.html),
the compiler reads `WEB-INF/beans.xml` or `WEB-INF/classes/META-INF/beans.xml`
for the WAR classes and each library's own `META-INF/beans.xml`. Empty
descriptors and the default `annotated` mode select classes with supported
CDI scopes or stereotypes and an injectable or no-argument constructor.
The `none` mode excludes beans from that archive. The compiler rejects
`all` and ignores XML selections of alternatives by default.
`compile --cdi-xml-alternatives` opts a Servlet deployment into archive-local
`<alternatives>` selection by class or stereotype. The archive containing
the injection site controls selection for direct injection, providers,
`Instance` and injected bean managers. An XML-only alternative has no
numeric priority. When several alternatives match, all need priorities
for priority-based disambiguation. Selecting a producer's declaring class
affects resolution without adding `@Alternative` to the member.
See `tests/compare-servlet-cdi-xml-alternatives.sh` for a WAR and nested
JAR with different selections. This option does not enable CDI Full.
Run
`bash tests/compare-servlet-bean-discovery.sh` to compare library selection
with Weld SE. For deployments without descriptors, the compiler detects
CDI from context, stereotype or alternative annotations on classes.
Other deployments retain standalone Jakarta Inject resolution.

WAR components can inject `BeanManager` or `BeanContainer`. Both support
`createInstance()`, `getBeans` by type or name, `resolve`, `getReference`,
`createCreationalContext` and `getEvent()`. Lookup returns all eligible
beans before alternative resolution. An empty set resolves to null and
a tie at the highest priority raises `AmbiguousResolutionException`.
`getBeans(Type, ...)` and `getReference` check exact type equality first.
For linked bean descriptors, they also match unbounded, upper-bounded
and lower-bounded wildcard arguments recorded from reflective signatures.
`TypeLiteral.getType()` and `Field.getGenericType()` use the same matching
rules as `Instance.select`. Wildcards on custom beans and signatures
created only at runtime still require an exact match.

A linked managed bean can inject its own `@Default Bean<T>` in a field,
constructor or initializer. For a producer method, `T` is the declared
return type. The compiler rejects raw, wildcard and mismatched declarations.
Each site receives a distinct reference that compares equal to the bean
returned by manager lookup and exposes the same injection points.
`BeanManager.validate` rejects a metadata injection point without a
declaring bean. `getInjectableReference` uses the bean passed to
`createCreationalContext` and throws `IllegalArgumentException` if the
context has no owner. Run `bash tests/compare-servlet-cdi-self-bean.sh`
to compare both namespace variants with Weld.

Object streams can also restore self-injected `Bean<T>` references and
metadata returned by `BeanManager.getInjectableReference`. The stream
stores the archive selection and bean ID. Reading the reference reconnects
it to the linked declaration within the same deployment. The restored
reference exposes the declaration's injection points and delegates
`create` and `destroy` to its factory. Unknown IDs raise
`InvalidObjectException`. This representation is specific to javawc.

Injected `BeanManager` and `BeanContainer` references serialize only the
archive selection. Deserialization reconnects each reference to the
manager for that archive in the current deployment. Cached lookups and
dependent instances stay with the runtime. An unknown archive selection
raises `InvalidObjectException`. Run
`bash tests/compare-servlet-cdi-metadata-serialization.sh` to compare
managed and producer metadata, manager lookups and dependent lifetimes
with Weld.

Managed and producer bean descriptors implement `PassivationCapable`.
Within a deployment, `BeanManager.getPassivationCapableBean` returns the
same descriptor as lookup by type or name. It returns null for unknown IDs
and throws `NullPointerException` for a null ID. Producer IDs distinguish
the declaring class, member name and JVM descriptor. IDs are specific to
javawc. Resolving an ID does not serialize or restore the bean instance.
Run `bash tests/compare-servlet-cdi-manager-passivation.sh` to compare
lookup and contextual instance reuse with Weld.

`BeanContainer.isMatchingBean` checks the supplied bean types plus
`Object`. `isMatchingEvent` also follows the event's class and interface
hierarchy. Both validate the supplied qualifiers and ignore `@Nonbinding`
members when comparing them. Beans with only `@Named` or `@Any` receive
an implicit `@Default`. Events receive it only for an empty qualifier set.
Both operations use the linked generic signatures for wildcard matching.

In a WAR, `BeanContainer.resolveObserverMethods` returns matching synchronous
and asynchronous observers without instantiating their declaring beans.
The descriptors expose the observed type, explicit qualifiers, declaring
bean, priority, reception and transaction phase. Direct `notify` runs just
the selected callback on the calling thread and releases its dependents.
For ordinary methods, `notify(EventContext)` forwards the event payload as
in Weld. Transaction phases are metadata only. The runtime does not schedule
callbacks against a transaction manager.

`BeanManager.createAnnotatedType` exposes linked archive classes, including
classes without a bean-defining annotation. A fresh view uses the original
annotations, before CDI enhancement. Inherited fields and methods report the
queried type as their CDI declaring type. Their reflection objects retain
the original Java declaring class. Constructors come from the queried
class only. The current implementation requires linked classfile metadata.
Runtime-only platform classes, array types and dynamically defined classes
without linked metadata are unsupported.

The compiler splits large annotated-type lookups at class boundaries.
`bash tests/compare-servlet-cdi-manager-type.sh --pages` checks the identity,
fields and constructors of 128 classes in reverse order on two requests.

A missing field type fails when the application requests the affected
annotated view. A missing generic argument raises `TypeNotPresentException`,
while a missing erased field type raises `NoClassDefFoundError`. Both retain
the missing class name in a `ClassNotFoundException` cause. The comparison
in `bash tests/compare-servlet-cdi-manager-type.sh --optional` unwraps Weld's
provider-specific `ResourceLoadingException` and checks the Java errors and
subsequent access to an unrelated class on two requests.

Both `BeanManager.createBeanAttributes` overloads read the annotated view.
Classes need no bean registration. Producer fields and methods supply their
own type closure and annotations. The runtime follows nested stereotypes
and gives direct scopes precedence. A stereotype can supply a default name
without adding a `@Named` qualifier. Direct `@Named` qualifiers carry the
resolved name. The runtime filters types for `@Typed` and includes `Object`.
Multiple direct scopes raise `DefinitionException`. Conflicting stereotype
defaults raise the same exception unless a direct scope overrides them.
A type listed by `@Typed` must match a raw class in the type closure.
The result retains generic arguments and ignores repeated entries.
An unmatched type raises `DefinitionException`.

Both `BeanManager.createBean` overloads create standalone beans without
adding them to the deployment's lookup results. The factory receives the
same bean that the caller receives. Its attributes and supplied bean class
are available during factory invocation. Class beans run production,
injection and post-construction in sequence. On destruction they invoke
pre-destruction before disposal. Producer beans delegate directly to
`produce` and `dispose`. Both paths release the creational context even
when a destruction callback fails. These comparisons cover dependent beans
and application-supplied factories. They do not establish passivation or
decorator support for programmatically created beans.

Both `BeanManager.getProducerFactory` overloads support linked WAR members.
A static member needs no declaring bean. For instance members,
`createProducer` rejects a missing declaring bean. Method parameters use
the caller's creational context. A dependent declaring bean has a separate
context that is released before `produce` returns, including on failure.
Field reads on normal scopes use the contextual instance. Unchecked method
exceptions propagate and checked exceptions become the cause of
`CreationException`. As in Weld, standalone `Producer.dispose` does not
inherit the disposer of a discovered producer bean. The container handles
`@Disposes` for products created through the managed bean lifecycle.

For linked WAR classes, `BeanManager.getInjectionTargetFactory` creates
injection targets from annotated views. An `@Inject` constructor takes
precedence over a no-argument constructor. `inject` also accepts instances
constructed by the application. For annotated types created by the manager,
the linker orders injection sites from superclass to subclass. Each class
receives field injection before its initializer methods. Overrides suppress
inherited initializers, including when the override has no `@Inject`.
Private methods remain independent. Direct calls to `postConstruct` and
`preDestroy` both run superclass callbacks first, as observed in Weld 6.
Application-provided annotated views use their own member sets and lack
the linked hierarchy ordering.

Creating an injection target with multiple `@Inject` constructors or an
injected final instance field raises `IllegalArgumentException`. A missing
injectable constructor raises `CreationException` only on `produce`.
The target can still inject an existing instance. Dependent objects live
until the supplied creational context is released. `Unmanaged` with an
explicit manager uses the same targets and releases its context on disposal.
Target configuration and interceptor chains on these targets remain incomplete.

Both `BeanManager.createInjectionPoint` overloads read the supplied annotated
field or parameter. These points have no declaring bean. They retain the
base type, annotated site, Java member and qualifiers, including an implicit
`@Default` when no qualifiers are present. `getInjectableReference` resolves
ordinary beans using the point's type and qualifiers and associates dependent
references with the caller's creational context. Dependent beans and
producers receiving `InjectionPoint` can inspect the supplied site. Direct
and lazy references retain the declaring bean, member and annotated
declaration. A later `Instance.select` changes the lookup type and
qualifiers without mutating the caller's point. Resolving a decorator
delegate or requesting the metadata bean itself remains unsupported.

`BeanManager.validate` checks ordinary injection points against the same
priorities as `resolve` without instantiating a bean. Missing or ambiguous
candidates raise `InjectionException`. A standalone injection point for
`InjectionPoint` metadata raises `DefinitionException`. Creating a point
for a raw `Instance`, `Provider` or `Event` raises `IllegalArgumentException`.

`getInjectableReference` also supplies the injected manager or container
and supports `Instance<T>`, `Provider<T>` and `Event<T>` for classes,
interfaces and parameterized payloads recorded from linked injection
points and annotated declarations. When the caller passes a creational
context from the manager, it owns the dependent instances returned by
`Provider.get()` and `Instance.get()`. Calling `Instance.destroy()` removes
that instance from the context before its destruction callbacks run.
The comparison in `tests/compare-servlet-cdi-manager-provider.sh` exercises
two independent contexts for each injection point.

For example, `Instance<Service<?>>`
can retain multiple candidates while a qualifier narrows
`Instance<Service<String>>`. Generic events preserve the payload type in
`EventMetadata`. A dynamically supplied parameterized signature absent from
the linked declarations, an unresolved type variable or a top-level
wildcard payload is unsupported. Validation does not yet cover all scope,
proxyability and passivation constraints.

Both injected interfaces classify annotation types via `isScope`,
`isNormalScope`, `isQualifier`, `isStereotype` and `isInterceptorBinding`.
`BeanManager.isPassivatingScope` reads the `passivating` member of
`@NormalScope`. These queries include qualifiers, stereotypes and interceptor
bindings registered by build-compatible extensions. Recognizing a custom
scope annotation does not register a context for that scope.

`BeanManager.getStereotypeDefinition` and `getInterceptorBindingDefinition`
return the direct meta-annotations, including their member values. Nested
stereotypes and bindings remain unexpanded. The returned sets include
markers added by build-compatible extensions without changing the results
of Java reflection. An annotation of the wrong role raises
`IllegalArgumentException`.

`BeanManager` compares qualifiers and interceptor bindings by annotation
type and binding member values. The corresponding hash codes include the
annotation class and a map of binding members. Both operations skip
`@Nonbinding` members and reject annotations of the wrong role with
`IllegalArgumentException`. Ordinary `AnnotationLiteral.equals` and
`hashCode` include all members.

Portable extensions can register scopes through `BeforeBeanDiscovery.addScope`.
The manager reports the scope, normal and passivating flags from executed
registrations. Java reflection still sees the original annotation type.
For injection and bean metadata the WAR linker tracks class and flag
constants through local variables, constant integer branches and statically
bound helper calls in the observer class. It stops at unresolved branches,
loops or protected regions. Registrations only determined at runtime affect
manager queries. In an `annotated`
archive the registered marker alone does not trigger discovery. Use a
bean-defining annotation such as a stereotype on the class.
Run `bash tests/compare-servlet-cdi-before-scope.sh` to compare both
namespace variants with Weld.

For the built-in application, singleton, request, session, conversation
and dependent scopes, the manager supplies a stable context per scope.
Portable extensions can register additional contexts with
`AfterBeanDiscovery.addContext`. `getContexts` returns an unmodifiable
list in registration order, including inactive contexts. Unregistered
scopes return an empty list. `getContext` checks activity on every call.
It throws `ContextNotActiveException` when no context is active and
`IllegalStateException` when multiple contexts are active for the scope.
Run `bash tests/compare-servlet-cdi-extension-context.sh` to compare
registration and selection with Weld.

For scoped beans, `Context.get(bean)` returns the existing instance or null.
Passing a non-null creational context enables creation. Client proxies
share that instance. `AlterableContext.destroy` detaches the instance
before running destruction callbacks. A direct dependent lookup creates a
fresh object without registering it for destruction on the caller's release.
For a linked bean and a manager-created context, an explicit
`Bean.destroy(instance, context)` still invokes destruction callbacks
after `context.release()`.

WAR contexts store application-defined `Contextual` instances separately
for each active scope. Lookup uses Java equality for ordinary keys and
`PassivationCapable.getId()` for passivation-capable keys. A null result or
an exception from `create` leaves no entry. Explicit destruction and scope
shutdown call `destroy` with the instance and its original creational context.
The custom context probe covers application and request storage.

A discovered managed bean or producer with a directly declared custom
pseudo-scope (`@Scope`) uses the active context registered by an extension.
Direct injection, `Instance.get()` and `BeanManager.getReference()` delegate
to that context. Each creation has its own dependent queue. The context can
call `Contextual.destroy` to run destruction callbacks and release children.
In annotated archives a pseudo-scope alone does not enable discovery.
The managed class in `tests/compare-servlet-cdi-extension-scope.sh` also
declares a stereotype.

A custom `@NormalScope` annotation enables discovery in annotated archives.
Direct injection, `Instance.get()` and `BeanManager.getReference()` supply
client proxies for managed classes and producer results. The proxy can be
obtained before the context becomes active. Each business method call
selects the active context, so switching contexts or destroying the target
does not invalidate the proxy. With no active context, invocation raises
`ContextNotActiveException`. The proxy checks `Context.get(bean)` before
allocating a creational context. `Instance.destroy(proxy)` and destruction
of a resolved handle call `AlterableContext.destroy(bean)` on the currently
active context, even if the target has never been created. A context that
does not implement `AlterableContext` raises `UnsupportedOperationException`
on destruction. Run `bash tests/compare-servlet-cdi-extension-normal.sh`
for the Weld comparison.

For directly declared custom `@NormalScope(passivating = true)` scopes,
the linker checks whether managed beans and non-transient dependent
injection targets implement `Serializable`. A normal-scoped dependency
uses a serializable client proxy even when its target class does not
implement `Serializable`. The runtime checks the actual producer result
and raises `IllegalProductException` for null or non-serializable values.
Run `bash tests/compare-servlet-cdi-extension-passivation.sh` for the
deployment and product checks.

A WAR can explicitly serialize a managed instance with `ObjectOutputStream`
and restore it with `ObjectInputStream` in the same deployment. For a CDI
client proxy, the stream records the bean ID and archive selection. Reading
the proxy reconnects it to the deployment's client factory. Its next method
call uses the active context. An unknown ID raises `InvalidObjectException`.
The proxy representation is specific to javawc. The comparison with Weld
checks observable behavior, including shared references, transient fields
and context switching. Run
`bash tests/compare-servlet-cdi-extension-serialization.sh` to exercise it.
The application or extension still owns storage and reactivation. Automatic
session persistence and restoration across deployments remain unsupported.

A runtime creational context tracks dependent references separately from
the originating handle. Explicit destruction removes the object from the
context before callbacks run. Releasing the context destroys its remaining
dependent objects and their children. Repeated release is safe.
`getEvent()` supplies an `Event<Object>` injection point without a declaring
member. Run `bash tests/compare-servlet-cdi-manager.sh` for the comparison
with Weld. Circular creation and the remaining
manager SPI methods are incomplete.

Applications can implement the CDI context interfaces and supply their own
`Contextual` and `CreationalContext` implementations. The runtime dispatches
the SPI interfaces, including observer and configurator defaults.
`SeContainerInitializer.newInstance()` reads service registrations from
the application archive. Starting a CDI SE container requires a provider.
`CDI.current()` selects providers in descending priority order. CDI subclasses
can inspect or replace the protected `discoveredProviders` and
`configuredProvider` fields. The discovery set is initially read-only.
The WAR injector does not run the full CDI extension lifecycle.

Run `bash tests/compare-cdi-spi.sh` to compare these paths with OpenJDK
using CDI 4.1 and legacy CDI 2.0. The test keeps the API jars outside
the application archive and removes the input JAR before running Wasm.

Run `bash tests/compare-cdi-build.sh` to compare application calls to
build-compatible extensions against CDI 4.1. The test application loads
the extension with `ServiceLoader` and invokes its discovery method.
The reference JVM uses the CDI and language model JARs. The Wasm application
uses the runtime declarations and the extension classes from the input JAR.

WAR startup constructs portable `Extension` providers from service
descriptors before firing CDI startup events. `BeanManager.getExtension`
matches the exact registered class and returns the same instance across
requests. Missing registrations, superclasses and the marker interface
raise `IllegalArgumentException`. With namespace remapping enabled the
compiler also reads `META-INF/services/javax.enterprise.inject.spi.Extension`.
Repeated provider lines create separate instances. javawc returns the last
one. Weld 6.0.3 selected different instances as the provider set changed.

Portable extensions receive synchronous `@Observes` notifications for
`BeforeBeanDiscovery`, `AfterTypeDiscovery`, `AfterBeanDiscovery`,
`AfterDeploymentValidation` and `BeforeShutdown` in the deployed WAR.
The linker resolves inherited and private observers and orders them by
parameter `@Priority`. Additional parameters must be `BeanManager`.
`addDefinitionError` and `addDeploymentProblem` retain the first reported
problem until the phase ends. Calls on an expired event raise
`IllegalStateException`.
Between `BeforeBeanDiscovery` and `AfterTypeDiscovery`, portable observers
can inspect `ProcessAnnotatedType.getAnnotatedType()`. An exact class
argument selects that class alone. An upper-bounded wildcard also selects
discovered subclasses. `@WithAnnotations` checks class and member annotations,
including constructors, parameters and one level of archive-defined
meta-annotations. The linker preselects the observer list for each type.
Nested generic arguments are not distinguished. The deployment graph is
linked before startup, so vetoing, replacing and configuring these types
remain unsupported.

Between `AfterTypeDiscovery` and `AfterBeanDiscovery`, observers can inspect
linked managed beans, producer methods and producer fields.
`ProcessInjectionPoint<X, T>` matches the declaring class and injection type.
For a producer method parameter, the injection point refers to the producer
bean. Field, constructor and initializer injection points refer to the managed
bean. After injection point discovery, `ProcessInjectionTarget<X>` exposes
the annotated class and its injection target. `ProcessProducer<X, T>` matches
the declaring class first and the product type second. It exposes the
annotated member and its deployment-bound producer.
Extensions can retain these targets and producers for use after startup.
Calling `Producer.dispose` on this producer invokes the matching
`@Disposes` method with the supplied product. The runtime releases dependent
objects created for that invocation before returning. The caller retains
ownership of the creational context passed to `produce` and releases it
separately.

`ProcessProducer.setProducer` changes the producer used by the linked
declaration. Subsequent observers see the replacement. The container uses
its `produce` and `dispose` methods and releases the product's creational
context after disposal. A wrapper can delegate either operation to the
original producer. A replacement that handles disposal itself bypasses
the original `@Disposes` method.

`ProcessProducer.configureProducer()` returns one configurator per observer.
During that observer, `getProducer()` still returns the previous producer.
On return, the runtime publishes a snapshot of the callbacks for subsequent
observers. The snapshot retains the previous injection points. If an observer
sets only `produceWith` or only `disposeWith`, the other operation delegates
to the previous producer. Using both `setProducer` and `configureProducer`
in one observer raises `IllegalStateException`. Null callbacks and null
producer arguments raise `IllegalArgumentException` within their respective
modes.

`ProcessInjectionTarget.setInjectionTarget` changes the lifecycle of linked
managed beans. The replacement receives the same creational context for
`produce` and `inject`, followed by `postConstruct`. On destruction the
container calls `preDestroy` and `dispose` before releasing the dependencies
owned by that context. A wrapper can delegate these operations to the
original injection target. The bean retains its original scope.

`Bean.getInjectionPoints()` delegates to the current injection target or
producer as soon as either setter returns. This also applies to a bean
retained from `ProcessInjectionPoint` and to separate views obtained through
`Instance.Handle`. A configured producer takes effect when its observer
returns. The linker still resolves dependencies from the original declaration.
Changing the reported set alone does not rewire those dependencies.

`ProcessInjectionPoint.setInjectionPoint` replaces an individual site.
For linked fields, constructors, initializers and producer parameters,
the runtime uses the replacement's type and qualifiers through
`BeanManager.getInjectableReference`. Each new reference has a creational
context tied to the original owner. `Bean.getInjectionPoints()` exposes
the replacement after notification. A custom target or producer that
performs its own injection controls that operation.

For declarations covered by portable injection point observers, the linker
can defer missing or ambiguous direct dependencies until startup. The
container validates the final injection points after `AfterBeanDiscovery`
and before `AfterDeploymentValidation`, including beans that have never
been instantiated. Missing or ambiguous dependencies at that stage fail
deployment. CDI provider lookups defer resolution to `get()`. Invalid class
metadata still fails at link time.

`ProcessInjectionPoint.configureInjectionPoint()` copies the current point
once per observer. The type, qualifiers, delegate flag and transient flag
can change. Adding qualifiers removes the implicit `@Default`. The next
observer sees the updated point, while observer matching still uses the
original type. The declaring bean, member and annotated site are preserved.
Calling both `setInjectionPoint` and `configureInjectionPoint` in the same
observer raises `IllegalStateException`.

These notifications precede the corresponding `ProcessBeanAttributes<T>`,
which matches the managed class or product type and exposes the annotated
declaration and its attributes. Attribute replacement and configuration
and bean vetoes remain unsupported.

Bean registration notifications follow attribute discovery. `ProcessBean<T>`
matches the declaring class, including for producers. `ProcessManagedBean<T>`
selects class beans. `ProcessProducerMethod` and `ProcessProducerField`
match the product type first and the declaring class second. Events expose
the manager's cached bean, its annotated declaration and the disposed
parameter when one exists. These checks cover ordinary WAR beans. Synthetic
beans, session beans and invoker configuration remain outside this path.

A build-compatible extension annotated with
`@SkipIfPortableExtensionPresent` is skipped when the named portable
extension is registered. Without that registration its callbacks run as usual.

For WARs, the compiler reads `BuildCompatibleExtension` service descriptors
and calls `@Discovery` methods in ascending priority order before resolving
injection points. Each provider has one instance during discovery. Methods
can take no arguments or combine `ScannedClasses`, `Messages` and
`MetaAnnotations` in any order. Adding one class from a library with
discovery disabled leaves its other classes excluded.

`MetaAnnotations.addQualifier` enables qualifier matching, including member
values. A stereotype registered by `addStereotype` can supply a scope via
`ClassConfig.addAnnotation(Class)` for a bean already discovered or explicitly
added to the scan. The compiler keeps these changes separate from Java
reflection. Interceptor metadata includes bindings added with
`addInterceptorBinding`. Custom contexts, configuration inspection, annotation
removal and annotation instances as configuration arguments are unsupported.

After discovery, the compiler invokes `@Enhancement` methods in priority
order on the same extension instances. Each callback takes a class, field
or method configuration or its corresponding language model interface,
plus optional `Messages`. The compiler matches `types`, `withSubtypes` and
`withAnnotations` against scanned classes. An annotation on a member
can select its class or a subclass. Member callbacks visit fields and
methods in the application superclass chain, including private members,
hidden fields and overridden methods. Only the selected class contributes
constructors. Synthetic members are excluded. `FieldInfo.declaringClass()`
and `MethodInfo.declaringClass()` identify the original declaration.

The injector tracks each enhanced member by selected bean, declaring class,
name and JVM descriptor. A child-specific injection marker or parameter
qualifier leaves the parent and sibling beans unchanged. Run
`bash tests/compare-servlet-cdi-inherited.sh` for the Weld comparison.

`ClassConfig`, `FieldConfig` and `MethodConfig` support `info()` and
`addAnnotation(Class)`. Declaration information covers names, access flags
and constructor identification. Added markers participate in CDI injection,
scope and qualifier resolution. Overloads have separate configurations
keyed by JVM descriptor. Enhanced producer, observer and disposer
registration on inherited members and full language model navigation
remain unsupported.

`MethodConfig.parameters()` and `MethodInfo.parameters()` return parameters
in declaration order for methods and constructors. Parameter names come from
the class file's `MethodParameters` attribute and fall back to `arg0`, `arg1`
and so on. `ParameterConfig.info()` exposes `name()` and `declaringMethod()`.
Use `ParameterConfig.addAnnotation(Class)` to add a marker qualifier at one
position. The compiler keeps other parameters and overloads independent.
Run `bash tests/compare-servlet-cdi-parameters.sh` for the Weld comparison
with and without `javac -parameters`.

For enhanced injection points, `getAnnotation(Class)`, `isAnnotationPresent`
and `getAnnotations()` on the CDI field, declaring callable and declaring
type include markers added by the extension. The underlying Java reflection
objects keep their original annotations. As in Weld 6.0.3, the CDI default
method `getAnnotations(Class)` delegates to reflection and returns only
annotations visible there. Adding a marker to a method leaves the annotations
on its parameters unchanged.

The compiler runs these methods in a temporary Wasm module with bounded
fuel, memory and output. Calls requiring application host services or WASI
trap during compilation. The CLI prints information and warnings to stderr.
The compiler collects errors across extension callbacks and rejects the WAR
if any were reported. For `error(Exception)` it reports the
exception message. It does not render source locations for overloads with
an annotation target, bean or observer.

After applying enhancements and reading bean descriptors, the compiler runs
`@Registration(types = ...)` methods with one `BeanInfo`, `InterceptorInfo`
or `ObserverInfo` and optional `Messages`.
Each matching class bean, producer method or producer field is reported once
per callback. Selection respects `@Typed`. Registration exposes the bean kind,
declaring class, producer member, name, scope, alternative flag and priority.
A callback can keep this metadata for validation without creating the bean.
Run `bash tests/compare-servlet-cdi-registration.sh` to compare against Weld.

After the first registration pass, `@Synthesis` callbacks receive
`SyntheticComponents` and optional `Messages`. The compiler passes new
beans to matching `@Registration` callbacks before validation. Class-based
`addBean`, `type`, `scope`, marker qualifiers, names, alternatives, priorities,
`createWith` and `disposeWith` are supported. The creator and optional
disposer must each have a no-argument constructor. Both receive an
`Instance<Object>` lookup and parameters from `withParam` for `String`,
`boolean`, `int`, `long`, `double` and `Class`. Use wrapper classes such as
`Long.class` to retrieve primitive values.

Run `bash tests/compare-servlet-cdi-synthesis.sh` to check the phase order,
creation, qualified injection, lookup and scope behavior. For generated
beans javawc returns true from `BeanInfo.isSynthetic()`. Weld 6.0.3 returns
false in this test, so the script checks this flag separately.

Run `bash tests/compare-servlet-cdi-synthetic-disposal.sh` to compare
parameter values during creation and disposal, reverse-order destruction
of dependent products and destruction through an application-scoped proxy.
Language-model builder arguments, stereotypes and array, enum, annotation
and invoker parameters remain unsupported.

`SyntheticComponents.addObserver(Class)` accepts a declaring class, marker
qualifiers, priority, async flag, transaction phase, scalar parameters and
an `observeWith` callback. The default declaring class is the extension.
The second registration pass includes new observers. At delivery,
`EventContext` carries the event and metadata with its runtime class and
qualifiers, including those supplied by `Event.select`.
`EventMetadata.getInjectionPoint()` resolves the original injected field or
parameter. Selected emitters and asynchronous notifications retain that site.
Container lifecycle events have no injection point. The linker includes the
reflection lookup only when the getter is reachable.
Run `bash tests/compare-servlet-cdi-synthetic-observer.sh` to compare
registration, synchronous delivery and `fireAsync` with Weld. The test uses
a direct executor and does not require worker threads.

Methods with `@Observes` or `@ObservesAsync` can take `EventMetadata`
alongside injected dependencies. An injected `Event<Box<String>>` reports
a `ParameterizedType` when the payload class is `Box`. Run
`bash tests/compare-servlet-cdi-event-metadata.sh` to compare typed event
routing, qualifiers and injection sites against Weld.

The linker follows superclass and interface signatures to infer a subclass's
type arguments from the injected event type. It uses these arguments for
both observer matching and `EventMetadata.getType()`. For example, firing a
`Reverse<X, Y> implements Pair<Y, X>` through `Event<Pair<Integer, String>>`
reports `Reverse<String, Integer>`. Concrete subclasses with fixed arguments
can reach parameterized observers even through `Event<Object>`. When the
signature leaves variables unbound, the runtime cannot recover them from
the erased object. Run `bash tests/compare-servlet-cdi-event-inheritance.sh`
for the Weld comparison.

`Event.select(TypeLiteral, ...)` uses the class file signature of the
literal subclass to recompute observer matches and the selected event type.
Further selections retain the original injection site and accumulate
qualifiers without changing sibling selections. Literals whose type
variables remain unresolved are rejected at selection time. Run
`bash tests/compare-servlet-cdi-event-selection.sh` for generic, wildcard
and inherited events, including asynchronous delivery with a direct executor.

Observer callbacks match the raw observed event class and its supertypes.
Ordinary synchronous and asynchronous observers expose the declaring bean,
method, event parameter, priority, reception and transaction phase. The
event type view supports class declarations and the generic class of a
parameterized event. Reporting the phase does not schedule a transaction.
Run `bash tests/compare-servlet-cdi-observers.sh` to compare registration
and synchronous event delivery against Weld.

Interceptors enabled by `@Priority` or by the archive's `beans.xml` participate
in both `BeanInfo` and `InterceptorInfo` callbacks. The extension can inspect
interception types and binding annotation names and declarations. Run
`bash tests/compare-servlet-cdi-interceptors.sh` to compare this metadata
against Weld. Build-time binding member values, qualifier and type argument collections,
and `InvokerFactory` parameters remain unsupported.

`BeanManager.resolveInterceptors` filters enabled interceptors by interception
type and supplied bindings. It preserves priority and XML ordering. Descriptor
lookups expose binding annotations without instantiating interceptors.
Bindings declared on other binding annotations are expanded during linking.
The comparison in `tests/compare-servlet-cdi-manager-interceptors.sh`
covers direct `AROUND_INVOKE` and `POST_CONSTRUCT` calls.

`Interceptor.intercept` runs inherited callbacks on the supplied instance,
starting with the superclass. The callbacks share a wrapper that forwards
parameters, target, timer and context data to the caller's `InvocationContext`.
After the last callback, `proceed()` invokes the caller's continuation.
Returning early skips the remaining callbacks. Repeating `proceed()` replays
the remaining chain, including after a caught Java exception. Run
`tests/compare-servlet-cdi-interceptor-chain.sh` for the Weld comparison.
Checked exceptions can propagate directly from the SPI call. The runtime
does not implement Weld's vendor-specific exception wrapper.

For injected class beans, the compiler links `@AroundInvoke` methods to
matching business methods using class and method bindings. Prioritized
interceptors run before those selected by the archive's `beans.xml`.
Each contextual instance owns its interceptor instances. Each invocation
has its own parameter array, context data map and position in the chain.
An interceptor can change the parameters, call `proceed()`, handle a Java
exception or return directly. Run `bash tests/compare-servlet-cdi-invoke.sh`
to compare application-scoped and dependent beans with Weld over two requests.

At invocation time, `getInterceptorBindings()` exposes the effective binding
annotations as an immutable set. A method annotation replaces the same
class annotation, including its defaults. Members marked `@Nonbinding`
are readable but do not affect interceptor selection. The typed lookups
return null or an empty set when no binding matches. Run
`bash tests/compare-servlet-cdi-bindings.sh` to compare these results and
application-defined invocation contexts with Weld.

For repeatable bindings, the linker checks the container declared by
`@Repeatable` before expanding its contents. All distinct required values
must match. A method binding replaces all class bindings of the same type.
The invocation context retains the other binding types and collapses equal
annotations. Run `bash tests/compare-servlet-cdi-repeatable.sh` for the Weld
comparison, including unrelated annotation arrays.

Class bindings also select `@PostConstruct` and `@PreDestroy` interceptors,
including for beans without their own callbacks. Field and initializer
injection precede the post-construct chain. The same interceptor instance
can participate in initialization, business calls and destruction.
Lifecycle `proceed()` runs the next interceptor or the bean callbacks and
returns null for void callbacks. Method, constructor and timer queries
return null. Reading or replacing parameters throws `IllegalStateException`.
Run `bash tests/compare-servlet-cdi-life-intercept.sh` to compare dependent
instance creation and explicit destruction with Weld.

For class beans, `@AroundConstruct` wraps the constructor selected by CDI.
Constructor-level bindings override class bindings for this phase. The
context exposes the selected constructor and its injectable arguments.
The target becomes visible only after the constructor returns. Field
injection and post-construct callbacks run after the chain completes.
Returning without constructing the target causes a `CreationException`.
Run `bash tests/compare-servlet-cdi-construct.sh` to compare constructor
metadata, argument replacement, initialization order and failed creation
against Weld.

Primitive argument
replacement currently requires the corresponding wrapper type. The
comparison does not cover self-invocation, producer results or passivation.

After linking the WAR and before returning the Wasm bytes, the compiler
runs `@Validation` methods in ascending priority order. These methods take
no arguments or receive `Messages`. They share the earlier extension
instances and the same execution budget. Deployment metadata is frozen
during validation. A reported discovery error still permits validation
to run if linking succeeds. The CLI combines diagnostics and rejects the
deployment when any phase reports errors.

Run `bash tests/compare-servlet-cdi-validation.sh` for the Weld comparison
of phase order, a validation-only provider and error aggregation.

Run `bash tests/compare-servlet-cdi-discovery.sh` to compare WAR behavior
with Weld SE both with and without a registered provider. The failure case
checks that errors from two callbacks are reported together and that the
compiler does not create a Wasm file for the rejected deployment.

Each `@Dependent` injection or provider lookup creates a separate instance.
When the owning component shuts down, javawc invokes its `@PreDestroy`
callback before releasing dependent instances and their own dependencies.
The runtime retains destruction records only for instances with callbacks.
`Instance.destroy()` releases a dependent result from its provider queue.
A handle creates its result on first access and releases it at most once.
For application, request, session and conversation scopes, explicit destruction
detaches the current instance before callbacks and dependent cleanup. The
same proxy resolves a fresh instance on its next method call. Destroying
an unused proxy does not create a bean.
Run `bash tests/compare-servlet-cdi-instance.sh`
to compare lookup, streams and dependent cleanup with Weld. The Jakarta
variant also exercises CDI 4 handles.

In a WAR, `Instance.Handle.getBean()` exposes the declaring class, scope,
bean name, alternative status, qualifiers, stereotypes and exposed types
without creating a contextual instance. Qualifier metadata retains
`@Nonbinding` values. The type set respects `@Typed` and uses reflection
objects for parameterized supertypes. Run
`bash tests/compare-servlet-cdi-metadata.sh` to compare managed beans and
producer methods with Weld.

For a dependent producer, `Instance.destroy(product)` and
`Instance.Handle.close()` match the returned Java reference and dispose
the associated producer arguments. Closing a handle before its first
successful lookup leaves it available. A null result also allows a retry.
The owning context retains the null result for its disposer until release.
Once the handle has destroyed a non-null reference, further calls to
`get()` throw `IllegalStateException`.

A dependent bean or producer can receive the current
`InjectionPoint`. The linker specializes factories that need the caller's
metadata. Nested producer calls retain distinct sites, even when two
sites differ only in a `@Nonbinding` qualifier member. The metadata
includes the declaring bean, resolved type, member, annotated field or
parameter, qualifiers and transient flag. This path covers direct field,
constructor and initializer injection. It also covers lookups through an
injected `Provider<T>` or `Instance<T>`, including iterators and handles.
In these lookups, `InjectionPoint.getType()` describes `T` while
`getAnnotated().getBaseType()` describes the declared wrapper type.
A child of an injected `Instance` reports the type selected by class or
`TypeLiteral` and the merged qualifier set. Its annotated member still
describes the original injection site. Iterators and handles retain that
selection. Parent and sibling views share the dependent destruction queue
and keep independent metadata. A standalone `BeanManager.createInstance()`
selection reports its type and qualifiers with no declaring bean, member
or annotated declaration. `BeanManager.getReference()` supplies a null
injection point. Run `bash tests/compare-servlet-cdi-current-point.sh`,
`bash tests/compare-servlet-cdi-selected-point.sh` and
`bash tests/compare-servlet-cdi-manager-current-point.sh` to compare with Weld.

`Bean.getInjectionPoints()` returns a cached set for each descriptor. For a
managed bean it includes injected fields, constructor parameters and
initializer parameters. For a producer method it includes the method's
parameters. Inherited fields use the resolved generic type. The linker emits
these reflection records only when the getter is reachable. Run
`bash tests/compare-servlet-cdi-points.sh` to compare the owner, members,
qualifiers, field annotations, flags and parameter positions with Weld.
The annotated view keeps the declaration's original generic type. For
example, an inherited field declared as `T` has a type variable as its
annotated base type, while its injection point reports the resolved type.
`getTypeClosure()` includes parameterized supertypes. `getDeclaringType()`
links back to the declaring class and exposes its fields, methods and
constructors, including private members. The annotated member lists cover
the application class hierarchy and exclude synthetic declarations.
The injector still omits overridden initializers from the injection points.
Declaring conflicting scopes on one bean is a deployment error.

The WAR runtime injects a `Conversation` proxy. A transient conversation
belongs to one exchange and needs no HTTP session. Calling `begin()` or
`begin(id)` promotes it without replacing its `@ConversationScoped` beans.
Later requests resume it with the `cid` parameter in the same HTTP session.
Use `conversationPropagation=none` to start a separate transient conversation.
The host retains the active conversation across asynchronous suspension.
A concurrent attempt to acquire the same ID fails immediately with
`BusyConversationException`. A missing ID raises `NonexistentConversationException`
and leaves a fresh transient context for the caller.

Calling `end()` keeps the beans accessible through the rest of the request.
The runtime releases transient beans at completion and checks idle timeouts
on the next request for that session. Conversation state resides in memory.
The compiler checks serializability of beans and their direct dependencies
for this passivating scope. Run `bash tests/compare-servlet-cdi-conversation.sh`
to compare the application against Weld's bound conversation context.

An injected `RequestContextController` can activate a request context outside
an HTTP request. The runtime tracks the Java thread and the controller that
owns the context. Deactivation by another controller leaves it active.
An HTTP request keeps its container-managed context until completion.
Run `bash tests/compare-servlet-cdi-control.sh` to compare both namespaces
with Weld.

Servlet injection supports lazy client proxies for `@ApplicationScoped`,
`@RequestScoped` and `@SessionScoped` beans. A method call through a directly
injected reference or a `Provider<T>` resolves the instance for the deployment,
request or HTTP session. Async redispatch keeps the request instance until
completion. Calling a session proxy creates an HTTP session if needed.
Session beans survive ID rotation and receive `@PreDestroy` on invalidation,
timeout or shutdown. They live in memory within one deployment.

The compiler checks that linked session beans implement `Serializable`.
Directly injected dependent and singleton beans must also implement it
unless the field is `transient` or the parameter has `@TransientReference`.
Normal scopes and `Provider<T>` use indirect references. Javawc releases
temporary dependent arguments when the constructor or initializer returns,
before the next injection or `@PostConstruct`. These checks cover injection
points. Persisting and restoring session state and replicating it across
processes remain open.
The Weld comparison covers Jakarta and legacy Java EE names separately
and Jakarta Servlet and Inject with `javax.enterprise` annotations in one WAR.
A subclass inherits these three scopes or `@Dependent`
unless it declares its own scope. A request proxy invoked outside an active
request throws `ContextNotActiveException`, which callers can also catch
as `ContextException`. Full CDI scope and lifecycle management remain open. The
[Jakarta EE Core Profile 11 plan](PLAN.md#jakarta-ee-core-profile-11)
tracks the remaining runtime work. Run `bash tests/compare-jakarta-core.sh`
with Java 17, 21 or 25 and the API jars listed in the script in the local Maven
repository. Only the reference JVM and javac use those jars.

### Jakarta namespace compatibility

By default, legacy Java EE references resolve to their Jakarta equivalents.
This covers all Jakarta API types currently provided by javawc, including
Servlet, JSON-P, Annotations, Inject and the supported CDI types.
The runtime derives legacy names from its registered Jakarta classes.
Run `bash tests/compare-jakarta-runtime-aliases.sh` to check class identity,
array types and virtual classfile bytes under both spellings for every
registered Jakarta type across all five Java targets. The checks include
single-argument `Class.forName`, loader-based lookup and absolute paths
passed to `Class.getResourceAsStream`. A legacy class resource shares the
canonical entry and its module access restrictions. The probe also
parses a method descriptor built from each legacy name and checks its
two-dimensional array parameter and return type against the Jakarta classes. For each public
type the test also compiles class and array literals against temporary
`javax.*` declarations. The probe JAR contains no Jakarta or Java EE API
classes.
For mixed packages such as `javax.annotation`, it matches individual
types so that `javax.annotation.processing` and unrelated annotations
keep their original names. Java SE packages such as `javax.crypto` and
`javax.net.ssl` also keep their names.
Class descriptors, generic signatures,
`Class.forName`, `ClassLoader.loadClass` and class resource lookups use the same
mapping. The compiler also resolves legacy class names in the JAR manifest
(`Main-Class` and Spring Boot `Start-Class`), in `--entry` and in native-image
proxy interface lists. Use the spelling supplied to `--entry` when calling
the exported function with `--invoke`. For classpath services, `ServiceLoader` translates both the service
name in the `META-INF/services` filename and the provider names inside it.
Listing a provider under both names registers it once.
Direct class loader lookups of `META-INF/services/javax.*` and
`META-INF/services/jakarta.*` also accept the alternate spelling when the
service types resolve to the same class. The exact filename wins if both
exist. Reading the file returns its original bytes.

For legacy Java EE packages on the module path, javawc also translates
package membership, exports and opens for the classes it moves. Qualified
access still uses the original target module names. Automatic modules
derive their exported packages from the translated classes. Module names
themselves are unchanged. For unambiguous package names, `Package.getPackage`,
`ClassLoader.getPackage`, `ClassLoader.getDefinedPackage`, `Module.isExported`
and `Module.isOpen` also accept the legacy spelling. The returned package
keeps its Jakarta name. Package lists contain no extra alias entries.

For additional Jakarta packages, the compiler derives aliases from the
classes on the deployment class path. For example, an application compiled
against `javax.example.extension.Widget` can use a packaged
`jakarta.example.extension.Widget` implementation. Both spellings then
refer to the same class, including in casts, array
types, reflective method lookups, annotation values and method references.
This also applies when a custom loader calls `URLClassLoader.findClass`
or passes a legacy name to `ClassLoader.defineClass` with a byte array or
`ByteBuffer`. Within that loader, `findLoadedClass` accepts either spelling
for the same definition. Run `bash tests/compare-jakarta-loader.sh` to
check both namespace settings.
Run `bash tests/compare-jakarta-metadata.sh` to compare a mixed-namespace
caller with one compiled against the Jakarta API alone. This also checks
runtime descriptors passed to `MethodType.fromMethodDescriptorString` and
preserves unrelated package segments such as `app.ILjavax.servlet`.
On the module path, service binding resolves inferred aliases in
`uses` and `provides` before selecting provider modules. Automatic modules
also accept legacy service filenames and provider names in `META-INF/services`.
Run `bash tests/compare-jakarta-module-services.sh` to check mixed namespaces.
These inferred aliases never override
a packaged legacy class or a Java SE package.
Class loaders also accept `javax/` paths for package data stored under
`jakarta/`. This includes explicit JAR directory entries queried with
or without a trailing slash. A Jakarta class can read package data stored
under `javax/` using a relative path. This also works for runtime-provided
packages such as `jakarta.annotation` and additional packages inferred from
the deployed classes. An exact resource
path takes precedence when both files exist. Alternate names share the
same stored bytes and access checks. Run
`bash tests/compare-jakarta-resources.sh` to check both settings.

When reading Java object streams, `ObjectInputStream` resolves legacy
class names and reference array components using the same aliases before
filtering and allocation. String values keep their original spelling.
Normal serialization compatibility checks still apply. If a class moves
between namespaces, preserve its original `serialVersionUID` explicitly
because the default value depends on the binary name.
Run `bash tests/compare-jakarta-serialization.sh` with javax.inject 1 and
jakarta.inject-api 2.0.1 in the local Maven repository to check both settings.

WAR deployments use the same aliases for `--servlet`, servlet and filter
classes, listeners, lifecycle callbacks and exception types in deployment
descriptors. Initializer providers and `@HandlesTypes` discovery also use
the translated class names. Run `bash tests/compare-jakarta-war.sh` to
check these aliases with a servlet and an initializer packaged under
`jakarta.example.extension`.
The resulting class reports its Jakarta binary name. Ordinary string
literals and Java SE packages such as `javax.annotation.processing`,
`javax.transaction.xa` and `javax.xml.parsers` keep their original spelling.
Use `--no-javax-to-jakarta` on `compile` or direct JAR execution to disable
remapping. This requires the original API classes to be available.
Run `bash tests/compare-jakarta-alias.sh` to exercise both settings. Namespace
translation alone cannot supply removed methods or unimplemented APIs.

### Servlet lifecycle callbacks

The web container links `@PostConstruct` and `@PreDestroy` callbacks on
servlets, filters and listeners. A descriptor can override each callback
for its declaring class. The callback order follows Tomcat, including private
methods in superclasses. The comparison uses embedded Tomcat with naming
enabled. Run `bash tests/compare-servlet.sh` with `--lifecycle`,
`--lifecycle-complete`, `--lifecycle-xml` or `--legacy-lifecycle`. The last
case builds a Servlet 2.5 WAR with `javax.annotation-api` 1.2 and compares it
with the equivalent Jakarta WAR on Tomcat.

Run `bash tests/compare-jakarta-api.sh missing.tsv` on JDK 25 to compare
public and protected declarations with the API jars in the local Maven
repository. The output counts matching declarations. It does not measure
behavior or TCK compliance.

For behavior checks use `bash tests/compare-servlet.sh --legacy-api` with
Tomcat 9.0.118 (`JAVAWC_TOMCAT9` overrides the local Maven jar path) or
`--servlet-api` with Tomcat 11.0.27. The legacy test covers deprecated
context, session, request and response methods. The current test covers
stream overrides and run-as registration metadata. Cookie string output
follows Tomcat 11 and omits the cookie value and attributes, which the
standalone Servlet 6.1.0 API jar includes.

The runtime provides `HttpConstraintElement`, `HttpMethodConstraintElement`
and `ServletSecurityElement`, including construction from `@ServletSecurity`.
Run `bash tests/compare-servlet-constraints.sh` to compare both namespaces
with Tomcat 11.0.27 and 9.0.118. Set `JAVAWC_TOMCAT11` or `JAVAWC_TOMCAT9`
to override the reference jars for this test.

During startup, `ServletRegistration.Dynamic.setServletSecurity` installs
method-specific rules on current and subsequent mappings. It returns URL
patterns already protected by the deployment descriptor. A later call during
startup replaces the previous programmatic rules. After startup the runtime
throws `IllegalStateException`. Run `bash tests/compare-servlet.sh --dynamic-security`
or `bash tests/compare-servlet.sh --legacy-security` to compare the HTTP
responses with Tomcat 11 or 9. In these tests, both versions of Tomcat treat
`**` in a programmatic constraint as any authenticated user even when
`web.xml` declares a role with that name. Use explicit role names for
restricted access.

The binary host applies `@ServletSecurity` permit, deny, and
HTTP method rules before dispatch. Constraints from `web.xml` and web
fragments take precedence over annotations on the same URL pattern. The host
applies descriptor constraints to servlet and static requests, including
method lists and exclusions. A deployment that declares BASIC can use
`serve --realm` to authenticate named roles. `HttpServletRequest.authenticate`,
`login`, and `logout` use that authentication state in the current request.
Programmatic login can also associate the principal with an existing session
and rotate its ID. Logout clears that association. The descriptor's
`deny-uncovered-http-methods` flag denies methods without a rule at the best
matching security pattern. A servlet's `security-role-ref` mappings apply to
`isUserInRole` in that servlet and its active dispatch. URL authorization
uses the realm's declared roles. For `CONFIDENTIAL` or `INTEGRAL` constraints,
the HTTP listener sends a 403 or redirects before BASIC authentication when
`serve --https-redirect-origin https://HOST[:PORT]` is configured. The redirect
preserves the request path and query. Run `serve --tls-cert chain.pem
--tls-key key.pem` for an inbound TLS listener with ALPN for HTTP/1.1 and HTTP/2.
Servlets see HTTPS connection properties and secure session cookies from the
negotiated connection. Requests expose the negotiated protocol, cipher suite,
key size and session ID under `jakarta.servlet.request.*` before request
listeners run. These values survive forwards and asynchronous redispatch.
Plain HTTP has no TLS attributes. The listener does not request client
certificates. Its OpenSSL context caches up to 1,024 sessions, using stateful
resumption for TLS 1.2 and TLS 1.3. This keeps the TLS 1.2 session ID available
to the servlet. Recompile WARs to expose these properties.
[Servlet TLS comparison](../tests/fixtures/ServletTlsAttributesProbe.java)
covers HTTP/1.1 and HTTP/2. Legacy WARs can read and enumerate
`javax.servlet.request.cipher_suite`, `key_size` and `ssl_session_id`
with namespace mapping enabled. Only the native TLS listener supplies this
metadata. WASI HTTP deployments without a JavaWC runtime host remain in
progress.
[Jakarta Servlet lifecycle and URL mapping](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1)
· [Servlet authorization comparison](../tests/fixtures/ServletSecurityProbe.java)
· [BASIC authentication comparison](../tests/fixtures/ServletBasicAuthProbe.java)
· [Programmatic authentication comparison](../tests/fixtures/ServletProgrammaticAuthProbe.java)
· [Descriptor security comparison](../tests/fixtures/ServletDescriptorSecurityProbe.java)
· [Uncovered HTTP methods comparison](../tests/fixtures/ServletDenyUncoveredProbe.java)
· [Servlet role reference comparison](../tests/fixtures/ServletRoleReferencesProbe.java)
· [Servlet transport guarantee comparison](../tests/fixtures/ServletTransportProbe.java)
· [Servlet TLS comparison](../tests/fixtures/ServletTlsProbe.java)

WAR services can declare `ServletContainerInitializer` implementations.
The runtime invokes them before context listeners and eager filters and
servlets. The compiler resolves `@HandlesTypes` against the included WAR
classes, including inherited types and runtime-visible declaration markers.
The set contains class mirrors without triggering class initialization.
`ServletContext.ORDERED_LIBS` exposes the included library names in their
deployment order before initializers and listeners run. Explicit empty ordering
produces an empty list. Unordered deployments leave the attribute absent.
With namespace mapping enabled, the context lists both the Jakarta and
legacy names for each present `ORDERED_LIBS` or `TEMPDIR` attribute.
Both names refer to a single entry. Applications can replace and remove
`ORDERED_LIBS` through either name.
Run `bash tests/compare-servlet.sh` with `--ordered`, `--legacy-ordered` or
`--mixed-ordered` to compare library ordering and attribute access with Tomcat.
[ServletContainerInitializer](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/servletcontainerinitializer)
· [Ordered library comparison](../tests/fixtures/ServletOrderedLibrariesProbe.java)

Before context initializers run, `javawc-cli serve` provides a writable
directory as a `java.io.File` under `ServletContext.TEMPDIR`. Each deployment
has its own host directory mounted at the guest path `/.javawc-tmp`.
No `--dir` flag is needed. Like Tomcat, the runtime ignores attempts to
replace or remove the attribute. Files persist across requests until the
application deletes them or the host removes the directory on orderly
shutdown. This mount does not change `java.io.tmpdir`.
Run `bash tests/compare-servlet.sh --tempdir` or use `--legacy-tempdir`
for the Servlet 4 API. Both tests check file access and shutdown cleanup.

Servlets and filters registered with async support can use `startAsync`,
`AsyncContext.start`, `dispatch`, `complete`, and timeouts. Async redispatch
selects `ASYNC` filters and can start another async cycle. The host can serve
other requests while it waits for an async request's input or timeout.
`ServletInputStream` supports `ReadListener`, readiness checks, and
notifications for end of input and read errors. `AsyncContext.addListener`
notifies registered `AsyncListener` instances in registration order.
`AsyncEvent` carries the request and response for the registration and the
original throwable on failure. A listener can register again in `onStartAsync`
to receive events from the new cycle. Timeout and async redispatch error
callbacks can complete or dispatch the request before the container uses its
error page. `createListener` instantiates classes with a public zero-argument
constructor. Jakarta EE resource injection is in progress.
[Servlet asynchronous processing](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#asynchronous-processing)
· [AsyncEvent](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/AsyncEvent.html)
· [Non-blocking I/O](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#non-blocking-io)

Run `bash tests/compare-servlet.sh --async-io-handoff` to check listener
lifetime across redispatch. The runtime drains accepted writes and advances
the source `ByteBuffer` before releasing the previous listeners. The target
can read the remaining body synchronously or register new listeners after
`startAsync()`. A second registration after EOF does not repeat
`onAllDataRead()` for the same request.

Run `bash tests/compare-servlet.sh --async-access` to compare core Wasm
and the WASI HTTP component with Tomcat 11. The `--legacy-async-access`
variant compares the same servlet built for `javax.servlet` with Tomcat 9
using the default namespace mapping. After an accepted dispatch,
`AsyncContext.getRequest()` and `getResponse()` throw `IllegalStateException`.
A failed dispatch leaves access intact. Calling `startAsync()` again
establishes a new request and response pair. Immediately after explicit
`complete()`, the runtime follows Tomcat 11.0.27 and still allows access.

Binary WARs served by the embedded host expose HTTP/1.1 chunked and HTTP/2
request trailers through `isTrailerFieldsReady()` and `getTrailerFields()`.
Trailers are available after the body reaches EOF, including in a
`ReadListener.onAllDataRead()` callback. The returned map is a snapshot with
lowercase keys. An early close or read failure does not make unread trailers
available.
[HttpServletRequest trailer fields](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/http/HttpServletRequest.html#getTrailerFields())

The embedded host evaluates the `HttpServletResponse` trailer supplier at
response completion, including async and non-blocking writes. HTTP/2 sends
the resulting fields in a final HEADERS frame. HTTP/1.1 sends chunked trailers
when the client advertises `TE: trailers` and the response declares the field
names in its `Trailer` header.
[Response trailer comparison](../tests/fixtures/ServletResponseTrailersProbe.java)

`ServletRequest.getRequestId()` and `getServletConnection()` preserve their
identities across forwards and async redispatch. Requests on the same live
HTTP/1 or HTTP/2 connection share a `ServletConnection` object.
`getProtocolRequestId()` exposes the HTTP/2 stream ID and returns an empty
string for HTTP/1 requests.
[Request identity comparison](../tests/fixtures/ServletRequestIdentityProbe.java)

`ServletInputStream.read(ByteBuffer)` shares the HTTP input buffer and checks
readiness before consuming body data. The default wrapper preserves virtual
bulk reads. Blocking `readLine()` preserves the line ending and returns the
number of bytes copied.
[Servlet input buffer comparison](../tests/fixtures/ServletInputBufferProbe.java)

`ServletRequest.getReader()` decodes the same streamed body as `getInputStream()`
using the selected request charset. The request reuses its reader across calls
and enforces exclusive access between the reader and byte stream. For form data
with no charset, the reader applies the Servlet 6.1 US-ASCII default.
[Servlet reader comparison](../tests/fixtures/ServletRequestReaderProbe.java)

`ServletOutputStream` uses the bounded HTTP response queue for non-blocking
writes. After the first `onWritePossible`, an `isReady()` call that returns
false requests another callback once capacity is available. The host drains
accepted writes outside the Wasmtime store. `ByteBuffer` positions advance
before the next readiness callback once the queued bytes have been accepted.
`close()` returns immediately and the host drains buffered output before
ending the response. A detected client disconnect invokes
`WriteListener.onError`.
[ServletOutputStream](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/ServletOutputStream.html)

For binary WARs served by `javawc-cli serve`, `HttpServletRequest.upgrade()`
instantiates the application's handler and negotiates an HTTP/1.1 upgrade.
After the servlet and its filters return, the host hands the raw connection
to `HttpUpgradeHandler.init(WebConnection)`, including any bytes already
read past the HTTP headers. The connection supports blocking I/O and
readiness callbacks through `ReadListener` and `WriteListener`.
Readiness waits release the shared Wasmtime store. A blocking call holds
the store until it returns. The host calls `destroy()` when the connection
closes. Raw connection handoff in external WASI HTTP components is in progress.
[Jakarta Servlet HTTP upgrade processing](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#upgrade-processing)

### HTTP clients

Compiled binary JARs and WARs use `java.net.http.HttpClient` through the
embedded Wasmtime runtime. The core Wasm artifact and direct WASI HTTP
component requests use JavaWC's host transport. Hyper handles HTTP, and
platform OpenSSL handles HTTPS.

```sh
javawc-cli compile --java-version 21 app.jar -o app.wasm
javawc-cli run app.wasm
```

The binary path supports `send()` and `sendAsync()` with absolute HTTP and HTTPS
addresses, standard and custom request methods, request headers, connection
and request timeouts, and case-insensitive response header lookup.
`Duration.toMillis()` for timeout values uses the selected Java release's
rounding and overflow rules. Built-in
publishers send strings, byte arrays or slices, input streams, and empty bodies.
Handlers can return a string, a byte array, or an input stream, or discard the
body. String handlers use the charset from `Content-Type` when supported and
fall back to UTF-8. The HTTP/1.1 response parser converts horizontal tabs in
field values to spaces. A body handler receiving application-supplied
`HttpHeaders` sees the original internal tabs, which do not separate charset
parameters. Run `bash tests/compare-runtime.sh --http-content-type` to compare
both paths against OpenJDK.

`followRedirects` supports
`NEVER`, `NORMAL`, and `ALWAYS`. Relative locations resolve against the current
request URI. Redirects preserve or replace the request method and body based on
the response status. Cross-origin hops remove credentials and cookies.

The five-argument `URI` constructor accepts a registry authority and quotes
its reserved delimiters. Call `parseServerAuthority()` to require a valid
host and port. It returns the same URI on success or throws a
`URISyntaxException` with a UTF-16 error index when available.
Run `bash tests/compare-runtime.sh --uri-authority` to compare the constructors,
`URI.create` and server validation against OpenJDK.

`URI.relativize` preserves raw escapes, queries and fragments. URI ordering
through `compareTo` and `Comparable<URI>` follows the selected Java release.
Java 8 and 11 distinguish the case of hex digits in percent escapes when
ordering paths. Java 17, 21 and 25 ignore that difference.
Run `bash tests/compare-runtime.sh --uri-ordering` to compare ordering,
relative paths and resolution against OpenJDK.

For `HttpClient`, the Java request and response retain the original URI
for each hop. The transport omits user information and fragments.
HTTP/1.1 drops an empty query delimiter. HTTP/2 preserves it in `:path`.
The host normalizes literal Unicode in the path and query to NFC
before UTF-8 percent encoding and preserves existing percent escapes.
Redirect checks compare the original raw authorities, including user
information and explicit ports. Run
[`bash tests/compare-runtime.sh --http-target`](../tests/fixtures/HttpTargetProbe.java)
to compare synchronous and asynchronous HTTP/1.1 requests on loopback.
The Java 21 profile follows OpenJDK 21.0.13.1 when a redirect changes only
user information. OpenJDK 21.0.2 retained the supplied Cookie header in
this case.

A numeric port above 65535 can survive request construction. Each exchange
checks the port after request filters run and before publishing the body.
`send` throws `IllegalArgumentException`, while `sendAsync` returns a future
that completes exceptionally. Run `bash tests/compare-runtime.sh --http-port`
to compare the callback count and exception chain.

When a response contains multiple `Location` fields, `HttpClient` follows
the first and `HttpURLConnection` follows the last. For relative redirects,
`HttpClient` uses URI path normalization. `HttpURLConnection` preserves
empty path segments when resolving a URL, so `child//next` can reach a
different endpoint. For both direct URLs and redirects, `HttpURLConnection`
also sends literal percent signs in paths and queries, including incomplete
escapes such as `%Q0` and a trailing `%`. The fragment stays local.
`HttpClient` checks escape syntax when parsing the URI.
When an HTTP or HTTPS URL lacks an authority, the default proxy selector
rejects it. The Java 8 and 11 targets propagate `IllegalArgumentException`
with the protocol and missing host. Java 17, 21 and 25 wrap that exception
in an `IOException`. This also applies to same-protocol redirects such as
`Location: http:/next`.

On first use of the HTTP URL handler, the runtime reads `http.maxRedirects`
once for the application. The default is 20 attempts, including the first
request. A redirect and a retry after an authentication challenge each
consume one attempt. Exhaustion raises `ProtocolException` with the attempt
count. After the exception, `getURL()` and `getRequestMethod()` reflect the
last redirect target and method even if the client never sent that request.
When the last attempt was a Basic authentication challenge, the connection
retains the 401 status, reason phrase and `WWW-Authenticate` header.
For a redirect that exhausted the limit, `getResponseCode()` repeats the
protocol error. `HttpClient` has a separate retry setting and retains its
response history.
Run `bash tests/compare-runtime.sh --url-redirect-limit` to compare redirect
chains and Basic authentication callbacks with OpenJDK. The Java 25 checks
also cover zero and negative limits (one attempt), hexadecimal values and
invalid input (the default).

For redirects with user information in the authority, `HttpURLConnection`
preserves that information in `getURL()` and in the URI passed to
`CookieHandler`. A relative redirect inherits the previous authority.
The transport omits the user information from `Host` and does not turn
it into an `Authorization` header. Run
`bash tests/compare-runtime.sh --url-redirect-address` to compare
absolute, network-path, relative and multi-hop redirects with OpenJDK.

After protocol negotiation, `HttpClient` omits an automatically generated
`Content-Length: 0` for HTTP/2. It preserves positive lengths and an
explicit zero supplied with `jdk.httpclient.allowRestrictedHeaders`.
HTTP/1.1 keeps its own framing rules. Run
`bash tests/compare-runtime.sh --http2-target` to compare the headers and
redirect bodies received over TLS with both protocols. Run
`bash tests/compare-runtime.sh --http-redirect-framing` to compare the
method, body and publisher retained across HTTP/1.1 redirects.

For a GET with a request body, `HttpClient` drops the publisher after a 303
and retains it after a 307. The previous request keeps its original publisher.
Run `bash tests/compare-runtime.sh --http-redirect-target`
to compare the actual request targets against OpenJDK.

For relative and network-path redirects, `HttpClient` uses the same
resolution code as `URI.resolve`. The derived URI retains the original
port spelling in `getRawAuthority()` while `toString()` and
`getRawSchemeSpecificPart()` render the numeric port. An absolute
Location retains its spelling. Subsequent hops use the raw authority
when deciding which request headers to forward.

For a followed redirect, the runtime distinguishes malformed URI syntax,
a missing authority on a same-scheme redirect, and a missing host or invalid
port. Run `bash tests/compare-runtime.sh --http-redirect-failure` to compare
the three redirect policies with OpenJDK. The Java 21 profile uses 21.0.13.1
for missing authorities. Earlier builds such as 21.0.2 can report a missing
host instead.

The `jdk.httpclient.redirects.retrylimit` property sets the number of attempts
available to the initial request, redirects, connection replays and Basic
authentication retries.
The default is five attempts. Each hop gets its own request timeout, and
`previousResponse()` exposes intermediate responses with their headers and
requests. Each send takes a separate request snapshot. A response retains
that hop's request and formats it as `(METHOD URI) status`. Repeated calls to
`request.headers()` reuse the same immutable headers and map. Empty requests
and `HttpHeaders.of` share the empty headers instance.
Same-origin redirects retain the sent request's `HttpHeaders` instance.
A change of authority filters the forwarded fields while keeping the
original spelling and order of repeated header values. The HTTP version
`Optional` is shared across both kinds of redirect. The Java 21 target
follows 21.0.13.1 here. In 21.0.2 a change to the URI user information
alone can leave the original headers in place.
Run `bash tests/compare-runtime.sh --http-response-history` to compare
direct requests, a 307 followed by a 302, and asynchronous redirects
against a loopback server that echoes forwarded headers.

If the connect or request deadline expires during the TLS handshake,
`HttpClient` reports `HttpConnectTimeoutException` with a
`ConnectException` cause. Once the connection is ready, a request
deadline reached while waiting for response headers produces
`HttpTimeoutException`. Run `bash tests/compare-http-timeout-phase.sh`
to compare exception chains for `send` and `sendAsync` using a loopback
server that accepts connections and withholds its response.

For HTTPS through an HTTP proxy, the client connect timeout ends when
the TCP connection to the proxy succeeds. The request deadline still
covers the CONNECT response and the tunneled TLS handshake. The archive
runtime does not impose an extra 600-second limit on connections, tunnel
setup, response headers or gaps between response body frames. The separate
WASI HTTP component host still defaults each unspecified transport timeout
to 600 seconds. A timeout while waiting for headers on an established
HTTP/2 session cancels the affected stream
and leaves the connection available for further requests.
Run `bash tests/compare-http-timeout-route.sh` with Node.js, OpenSSL and
keytool to exercise delayed proxy responses and HTTP/2 connection reuse.

When a TCP connection is refused before any HTTP bytes are sent,
`HttpClient` retries once even for POST. Set
`-Djdk.httpclient.disableRetryConnect=true` to disable this behavior.
The second attempt uses the remaining connect timeout and counts against
`jdk.httpclient.redirects.retrylimit`. Run
`bash tests/compare-http-connect-retry.sh` to compare synchronous and
asynchronous exception chains against OpenJDK on Linux.

If the HTTP/1.1 peer closes the connection before sending any response
bytes, `HttpClient` retries a GET or HEAD once. Setting
`-Djdk.httpclient.enableAllMethodRetry=true` or supplying the property with
an empty value extends this to other methods. A server may already have
processed the first request, so enabling this can repeat a write. The
runtime reads the property on the first exchange and shares the setting
across clients. A partial response header prevents this retry.
Run `bash tests/compare-http-method-retry.sh` to compare both the Java
results and the requests received by a loopback server.

On the Java 25 target, an HTTP/2 `REFUSED_STREAM` before final response
headers allows one retry within the retry budget. If a GOAWAY excludes
the request stream, the retry uses a new connection. A POST retry
subscribes to the body publisher again. A reset after final headers
does not trigger a retry. Run `bash tests/compare-http2-retry.sh` for
cleartext and TLS comparisons. The Java 21 checks compare request counts
and exception classes only.

`sendAsync()` starts a Rust transport
task and returns a `CompletableFuture` before the response arrives. Multiple
transfers can run concurrently. Futures support `join`, timed and untimed
`get`, completion and cancellation checks, and `cancel(true)` to abort a
transfer. Starting with Java 21, `shutdown()` drains accepted requests and
rejects new ones. `shutdownNow()` aborts outstanding work.

The embedded `HttpClient` host reads `jdk.http.maxHeaderSize` on the first
exchange. The default is 393,216 bytes. A nonpositive value disables the
Java size check. The underlying transport still has its own buffer and
field-count limits. For HTTP/1.1 the counter includes the status line and
32 bytes of overhead per line, and starts over after informational responses.
For HTTP/2 the client advertises the limit for decoded fields, including
pseudo-headers. A response that exceeds the limit fails with
`ProtocolException` before its body handler runs.
Run `bash tests/compare-runtime.sh --http-header-size` for HTTP/1.1 and
`bash tests/compare-runtime.sh --http2-header-size` for h2c and TLS.
For the Java 21 profile use OpenJDK 21.0.13.1 as the reference.
OpenJDK 21.0.2 ignores the HTTP/1.1 limit.

`jdk.httpclient.maxNonFinalResponses` defaults to eight informational responses
per exchange. Ordinary HTTP/1 and the native HTTP/2 path report a Java
`ProtocolException` when a peer exceeds the limit.
[Java networking properties](https://docs.oracle.com/en/java/javase/25/core/java-networking.html)
`awaitTermination(Duration)` observes interruption and lets other Java
threads run while waiting. `close()` waits for the client to terminate and
restores interruption after cancelling pending work. Binary futures support
`thenApply`, `thenAccept`, `thenRun`,
`thenCompose`, `exceptionally`, `exceptionallyCompose`, `handle`, and
`whenComplete`. Java callbacks run in the owning WasmGC store as the runtime
processes completions during waits, at compiled loop entries, or during Servlet
maintenance. They retain Java object identity, failure causes, and suppressed
exceptions. The non-async methods `thenCombine`, `thenAcceptBoth`, and
`runAfterBoth` wait for both inputs, including when one fails. They preserve
the argument order even when the second response arrives first.

`applyToEither`, `acceptEither`, and `runAfterEither` use the first completion.
A failure skips the callback and completes the dependent exceptionally.
If both inputs are already complete, the receiver wins. `CompletableFuture.anyOf`
accepts any number of inputs and leaves an empty result pending. Completing
one of these stages removes its listeners without cancelling the other
requests. Run
`bash tests/compare-runtime.sh --http-both` with Java 11 or later to compare
two concurrent requests against a loopback server. The `--future-async`
test also covers duplicate inputs, cancellations, and callback failures.
The `Async` variants accept an explicit `Executor` or use the default
executor. On Java 11 and later the runtime calls the receiver's
`defaultExecutor()`, including overrides. A queued task runs its callback
at most once and skips it if the dependent has already completed or been
cancelled. Executor rejection completes the dependent exceptionally.
`exceptionallyAsync` and `exceptionallyComposeAsync` are available in the
Java 17, 21, and 25 profiles. The runtime executes Java callbacks in
the owning WasmGC store, so these comparisons cover submission and
completion behavior but do not establish parallel Java execution.
[Java HttpClient](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpClient.html)
· [HttpClient lifecycle comparison](../tests/fixtures/HttpClientLifecycleProbe.java)

`HttpClient.newWebSocketBuilder()` supports direct `ws://` and `wss://`
connections on Java 11 and later. It supports text and binary fragments,
ping and pong, demand-driven listener callbacks, and the closing handshake.
Secure connections use the client's JSSE settings and OpenSSL for TLS before
the HTTP/1.1 upgrade. A configured proxy can tunnel WebSocket connections using
CONNECT and challenge-based Basic authentication.

WebSocket handshakes use the client's configured `CookieHandler`.
[The cookie comparison](../tests/compare-websocket-cookies.sh) records the
request headers seen by the handler and by the server for both `ws` and
`wss`. It covers a user-supplied Cookie header, Set-Cookie on 101 and 403
responses, handler exceptions and reuse of a stored cookie on reconnect.

WebSocket opening requests share HTTP request target encoding and header
validation with `HttpClient`. A URI needs a host and cannot contain a
fragment. The request target omits user information. The client honors
`jdk.httpclient.allowRestrictedHeaders` while reserving the WebSocket
handshake fields. Run `bash tests/compare-runtime.sh --websocket-opening`
to compare validation errors and the request observed by a loopback
server that rejects the upgrade.

Run `bash tests/compare-runtime.sh --websocket-frames` to compare the
[listener callbacks](../tests/fixtures/WebSocketFramesProbe.java) and frames
observed by a [loopback peer](../tests/fixtures/websocket_frames.py) after
a successful upgrade. The probe requests one event at a time. It covers
fragmented text and binary messages, a ping between bytes of a UTF-8
character, automatic pong replies and direct buffer positions after a send.
A close frame without a status reports 1005 to the listener and receives a
1000 reply. An exceptional completion of the listener's `onClose` stage
still allows the reply. Invalid continuations and truncated UTF-8 are
reported through `onError` as a `ProtocolException` with a nested cause.

Run `bash tests/compare-runtime.sh --websocket-tls` for the same exchanges
over `wss://`. The test generates a temporary loopback certificate and
repeats the connection with an unrelated trust anchor to verify
`SSLHandshakeException`. OpenJDK sometimes disconnects before its error
reply reaches the peer. The test checks any reply it receives from the JDK
and requires javawc to send 1002 for an unexpected continuation and 1007
for malformed text. The runtime gives the TLS writer up to one second to
flush that reply before delivering the error to the listener.

`HttpClient.Builder.executor()` captures a Java `Executor` for each built
client. `sendAsync()` submits the start of the exchange to that executor.
`send()` initiates the exchange from its caller. Both methods run the response
body handler through the executor. A queued start can be cancelled before
the transport sends the request. `HttpClient.executor()` returns the
configured executor with its Java object identity intact. On Java 21 and
later, a queued response handler keeps the client active during `shutdown()`.
[HttpClient executor comparison](../tests/fixtures/HttpClientExecutorProbe.java)
· [Executor shutdown comparison](../tests/fixtures/HttpExecutorShutdownProbe.java)

On Java 19 and later, `HttpClient.Builder.localAddress()` chooses the source
address for new HTTP and HTTPS connections, including proxy connections.
Each built client retains its configuration across requests and redirects.
Passing `null` restores automatic address selection for subsequently built
clients.
[Source address comparison](../tests/fixtures/HttpLocalAddressProbe.java)

New TCP connections use the positive values of
`jdk.httpclient.receiveBufferSize` and `jdk.httpclient.sendBufferSize`.
The Java 11 target applies only the receive setting. Values are hints to
the operating system, which can adjust them. Changing a property affects
new connections and leaves pooled sockets unchanged. On Linux,
`tools/low-load bash tests/compare-http-socket-buffers.sh` uses `ss` to
compare the client socket limits for HTTP, HTTPS, a forwarding proxy
and a CONNECT tunnel. It also checks explicit source binding on Java 21
and 25.

Both [InetAddress.isReachable overloads](../tests/fixtures/InetReachabilityProbe.java)
use the runtime's host reachability provider. When an interface is supplied,
the first address of the destination family is used as the source. A family
mismatch returns false without a probe. On Unix the provider tries ICMP,
falling back to the TCP echo port if it cannot open a raw socket. A refused
TCP connection counts as reachable. Firewall rules and host permissions
can affect the result. Run
`tools/low-load bash tests/compare-runtime.sh --inet-reachability`
with IPv4 and IPv6 enabled on the loopback interface.

[Custom SocketImpl instances](../tests/fixtures/CustomSocketProbe.java)
use separate client and listener factories. A WasmGC record retains the
implementation and the socket's lifecycle flags. The Java callbacks
implement binding, connecting, listening, accepting, stream access and
socket options. Run `tools/low-load bash tests/compare-runtime.sh --custom-sockets`
to compare all five releases. Java 17, 21 and 25 also exercise the
[protected ServerSocket constructor](../tests/fixtures/CustomServerProbe.java)
introduced in Java 12. The host OpenSSL adapter requires native TCP
transport. Java 8 and 11 expose [custom streams](../tests/fixtures/CustomSocketStreamProbe.java)
directly. Java 17, 21 and 25 cache wrappers that close the parent socket,
delegate availability and route single-byte operations through bulk I/O.
For custom accepts, the runtime initializes the peer address and descriptor
before calling the implementation and clears partial results on failure.
Java 21 and 25 [platform accepts](../tests/fixtures/SocketImplAcceptProbe.java)
replace the old connection, preserve its timeout and clear the stream cache.
Closing an old wrapper still closes the parent socket. Plain TCP reports
queued input bytes using FIONREAD. TLS samples OpenSSL's `SSL_pending`
after a read so `available()` only counts decrypted application bytes.
It does not initiate a handshake or wait on the network.

Run `tools/low-load bash tests/compare-runtime.sh --socket-factories`
to compare [default factory overloads and subclass fallbacks](../tests/fixtures/PlainSocketFactoryProbe.java).
Run `tools/low-load bash tests/compare-tls-records.sh --available` for
[TLS 1.2 and 1.3 partial reads](../tests/fixtures/SslSocketAvailableProbe.java)
with OpenJDK and javawc alternating between client and server. The client
cases cover an InetAddress peer and explicit local binding with either a
host name or an InetAddress.

[Application-defined datagram sockets](../tests/fixtures/DatagramImplProbe.java)
keep their DatagramSocketImpl instance in the WasmGC socket object. The
protected constructor defers creation until the first operation that needs
the implementation. A registered factory creates a new implementation
for each socket. Java 17, 21 and 25 targets request broadcast after the
optional bind. The comparison
`tools/low-load bash tests/compare-runtime.sh --datagram-impl` uses a
Java implementation that supplies its own local port and packet data.
Filtering queued packets after connect and full custom multicast behavior
remain incomplete.

The [deprecated Socket constructors](../tests/fixtures/LegacySocketProbe.java)
accept a hostname or an InetAddress. With `stream=false`, Java 8, 11, 17
and 21 targets use a connected UDP socket behind the stream accessors.
Each write sends a datagram. A read consumes one datagram and discards
any bytes beyond the supplied buffer. Java 25 rejects this mode with
`IllegalArgumentException`. Run
`tools/low-load bash tests/compare-runtime.sh --legacy-sockets` for
loopback comparisons.

[Explicit socket proxies](../tests/compare-socket-proxy.sh) support
`Proxy.NO_PROXY`, SOCKS and HTTP CONNECT. The socket connects to the relay
using the configured TCP options. The relay receives unresolved destination
names. SOCKS exposes the destination port, while HTTP CONNECT exposes the
relay endpoint. The loopback test compares the request target, socket
accessors and bidirectional traffic. A separate javawc check verifies that
data arriving alongside the CONNECT response remains available to the
input stream. OpenJDK 25 timed out reading this case on Linux.
Socket-level SOCKS authentication uses the guest username and an empty
password. Java Authenticator callbacks and HTTP proxy authentication are
pending for this constructor.

[TCP urgent data](../tests/fixtures/SocketUrgentProbe.java) uses the low
byte of the Java integer and the host socket's out-of-band send operation.
The receiver's `SO_OOBINLINE` setting determines whether the normal input
stream delivers that byte. TLS sockets reject urgent sends and both
accessors for the inline option. The Linux loopback comparison
`tools/low-load bash tests/compare-runtime.sh --urgent-data` also checks
exceptions before connect, after output shutdown and after close.

The [multicast interface comparison](../tests/fixtures/MulticastInterfaceProbe.java)
checks that `IP_MULTICAST_IF` accepts a `NetworkInterface` and shares its
selection with the legacy multicast accessors. On Java 11 the option is
restricted to MulticastSocket. The default typed value has index -1 and
an empty name, while `getNetworkInterface()` returns index 0 and name
`0.0.0.0` on Linux. On
Java 17, 21 and 25 it also applies to DatagramSocket and defaults to null.
The Java 11 typed loopback option follows the legacy disable flag.
The [send comparison](../tests/fixtures/MulticastSendProbe.java) exercises
the unsigned TTL byte and restoration after success and failure. Run both
with `tools/low-load bash tests/compare-runtime.sh --multicast-options`.
These tests use loopback UDP. They do not measure packet TTL on the wire.

[IPv6 address construction](../tests/fixtures/ScopedAddressProbe.java)
preserves the supplied interface, copies the input bytes and distinguishes
an omitted scope from an explicit `%0`. IPv4-mapped bytes stay IPv6 when
passed to `Inet6Address.getByAddress`. The
[literal comparison](../tests/fixtures/AddressLiteralProbe.java) exercises
decimal IPv4, POSIX octal and hexadecimal components, abbreviated forms,
IPv6 zones and invalid inputs on Java 25. Run
`tools/low-load bash tests/compare-runtime.sh --inet-address-factories`
on Linux with IPv6 enabled on `lo`.

[Endpoint and proxy comparisons](../tests/fixtures/NetworkEndpointValuesProbe.java)
cover resolved aliases, unresolved hostnames, IPv6 formatting, proxy overrides
and hash map lookups. Java 8, 11 and 17 use the default locale to lowercase
unresolved names for hashing. Java 21 and 25 use the root locale. With Turkish
as the default, older releases can produce different hashes for names that
compare equal. Unresolved names and bracketed IPv6 addresses use the newer
display format on Java 17, 21 and 25.

[`URL.of`](../tests/fixtures/UrlOfProbe.java) retains indexed archive resources
when converting a URI without a handler. Explicit handlers receive the escaped
URL text. The factory rejects relative URIs and attempts to override file and
jrt handlers, including through a leading `url:` prefix.

[`URL.openConnection(Proxy)`](../tests/compare-http-redirect-headers.sh)
supports direct HTTP connections and explicit HTTP proxies. A redirect keeps
the selected proxy. HTTP sends an absolute request target, while HTTPS
establishes a CONNECT tunnel before the TLS handshake. Application-defined
`URLStreamHandler` implementations receive the proxy overload. For HTTP forwarding,
a Basic challenge from the proxy invokes the authenticator with the proxy
host, port and `RequestorType.PROXY`. The proxy cache is separate from
origin credentials. Buffered POST requests can replay the body across a
407 followed by a 401.

For HTTPS, Basic authentication on CONNECT is disabled by default.
When `jdk.http.auth.tunneling.disabledSchemes` allows Basic, a 407 during
CONNECT can invoke the Java authenticator before TLS starts. The callback
receives the HTTP proxy endpoint and the original HTTPS URL. The runtime
reuses credentials for the same proxy and sends them on CONNECT only.
The comparison covers explicit connection, lazy GET and fixed-length
streaming POST. HTTP Digest proxy authentication remains unsupported.

[Explicit SOCKS5 proxies](../tests/compare-url-socks.sh) carry HTTP and HTTPS
over a TCP stream. The runtime sends numeric IPv4 and IPv6 addresses in
binary form and delegates hostname resolution to the proxy. The comparison
covers anonymous negotiation and username/password authentication through
the global Java `Authenticator`. Each new socket, including a redirect,
requests its own credentials. The callback receives protocol `SOCKS5`,
requestor type `SERVER` and a null URL and scheme. `usingProxy()` returns
false for this transport. If the proxy replies with a different version,
the runtime retries SOCKS4 on the same socket, using local IPv4 resolution.
The comparison checks the three SOCKS4 rejection codes, all eight SOCKS5
CONNECT failure codes, and authentication failures against OpenJDK.

SOCKS4 and the SOCKS5 fallback for a null password authentication use the
guest's `user.name`. Java 8 reads the current value. Later targets use the
launch value. This defaults to `javawc` and can be overridden with
`-Duser.name`. The runtime never reads the host account for this purpose.
A thrown authenticator exception aborts the handshake without sending the
default username.

`HttpURLConnection` reads `sun.net.http.allowRestrictedHeaders` when the
first HTTP connection is created. By default it ignores restricted writes,
including `Origin` and names beginning with `Sec-`, but accepts
`Connection: close`. A 307 redirect to a different port retains an explicit
`Referer` and removes authorization and both cookie headers.
`HttpClient` uses a separate policy for redirects and restricted headers.

Request builders honor the case-insensitive `jdk.httpclient.allowRestrictedHeaders`
property. The runtime captures this policy when header validation first
initializes it. HTTP/1.1 and HTTP/2 use explicit request headers and supply a
default `User-Agent` from the selected Java version. Cross-origin redirects
strip an explicitly supplied `Host`.
[Request header comparison](../tests/fixtures/HttpRequestHeaderPolicyProbe.java)

For Java 25, `jdk.includeInExceptions` controls URI details in HTTP request
and WebSocket validation errors and response headers in file download errors.
The default is `hostInfoExclSocket`. Either that category or `hostInfo` enables
these details. An empty value suppresses them. The first relevant error
captures the categories for the guest, including `userInfo` for file system
principal lookup failures. Recompile Java 25 applications to enable the new
HTTP request validation check. [Compare exception details](../tests/compare-http-exception-details.sh)
on Java 11, 17, 21 and 25.

`HttpClient.Builder.proxy()` accepts fixed and application-defined
`ProxySelector` instances, including `Builder.NO_PROXY`. Clients without a
builder override capture the current `ProxySelector.getDefault()` value.
The built-in selector evaluates Java networking properties and bypass patterns
at request time. HTTP proxies receive absolute-form requests. For HTTPS the client
negotiates HTTP/1.1 or HTTP/2 with the origin inside a CONNECT tunnel.
Redirects retain the selected route. Desktop proxy discovery remains in
progress.
[Proxy comparison](../tests/fixtures/HttpProxyProbe.java)
· [Default proxy comparison](../tests/fixtures/HttpDefaultProxyProbe.java)

`HttpClient.Builder.authenticator()` handles HTTP Basic challenges from the
origin in synchronous and asynchronous requests. The client scopes reused
credentials by origin and directory and applies the target release's rules
for character encoding and explicit `Authorization` headers. Basic proxy
authentication supports both HTTP forwarding and HTTPS CONNECT, with separate
origin and proxy credential caches and scheme policies.
[Basic authentication comparison](../tests/fixtures/HttpBasicAuthenticationProbe.java)
· [Proxy authentication comparison](../tests/fixtures/HttpProxyAuthenticationProbe.java)

`HttpClient.Builder.cookieHandler()` accepts application-defined handlers
and the standard `CookieManager`. Requests and responses, including redirect
hops, pass through the handler. The in-memory `CookieStore` retains
`HttpCookie` identity across lookups. It supports the standard acceptance
policies and application-supplied policies. Both synchronous and asynchronous
sends propagate handler failures. `getCookies()` returns an unmodifiable
live view of the membership. Domain and origin indexes preserve the
effective URI objects across lookups and prune stale entries on matching
reads. The parser checks numeric overflow, weekday and date consistency,
two-digit years and numeric GMT offsets. Legacy expiry dates share English
time zone names with `SimpleDateFormat`. The parser distinguishes explicit
standard and daylight names even when the date falls outside daylight saving
time. Coverage of regional names is partial and the new cases await comparison.

Run `tests/compare-http-cookies.sh` for the store and parser comparisons.
Add `--loopback` on Java 11 or later to check the actual Cookie headers
sent during a redirect and a subsequent asynchronous request.
[HTTP cookie handler comparison](../tests/fixtures/HttpCookieHandlerProbe.java)
· [Cookie manager comparison](../tests/fixtures/HttpCookieManagerProbe.java)

`URLConnection` subclasses can access the protected connection flags and
timestamp directly. Each connection takes its initial interaction setting from
`getDefaultAllowUserInteraction()`. Run
`bash tests/compare-runtime.sh --url-connection-state` to compare subclass
field access, settings after connection, and cache defaults with OpenJDK.

[`getRequestProperties()`](../tests/fixtures/UrlPropertiesProbe.java)
returns a read-only snapshot of application headers. A case-insensitive
`setRequestProperty` replaces the last matching value. Live HTTP connections
hide Authorization and Proxy-Authorization. The [loopback comparison](../tests/fixtures/UrlHeaderMapProbe.java)
checks repeated values on the wire, the null key for the status line in
`getHeaderFields()`, and access to request properties after an empty or
nonempty response on Java 21 and 25.

The first HTTP URL connection captures `http.agent` and `java.version`.
Its default wire header is `Java/<version>`, with the configured agent
and a space prepended when present. Explicit `User-Agent` values take
precedence. `HttpClient` keeps a separate `Java-http-client/<version>`
default. Run `bash tests/compare-runtime.sh --http-user-agent` to compare
both clients against a loopback server.

`HttpURLConnection` checks `http.strictPostRedirect` when handling a
redirect. Setting it to `true` preserves a buffered POST, its body and
custom headers across same-origin 301, 302 and 303 responses. Run
`bash tests/compare-runtime.sh --url-strict-post` to compare this behavior
and the 307 and 308 cases with OpenJDK.

`HttpURLConnection.setIfModifiedSince` accepts epoch milliseconds. A nonzero
value supplies the GMT request date unless the application sets the header
explicitly. Run `bash tests/compare-runtime.sh --url-conditional` to compare
the actual headers received by a local HTTP server.

`HttpURLConnection` captures the default cookie handler when the connection
opens. Buffered requests call it for each redirect hop. Fixed-length and
chunked streaming uploads call it before writing the body and after receiving
the response, with one response callback per streamed request.
[Buffered URL cookie comparison](../tests/fixtures/UrlCookieProbe.java)
· [Streaming URL cookie comparison](../tests/fixtures/UrlCookieStreamingProbe.java)

Request and response `HttpHeaders` support case-insensitive lookups and an
unmodifiable map of header names to lists of values. Repeated values keep
their original order. `allValues` and `firstValue` share the list and
string objects exposed through `map()` across different spellings of
the same field name. The map uses binary search over the sorted header
names and returns the cached value list. Empty headers share `Map.of()`.
Run `tools/low-load bash tests/compare-http-header-views.sh` to check
object identity, ordering and immutability. Add `--loopback` to compare
repeated response fields through `send`, `sendAsync` and `ResponseInfo`.

`HttpHeaders.of` trims and copies the supplied data
and invokes its filter in the Java store. `firstValueAsLong` uses Java
numeric parsing and returns an `OptionalLong` that supports `stream()`.
[Java HttpHeaders](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpHeaders.html)

Run `bash tests/compare-runtime.sh --http-api` to compare HTTP metadata.
On Java 8, the [availability probe](../tests/fixtures/HttpApiAvailabilityProbe.java)
checks that `HttpURLConnection` is available and newer HTTP types are absent.
On Java 11, 17, 21, and 25, the [reflection probe](../tests/fixtures/HttpApiProbe.java)
compares the modifiers, superclasses, and direct interfaces of 22 public
types in `java.net.http`. It checks each declared public method's modifiers,
erased parameter and return types, and declared exceptions in order.
The probe also compares public fields, public or protected constructors,
generic superclasses and interfaces, type variable bounds, and generic
parameter and return types. Reflection and virtual class files share
[HTTP signature metadata](../src/runtime_data/http-signatures.tsv). Each
release exposes signatures only for the types and members it supports.
It reads `WebSocket.NORMAL_CLOSURE` and constructs a handshake exception
through reflection, exercises both return types of `WebSocketHandshakeException.initCause`,
and checks the exception raised when the cause is set twice.

Run `bash tests/compare-http-client-views.sh` to compare the client and
builder class names, modifiers, default settings and values retained by
clients when the builder is reused. The probe checks Optional identity
for timeouts, cookie handlers, authenticators, executors and proxies.

Run `bash tests/compare-http-response-views.sh` to compare the response
and response information classes, header identity, and repeated access
to previous responses along an HTTP 307, 302 and 200 sequence. The store
shares the empty Optional across application and runtime images. This
cleartext test checks the absence of an SSL session.

Run `bash tests/compare-http-sent-request.sh` against the loopback server
to compare the request returned by `HttpResponse.request()` after a
synchronous GET, asynchronous POST and resubmission of the sent request.

Run `bash tests/compare-http-request-views.sh` to compare the concrete
builder and request classes, repeated access to headers and optional
values, and the independence of earlier snapshots after builder changes.

`HttpRequest.Builder` checks the HTTP or HTTPS scheme and the URI host.
Transport constraints such as the destination port range apply separately
when sending. Run `bash tests/compare-http-builder-validation.sh` to
compare accepted and rejected URIs, builder state after a failed update,
and request and connection timeouts.

On Java 18 and later, `HttpRequest.Builder.HEAD()` clears any previous
request body on the standard builder. An application-defined builder
inherits a default method that calls its `method("HEAD", BodyPublishers.noBody())`.
The [builder comparison](../tests/fixtures/HttpHeadProbe.java) exercises both
paths. The [wire comparison](../tests/fixtures/HttpMethodWireProbe.java) checks
that a HEAD response preserves the content length header while returning
an empty body through both `send` and `sendAsync`.

HTTP request methods are case-sensitive. The builder rejects `CONNECT`.
For a custom `HttpRequest`, the client validates the other properties before
rejecting that method. Both paths preserve Java's diagnostics for invalid
method names. Run `bash tests/compare-runtime.sh --http-method` to compare
validation and `--http-method-wire` to check synchronous and asynchronous
HTTP/1.1 requests on loopback. For case variants such as `connect`, javawc
omits the zero content length on empty requests. With a nonempty body javawc
keeps HTTP framing so the receiver can identify the end of the request.
The tested OpenJDK versions omitted the length even for a fixed-size body.

`HttpRequest.equals()` and `hashCode()` use the method, URI, and headers.
`URI` uses Java's case and percent-escape rules for equality and hashing.
On Java 25, `HttpResponse.connectionLabel()` identifies the transport connection
for each response, including responses saved in redirect history.
[Java HttpRequest](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpRequest.html)
· [Java HttpResponse](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.html)

Each Java `HttpClient` shares its idle HTTP/1.1 connections between
synchronous and asynchronous requests. Direct connections are keyed by
authority. On Java 17, 21 and 25, plain HTTP requests to different origins
can share a forward proxy connection. The Java 11 profile opens a new
connection for each forwarded HTTP request. An HTTPS tunnel is specific
to both origin and proxy.
For HTTPS the client also checks the TLS configuration and retains the
negotiated session. If ALPN selects HTTP/1.1 after an HTTP/2 offer, later
requests can reuse that connection. Run
`bash tests/compare-runtime.sh --http-route-pool` to compare direct TLS,
forward proxy and CONNECT routing against OpenJDK.

A response must reach the end of its HTTP message before another
request can use the connection. Closing a partial body drops its connection.
The pool also handles servers that decline an `h2c` upgrade.
Set `jdk.httpclient.connectionPoolSize` to limit idle connections per client
and `jdk.httpclient.keepalive.timeout` to set the idle lifetime in seconds
before the first exchange. Run `bash tests/compare-runtime.sh --http-keep-alive`
to compare socket reuse, eviction and expiry with OpenJDK.

For cleartext `http:` requests that prefer HTTP/2, the runtime sends the
first request with an `h2c` upgrade. On acceptance, HTTP/2 stream 1 receives
the response to that request. A server that declines the upgrade can respond
with HTTP/1.1. Each client can reuse an upgraded connection to the same origin
for concurrent requests. Each response stream has its own flow-control window,
so a caller can leave one body unread while consuming another. The runtime
reports the negotiated protocol in `HttpResponse.version()`.

For Java 21 and later, HTTP/2 connections over h2c and TLS use
`jdk.httpclient.keepalive.timeout.h2` in seconds. A missing, invalid or
negative value falls back to `jdk.httpclient.keepalive.timeout` (default
30 seconds). Zero disables idle reuse. The timer starts after the last
active exchange and stops when the connection is reused.
Run `tools/low-load bash tests/compare-http2-idle.sh` to compare connection
and stream IDs with OpenJDK across both transports.

Archive clients use `jdk.httpclient.windowsize` (16 MiB per stream),
`jdk.httpclient.connectionWindowSize` (32 MiB per connection) and
`jdk.httpclient.maxframesize` (16 KiB per frame) for h2c and TLS.
The connection window must cover the stream window and at least 65,535
bytes. For smaller values javawc follows the fallback observed on OpenJDK
17 and 25. Some builds of 11 and 21 differ when both windows are small.
The HPACK decoder advertises `jdk.httpclient.hpack.maxheadertablesize`
(default 16 KiB). The h2c upgrade header and the binary SETTINGS frame
use the same receive limits. Run `tools/low-load bash tests/compare-http2-receive-settings.sh`
to compare the settings, connection credit, HPACK table updates and body data.

`jdk.httpclient.enablepush` accepts 0 or 1. By default the three-argument
`sendAsync` enables push when the caller supplies a non-null handler.
`jdk.httpclient.maxstreams` limits concurrent server-initiated streams,
defaulting to 100 with push enabled and 0 otherwise. The Java 21 target
follows OpenJDK 21.0.2, which enables push by default and uses 100 streams
when the configured limit is absent or below 1. Later updates may differ.
The native client pools connections by the negotiated route and advertised
push policy. Each accepted promise goes to the initiating
request's handler on its Wasmtime store. Calling the acceptor returns an
independent `CompletableFuture` for the pushed response. The pushed body
handler uses the executor configured on the initiating client. Calling the
same acceptor twice throws `IllegalStateException`. A handler can decline
a promise by returning without calling the acceptor. `PushPromiseHandler.of`
checks the scheme, host and effective port and stores accepted futures in the
supplied concurrent map.

For registered HTTP results, requests and selected header collections,
the runtime checks the object's class mirror before calling a local method.
This avoids compiling a separate Wasm module for each accessor when the
current image already contains the implementation. A subclass defined in
another image still uses cross-image dispatch. Run
`bash tests/compare-runtime.sh --http-cross-image-override` to check
request and response overrides defined from class resources. Recompile
existing archives to use the optimized local calls.

Run `bash tests/compare-runtime.sh --http2-push` to compare accepted and
declined promises over h2c with OpenJDK. A second request uses a different
handler on stream 3 of the same connection. The `--http-push` probe exercises
the map handler and HTTP/1.1 redirects. The native TLS transport retains the
parent connection label and TLS session for accepted pushes. A streaming
response can receive further promises while its input stream is unread or
its publisher has no subscriber. The transport watches the HTTP/2 promise
stream independently and wakes the owning Wasmtime store to run the handler.
Run `bash tests/compare-runtime.sh --http2-late-push` to compare both cases.

Run `bash tests/compare-runtime.sh --http2-tls-push` to repeat the push and
streaming comparisons over TLS. The loopback peer negotiates HTTP/2 with
ALPN. The test uses `openssl` and `keytool` to generate a temporary certificate
and trust store, then checks that both clients reject the same certificate
when it is untrusted. It leaves system trust settings unchanged.

For outgoing WASI HTTP 0.2 requests, the host prefers HTTP/2 via ALPN for
HTTPS, including after a proxy CONNECT. Direct HTTP requests offer an
`h2c` upgrade. An HTTP/1.1 response is returned without replaying the
request. Direct HTTP/2 connections are reused within the same host state.
Plain HTTP through a forward proxy stays on HTTP/1.1. The standard component
interface exposes neither a protocol version selector nor Java push callbacks.

The host selects the request target after protocol negotiation. For an
`OPTIONS` URI with no path or query, HTTP/2 uses `*` and HTTP/1.1 uses `/`.
An explicit slash stays a slash. A query on a pathless HTTP/2 `OPTIONS`
request results in a local protocol error. OpenJDK sends the query after
`*`, which the loopback server rejects. The two errors can have different
messages and the local rejection never reaches the server.

Run `bash tests/compare-runtime.sh --http2-target` with Node.js, OpenSSL,
and a JDK to compare [the same Java client](../tests/fixtures/Http2TargetProbe.java)
against [HTTP/2 and HTTP/1.1 TLS endpoints](../tests/fixtures/http2_target.mjs).
The Java 11 test omits user information because OpenJDK 11.0.30 sends it in
`:authority` and the HTTP/2 peer rejects that value. JavaWC excludes user
information on every supported HttpClient release.

[Cleartext HTTP/2 upgrade](https://www.rfc-editor.org/rfc/rfc7540.html#section-3.2)
· [Java HttpClient.Builder](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpClient.Builder.html#version(java.net.http.HttpClient.Version))

Custom `BodyHandler` implementations can select a `BodySubscriber` from the
final status, headers, and HTTP version in `ResponseInfo`. Subscribers receive
read-only buffers according to their demand. Their `getBody()` stage can
complete before the transfer finishes. The binary runtime also implements
`BodyHandlers.fromSubscriber()`, `BodyHandlers.replacing()`, and the
corresponding `BodySubscribers` adapters.
[Java BodySubscriber](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodySubscriber.html)

The default string and line handlers resolve response charset aliases using
the target Java release. For example, `cp819` selects ISO-8859-1. Unsupported
names fall back to UTF-8. The HTTP client and Servlet container parse
`Content-Type` parameters separately because their delimiter rules differ.
Run `bash tests/compare-runtime.sh --http-content-type` to compare the
decoded UTF-16 units against OpenJDK using a local HTTP server.
Buffered responses use the Java string decoder, including its rules for
replacing malformed UTF-8 and UTF-16 sequences. The probe sets
`file.encoding=ISO-8859-1` to check that missing or unknown HTTP charset
names still select UTF-8. It also covers UTF-8 BOM retention and CESU-8.

`BodyPublishers.ofString(String, Charset)` encodes the request with an explicit
charset. `BodyHandlers.ofString(Charset)` uses the supplied charset for the
response. Custom handlers can use `BodySubscribers.ofString(Charset)` or
`BodySubscribers.ofByteArray()` to collect the body from the remaining bytes
of each `ByteBuffer`. They retain buffers until `onComplete`, so changes
to contents and positions between delivery and completion are visible.
Run `bash tests/compare-http-future-views.sh` to compare
`CompletableFuture.copy()`, `newIncompleteFuture()`, forced result changes
and queued cancellation. HTTP futures and their derived stages reject
`obtrudeValue` and `obtrudeException`. This test covers cancellation before
dispatch with `cancel(false)`. Run `bash tests/compare-http-future-cancel.sh`
to compare both values of the interrupt flag before executor admission.
The probe checks the original future, copies and dependent stages, including
the requests observed by a loopback server. The supplied executor stores
tasks in a `Runnable[]` with an `ArrayDeque` for overflow.

[The HTTP callback comparison](../tests/compare-http-callback-failure.sh)
checks the exception type, message and cause chain when `CookieHandler`
or an authenticator fails during a synchronous or asynchronous exchange.

[The handler failure comparison](../tests/compare-http-handler-failure.sh)
checks how `send` wraps exceptions and how `sendAsync` preserves the cause.
It covers twelve exceptions raised by response handlers and an untrusted
TLS endpoint with both standard and custom handlers. For TLS failures the
test compares the exception type and direct cause. Native diagnostic text
and deeper certificate validation causes may differ.

Run `bash tests/compare-http-interrupt.sh` for synchronous `HttpClient.send`
over HTTP/1.1. The probe interrupts the caller before sending and while
waiting for a response body. It checks validation order, interruption
status and whether the peer sees a disconnect. In this test Java 11 leaves
the connection open and Java 17, 21 and 25 close it.

Run `bash tests/compare-http-inflight-cancel.sh` for a separate HTTP/1.1
comparison with the default executor, a direct executor and an executor
that holds completion callbacks until explicitly released. The server
holds the final response byte while the client cancels the original future
or a copy. The probe compares completion state, exception chains and whether
the server observes a disconnect with both standard and custom body handlers.

Run `bash tests/compare-http2-cancel.sh --interrupt` for synchronous
interruption on HTTP/2 connections over cleartext and TLS. After an h2c
upgrade the client records the session before waiting for the first response
headers. Interrupting that wait can reset the stream while keeping the
session available to subsequent requests. The probe also checks delivery
on another active stream.

Run `bash tests/compare-http2-cancel.sh` for cancellation on established
HTTP/2 connections over both cleartext and TLS, before response headers and
during body delivery. The TLS probe negotiates HTTP/2 with a local server
using a temporary certificate.
The probe checks future state, exception chains, the stream reset code and
reuse of the same connection. Java 11 leaves the stream open. Java 17, 21
and 25 send `RST_STREAM` with code 8 for `cancel(true)` in these cases.
The multiplexed cases cancel either of two concurrent streams, verify the
other response byte for byte and start a third request on the same connection.
One OpenJDK 25 TLS run produced a different exception before headers in a
single-stream case. Repeated comparisons matched, but the result can vary
with timing.

Run `bash tests/compare-http-mapped-buffers.sh` to exercise read-only
mapped slices passed to body subscribers and HTTP request publishers
after closing the channel that created the mapping. The upload path reads
each mapped range into a Rust-owned chunk without an intermediate Java
array. Existing modules can still import the earlier byte-array operation.
Run `bash tests/compare-http-body-ownership.sh` to check manual callbacks,
a buffered HTTP POST and an asynchronous request over loopback.
[Java BodyPublishers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpRequest.BodyPublishers.html)
· [Java BodySubscribers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodySubscribers.html)

`BodyHandlers.ofByteArrayConsumer()` and `BodySubscribers.ofByteArrayConsumer()`
deliver a separate byte array for each received buffer and an empty optional
at EOF. `HttpRequest.newBuilder(request, filter)` copies request properties
and the original body publisher, while selecting individual header values.
`Builder.headers(String...)` adds successive name and value pairs.
`expectContinue(true)` and request copies preserve the `Expect` flag.
The transport defers body publication while waiting for `100 Continue`.
Java 24 and newer targets send the body when the five-second fallback
expires. Earlier targets wait for the acknowledgment or the request timeout.
A final response received while waiting leaves the body unopened.
For HTTP/1.1 requests without an upgrade, an unsolicited `101 Switching
Protocols` raises `ProtocolException` before the body handler runs. If
`101` arrives while the client is still waiting for `100 Continue`, the
client instead exposes it as the response to the expectation. This applies
to zero-length POSTs too. The next request uses a fresh connection.
For an h2c upgrade, an early `101` raises `IOException` before the client
sends the body or HTTP/2 connection preface. After `100 Continue`, the client
can finish the upload and adopt stream 1 on a successful h2c upgrade.
For ordinary HTTP/1.1, after `100 Continue` the next head is selected
even if it is `103 Early Hints`. The [interim response comparison](../tests/compare-http-interim.sh)
checks synchronous and asynchronous requests against a loopback peer.
Expect-enabled TLS HTTP/2 uses a dedicated connection.
[HTTP request and byte consumer comparison](../tests/fixtures/HttpRequestCopyAndConsumerProbe.java)
· [HTTP Expect comparison](../tests/fixtures/HttpExpectContinueProbe.java)
· [JDK 24 release notes](https://www.oracle.com/java/technologies/javase/24all-relnotes.html)

`BodySubscribers.mapping` passes Flow callbacks to the downstream subscriber
and maps its completion stage on the Java application's WasmGC store.
Java 25's `BodyHandlers.limiting` and `BodySubscribers.limiting` count each
buffer's remaining bytes and cancel the upstream subscription with an
`IOException` when the body exceeds the limit.
[Java BodySubscribers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodySubscribers.html)
· [HTTP body decorator comparison](../tests/fixtures/HttpBodyDecoratorsProbe.java)

`BodyHandlers.buffering` and `BodySubscribers.buffering` deliver full batches
at the requested size and deliver a shorter final batch when there is demand.
The adapter slices incoming buffers and propagates cancellation upstream.
`ofInputStream` and `ofPublisher` can be wrapped by `buffering` and
`limiting`. The corresponding `BodySubscribers` expose the live body through
Flow, so the application can consume a prefix while the tail is in transit.
[HTTP buffering API](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodySubscribers.html#buffering(java.net.http.HttpResponse.BodySubscriber,int))
· [HTTP buffering comparison](../tests/fixtures/HttpBodyBufferingProbe.java)
· [Live publisher comparison](../tests/fixtures/HttpLivePublisherProbe.java)
· [Live input stream comparison](../tests/fixtures/HttpLiveInputStreamProbe.java)

`BodyHandlers.ofInputStream()` returns the response once the final headers
arrive. The Java stream reads from the live WASI HTTP body and supports single
byte and bulk reads, skipping, and `transferTo(OutputStream)`. The stream
releases the transport at EOF or on close. Orderly client shutdown waits for
the live body. `shutdownNow()` closes outstanding streams and aborts pending
transfers. The request timeout applies through the response headers.
String, byte array, and discarding handlers also continue consuming the body
after the request timer ends. Subsequent body reads use the WASI HTTP
transport's read timeout.
[Java BodyHandlers.ofInputStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodyHandlers.html#ofInputStream())

`BodyHandlers.ofPublisher()` also returns after the final response headers.
The response owns a `Flow.Publisher<List<ByteBuffer>>` that accepts one
subscriber. It delivers bytes in order according to `Subscription.request(n)`.
Each batch is an unmodifiable list containing a read-only buffer of up to
16 KiB. Cancellation closes the live body, and EOF and transport errors are
reported through the subscriber on its owning WasmGC store. The client tracks
the response until its transport finishes or is cancelled.
[Java BodyHandlers.ofPublisher](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodyHandlers.html#ofPublisher())

`BodyHandlers.ofLines()` and `BodySubscribers.ofLines(Charset)` expose a lazy
stream of lines. The decoder retains partial characters and line separators
across received buffers. The handler uses the response charset or UTF-8.
Closing the stream cancels an unfinished response.
[Line body comparison](../tests/fixtures/HttpLineBodyProbe.java)

The `BodyHandlers.fromLineSubscriber` and `BodySubscribers.fromLineSubscriber`
overloads send decoded lines to a Flow subscriber according to its demand.
Custom separators can span buffers. If EOF arrives while a line awaits demand,
javawc retains the final unterminated line for delivery on a later request.
[Line subscriber comparison](../tests/fixtures/HttpLineSubscriberProbe.java)

Run `bash tests/compare-http-publisher-factories.sh` to compare the runtime
classes, content lengths and Flow callbacks for byte arrays, strings
and empty bodies. The probe also checks invalid offsets and lengths,
null arguments and the explicit length passed to `fromPublisher`.

Request body publishers use `jdk.httpclient.bufsize` (default 16 KiB).
The runtime caches the value when a client or byte/string publisher is
created, or when a streaming publisher first needs a buffer. Malformed
and nonpositive values fall back to the default to ensure forward progress.
A short final file or stream buffer keeps its capacity and exposes only
the bytes read through its limit.
[Buffer comparison](../tests/compare-http-publisher-buffers.sh)

`BodyPublishers.ofByteArray` snapshots the selected range for each Flow
subscription before calling `onSubscribe`. Changes to the original array
affect later subscriptions. Both byte-array and string publishers deliver
independent buffers up to the configured size in response to demand. Additional
requests from `onNext` extend the current delivery without nesting callbacks.
Run `bash tests/compare-runtime.sh --http-byte-publisher` to compare subscription
behavior and `bash tests/compare-runtime.sh --http-byte-upload` to compare
synchronous and asynchronous POST and PATCH bodies with a loopback HTTP server.
The string publisher borrows the WasmGC UTF-16 input while encoding, then
creates a guest byte array for replay. It uses UTF-8 by default even with
`-Dfile.encoding=ISO-8859-1`. The comparison checks the wire length and
echoed bytes for empty strings, split character boundaries, unpaired
surrogates, explicit ISO-8859-1 and UTF-16, and repeated sends.

`BodyPublishers.ofInputStream(Supplier)` streams an unknown-length request body
in HTTP/1.1 chunks. The supplier runs in the Java application's WasmGC store
when the transport first requests bytes. The store reads one bounded chunk at
a time and closes the stream when the upload ends or is cancelled. Each
redirect that resends a body calls the supplier again. Synchronous waits and
completion-stage processing also service outstanding asynchronous uploads.
[Java BodyPublishers.ofInputStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpRequest.BodyPublishers.html#ofInputStream(java.util.function.Supplier))

`BodyPublishers.concat()` is available for Java 16 and later. It subscribes
to component publishers in order and carries outstanding demand across
components. Direct subscribers can use it, and redirects replay the body
in the original order.
[Body publisher comparison](../tests/fixtures/HttpConcatPublisherProbe.java)

`BodyPublishers.ofFile(Path)` streams a file on a WASI preopen in chunks up
to the configured size. The file is reopened for each subscription, including when a
redirect resends the body. The publisher supports direct Flow subscriptions
and closes the input on completion, cancellation, or failure. Java 11 reads
the current file length when asked. Java 17 and later retain the length from
publisher creation.
[Java BodyPublishers.ofFile](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpRequest.BodyPublishers.html#ofFile(java.nio.file.Path))
· [OpenJDK file publisher](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/java.net.http/share/classes/jdk/internal/net/http/RequestPublishers.java#L206-L285)

`BodyPublishers.ofByteArrays(Iterable<byte[]>)` obtains a new iterator for
each subscription, including redirect replays. It sends buffers up to
the configured size through the existing Flow upload path. Java 11 computes and caches
the body length. Java 17 and later stream with an unknown length.
[Java BodyPublishers.ofByteArrays](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpRequest.BodyPublishers.html#ofByteArrays(java.lang.Iterable))
· [Iterable upload comparison](../tests/fixtures/HttpIterablePublisherProbe.java)

`BodyHandlers.ofFile(Path)` and `BodySubscribers.ofFile(Path)` write response
buffers to a file on a WASI preopen and return the supplied `Path` after
closing the file. Both overloads open the destination at subscription time.
The default options are `CREATE` and `WRITE`, which preserve any existing
bytes beyond the downloaded body. Use `WRITE` with `TRUNCATE_EXISTING` to
replace the contents, `APPEND` to add to them, or `CREATE_NEW` with `WRITE`
to reject an existing file. Transfer failures can leave bytes already
written on disk.
[Java BodyHandlers.ofFile](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodyHandlers.html#ofFile(java.nio.file.Path))
· [Java BodySubscribers.ofFile](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodySubscribers.html#ofFile(java.nio.file.Path))

`BodyHandlers.ofFileDownload` checks that the destination directory is
writable on a WASI preopen. It takes the basename from the first
`Content-Disposition: attachment` header's `filename` parameter, accepts
token and quoted values, and streams the response into that file with the
supplied open options. Malformed or prohibited filenames fail with a Java
I/O exception. Custom filesystem providers are in progress.
[Java BodyHandlers.ofFileDownload](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodyHandlers.html#ofFileDownload(java.nio.file.Path,java.nio.file.OpenOption...))

Binary requests also accept custom `HttpRequest.BodyPublisher` implementations
and both overloads of `BodyPublishers.fromPublisher(Flow.Publisher)`. The
transport requests one `ByteBuffer` at a time and sends its remaining bytes.
Unknown lengths use chunked HTTP/1.1. For fixed lengths, the transport reports
short or oversized bodies and holds the final buffer until `onComplete` so it
can detect excess data. Deferred publisher callbacks can run through the
binary runtime's completion stages while either `send` or `sendAsync` waits.
Application errors reach the Java response future, and an interrupted transfer
cancels its subscription, including one that arrives after cancellation.
Direct subscribers to `BodyPublishers.ofInputStream()` can control demand and
cancel through Flow. The publisher observes the selected Java version's input
stream read-ahead and I/O failure behavior.
[Java BodyPublisher](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpRequest.BodyPublisher.html)

Premature HTTP/1.1 EOF reports the Java I/O exception chain through buffered,
streaming, and Flow handlers. Fixed-length failures include the declared and
received byte counts. Chunked failures distinguish reading a length from
reading data or its closing delimiter. Malformed chunk sizes and delimiters
report the corresponding Java exceptions where the transport exposes them.
Java 11 and 17 reject response trailers. JavaWC enforces HTTP/1.1 framing
when later JDKs tolerate malformed delimiters or trailers.
[HTTP body EOF comparison](../tests/fixtures/HttpBodyEofProbe.java)
· [HTTP chunk framing comparison](../tests/fixtures/HttpChunkControlProbe.java)

Use `--dir HOST[::GUEST]` with `javawc-cli run` to grant an application access
to a host directory under a guest path.

## JSON Processing and XML in binary archives

`jakarta.json.Json.createReader` accepts a UTF-8 `InputStream` or a
`Reader`, including `StringReader`. The runtime uses sonic-rs for object,
array, and scalar parsing and preserves the original digits of JSON
numbers. `Json.createWriter(OutputStream)` serializes those values through
sonic-rs. Object and array builders accept primitive values, JSON values
and nested builders. They can start from an existing JSON object or array,
merge other builders, and insert, replace, or remove values. A call to
`build()` transfers the contents to an immutable result and clears the
builder for reuse. The runtime also provides the standard `JsonValue`
constants, `BigInteger` and `BigDecimal` factories and builder overloads, and
`JsonNumber` conversions including exact integer conversion. The numeric paths
preserve arbitrary-precision integer digits and decimal scale.
`Json.createValue(Number)` preserves the original Java number for
`numberValue()` and defers conversion of custom number implementations.
Arrays and objects retain those same values across nesting, copying, and
builder edits. Values removed or replaced by a builder cease to be referenced
by its next result. Some provider override paths remain in progress.
The runtime implements `JsonStructure.getValue`, `JsonString.getChars` and
both `JsonArray.getValuesAs` overloads. The class overload returns a read-only
snapshot. The function overload produces a mutable list. Run
`bash tests/compare-json-values.sh` to compare with Parsson 1.1.7 and
GlassFish javax.json 1.1.4 (`JAVAWC_JAVAX_JSON` overrides its jar path).
Add `--collectors` to compare all five `JsonCollectors` factories, including
custom downstream collectors, duplicate keys and classifiers that return null.
References to `javax.json` resolve to
`jakarta.json` by default. With this mapping enabled, JSON-P also accepts
`javax.json.provider` and `javax.json.JsonConfig.keyStrategy` as fallbacks
for the corresponding `jakarta.json` settings. When both are present, the
Jakarta setting wins. Use `--no-javax-to-jakarta` to keep legacy names.
[Jakarta JSON Processing](https://jakarta.ee/specifications/jsonp/2.1/)
· [sonic-rs](https://docs.rs/sonic-rs/0.5.12/sonic_rs/)
· [JSON number comparison](../tests/fixtures/JsonNumberPrecisionProbe.java)
· [Retained JSON number comparison](../tests/fixtures/JsonRetainedNumberProbe.java)

`JsonPointer` looks up and updates nested JSON values with RFC 6901 escaping.
Pointer reads and edits preserve original custom numbers and the identity of
unchanged nested values.
`JsonMergePatch` applies RFC 7396 patches and computes object differences while
preserving retained custom numbers in the affected tree.
`JsonPatch` supports the six RFC 6902 operations, ordered patch builders, and
diff generation. Patch operations preserve retained custom numbers and nested
references through structural edits. Generated diffs preserve target value
objects for additions and replacements. All three APIs preserve their inputs
and return immutable results.
[JSON Pointer comparison](../tests/fixtures/JsonPointerProbe.java)
· [Retained JSON Pointer comparison](../tests/fixtures/JsonRetainedPointerProbe.java)
· [JSON Merge Patch comparison](../tests/fixtures/JsonMergePatchProbe.java)
· [Retained JSON Merge Patch comparison](../tests/fixtures/JsonRetainedMergeProbe.java)
· [JSON Patch comparison](../tests/fixtures/JsonPatchProbe.java)
· [Retained JSON Patch comparison](../tests/fixtures/JsonRetainedPatchProbe.java)
· [Retained JSON Patch diff comparison](../tests/fixtures/JsonRetainedPatchDiffProbe.java)

`Json.createGenerator` writes JSON incrementally to a supplied `Writer` or a
UTF-8 `OutputStream`. It supports fluent object and array writes, explicit
flushing, and the JSON-P generation exceptions.
[JSON generator comparison](../tests/fixtures/JsonGeneratorProbe.java)

`Json.createParser` iterates over events from a `Reader` or `InputStream`.
Stream input detects UTF-8, UTF-16, and UTF-32. The parser tracks token
locations, preserves numeric precision, and supports skipping nested
objects and arrays. It also reads a subtree at the current event and
exposes lazy Java streams over arrays, object entries, and value sequences.
Parser and generator factories accept an explicit charset and return
immutable effective configuration maps. The generator factory supports
incremental pretty printing. Reader and writer factories support charset
selection, duplicate-key strategies, and single-use document I/O.
Model parsers over built-in JSON arrays and objects traverse retained custom
numbers lazily and preserve the selected model's numeric values through getters.
Archives can register a JSON-P provider through `ServiceLoader`.

`javax.xml.parsers.DocumentBuilderFactory.newInstance()` creates a
DOM parser that builds a mutable tree from fastxml events.
Each builder retains the factory's namespace, validation, whitespace, comment
and CDATA options at creation. The options apply to byte streams and character readers.
Coalescing converts CDATA to text and merges adjacent text, including
text separated by a discarded comment. The factory also accepts the SAX
namespaces feature and the Apache include-comments and create-cdata-nodes
features. Unsupported feature names raise `ParserConfigurationException`.
DTD element-only declarations identify ignorable whitespace. Retained nodes
report `isElementContentWhitespace()` and contribute no text to a parent’s
`getTextContent()`. The factory stores the legacy JAXP `schemaLanguage`
attribute. Full DTD validation and schema selection by this attribute remain
open. Use `setSchema` for the local XSD validation path.
[Builder options comparison](../tests/compare-dom-builder-options.sh)

[DocumentBuilder schema comparison](../tests/fixtures/DomSchemaProbe.java)
covers factory and builder schema identity, including factory changes and
builder reset. The builder validates a serialization of the resolved DOM
root against the local compiled schema. It delivers validation errors
to an installed handler until that handler throws or the report is exhausted.
Named element and attribute types expose their XML Schema namespace.
The runtime fills missing default and fixed attributes, marks them as
unspecified, registers explicit `xs:ID` attributes and supplies text for
empty elements with a declared default.

The [schema location comparison](../tests/fixtures/DomSchemaLocationProbe.java)
checks public IDs, system IDs and start-tag line and column numbers for
missing required attributes. Each missing attribute produces one callback
per element in DocumentBuilder, Validator and ValidatorHandler, including
the Java 11 profile. This intentionally avoids the duplicate callback in
[OpenJDK 11](ISSUES_OpenJDK.md#xsd-required-attribute).
DocumentBuilder maps the validation copy's
element positions back to the parsed input, including when comments were
discarded. The [end-tag comparison](../tests/fixtures/DomSchemaEndProbe.java)
checks UTF-16 columns across supplementary characters, CDATA and CRLF.
DocumentBuilder and Validator use the StAX position tracker for UTF-8
input and decoded character streams. Invalid integer and enumeration values
produce separate value and element diagnostics at the end tag. A missing
required child is reported when its parent closes. The validator uses
the parent path depth to distinguish nested elements with identical names.

The [encoding comparison](../tests/fixtures/DomSchemaEncodingProbe.java)
covers UTF-8, UTF-16, UTF-16BE, UTF-16LE and ISO-8859-1 byte streams,
including recursive element declarations and missing children.
DocumentBuilder and Validator decode these inputs before schema validation.
The [Java charset comparison](../tests/fixtures/XmlCharsetMappingProbe.java)
also checks DOM text and attributes, SAX text, and schema enumerations
using byte and character sources. DOM, XSD and XML catalog input use the
Java charset mapping before parsing. Already decoded input keeps the
declaration without applying its encoding a second time.
For an ASCII-compatible declaration that selects ISO-8859-1, the DOM reports
UTF-8 as the initial input encoding and ISO-8859-1 as the declared encoding.
Entity expansion can still affect diagnostic locations.

The [schema type comparison](../tests/fixtures/DomSchemaTypesProbe.java)
checks anonymous element and attribute types, namespace resolution for
`xsi:type`, inherited defaults, IDs derived by restriction and
`TypeInfo.isDerivedFrom` for restriction and extension. Removing a defaulted
XSD attribute leaves it absent in the tested OpenJDK builders. The [list and union comparison](../tests/fixtures/DomSchemaListProbe.java)
checks list derivation through the item type and its bases. A union exposes
the first matching member type in declaration order. The runtime uses
fastxml primitive and facet checks to select that member. Element text,
explicit attributes and defaults follow XML whitespace preservation,
replacement or collapse rules. ID lookup uses the normalized attribute value.

The [schema content comparison](../tests/fixtures/DomSchemaContentProbe.java)
checks nested union members and whitespace across text, CDATA, comments
and processing instructions. A union produces its normalized text at the
end of the element. With `xs:token`, the next nonempty run receives any
pending space and CDATA sections retain their node boundaries.

The [dynamic type comparison](../tests/fixtures/DomSchemaOverrideProbe.java)
covers namespace aliases for `xsi:type`, unknown or unrelated types, required
attributes, numeric ranges and the element's `block` restrictions.
The validator uses a separate XML serialization with a canonical schema-instance
prefix. This preserves the original DOM. The [prefix collision comparison](../tests/fixtures/DomSchemaPrefixProbe.java)
checks an application namespace bound to `xsi`. The validation copy assigns
it an unused prefix and rewrites element and attribute names and the type
QName. [QName values](../tests/fixtures/DomSchemaQNameProbe.java) in typed
attributes, elements and lists retain their spelling for pattern checks.
Prefix bindings are checked against the original DOM. [QName enumerations](../tests/fixtures/DomQNameEnumerationProbe.java)
compare the namespace URI and local name in the declaration and instance
scopes. The DOM and Validator comparisons cover prefix aliases, rebinding,
unqualified names, inherited patterns and inline element and attribute types.
Stream input with these constraints uses a namespace-aware DOM for validation.

The [entity location comparison](../tests/fixtures/DomEntityLocationProbe.java)
covers validation errors within nested replacement text and in the surrounding
document. External entities use identifiers from the returned InputSource.

The [error handler comparison](../tests/fixtures/DomSchemaErrorsProbe.java)
checks repeated missing attributes, stopping on the first or second callback,
and reusing a builder or validator after a thrown exception. The runtime
buffers the report before dispatch. Throwing stops further callbacks.
Diagnostic wording and the number of diagnostics for a single violation
can differ from OpenJDK.

[DocumentBuilder external subsets](../tests/fixtures/DomExternalDtdProbe.java)
can come from a character or byte stream returned by `EntityResolver` or
`EntityResolver2`. The former receives a system ID resolved against the
document URI. The latter receives the base URI and literal system ID separately.
`reset()` clears the resolver. The runtime does not open external system IDs
automatically. An absent resolver or a null result leaves the subset unloaded.
Internal declarations take precedence over external declarations. External
attributes, ID types, entities and notations are available to the DOM, while
`DocumentType.getInternalSubset()` retains only the original internal subset.

`newDocument()` creates an empty document whose elements, text, CDATA,
comments, processing instructions, and fragments can be inserted, moved,
replaced, or removed through the standard DOM interfaces. Child and
tag-name lists stay live, and different lookups of a node return the same
Java object. `Attr` nodes expose their owner and editable text children.
The element and its live `NamedNodeMap` share attribute objects. Explicit
ID attributes are available through `getElementById()`. Text offsets count
UTF-16 code units, and `normalize()` merges adjacent text nodes. Existing
runtime DOM node types support shallow and deep cloning and cross-document
import. `adoptNode()` moves a node and its subtree to another document while
preserving the existing node objects and live lists. Adopted elements keep
their ID attribute types, and ID lookup registrations belong to the
document that registered them. Schema-based attribute defaults and types
and the remaining JAXP factories and configuration are in progress.

The [copy handler probe](../tests/fixtures/DomCopyHandlerProbe.java) compares
`UserDataHandler` calls on elements, attributes, attribute value nodes,
text, comments, fragments and documents. Clones notify the parent before its
children and attributes. Imports notify attributes before the element and
then process its children. A document clone reports `NODE_CLONED` on the
document and `NODE_IMPORTED` on its descendants. Java handlers run outside
the arena lock and may start another copy or throw an exception.

The [copy mutation probe](../tests/fixtures/DomCopyMutationProbe.java)
covers source edits during callbacks, destination edits during import,
and a conflicting document element. A document that has registered a handler
uses an iterative traversal. The runtime reads each next sibling after
the preceding subtree finishes, so insertions and removals affect the copy.
Documents without handlers retain the bulk snapshot path. On cross-document
adoption the root's user data moves with it. Descendant data stays scoped to
each document and becomes visible again on return.

The [adoption comparison](../tests/fixtures/DomCopyAdoptProbe.java) checks
`getOwnerDocument()` during and after a handler that adopts a provisional
element. A clone resumes with its original document. An import keeps the
new owner and checks for a document mismatch when attaching each child.
The [write comparison](../tests/fixtures/DomCopyWriteProbe.java) checks
that an existing attribute map is shared during notification. Attributes
created on a clone without a map belong to the clone. A child appended to
an initially empty clone during notification disappears when copying resumes.
Editing a nonempty shared child list and subsequent mutations of children
whose owner changed while still linked to the source remain unverified.

The [Level 3 probe](../tests/fixtures/DomLevel3Probe.java) covers document
metadata, renaming, user data and normalization of comments and CDATA.
The [DTD probe](../tests/fixtures/DomDtdProbe.java) covers internal entity
and notation declarations. The [attribute type comparison](../tests/fixtures/DomAttributeTypeProbe.java)
covers internal `ATTLIST` declarations, token normalization, ID registration,
default and fixed values, and the differences between cloning and importing.
Element and attribute nodes implement `TypeInfo` directly. DTD type names
and manually assigned ID flags are independent. [Default and fixed attribute values](../tests/fixtures/DomAttributeEntityProbe.java)
support numeric, predefined and nested internal general entity references.
DOM, synchronous LS and validating SAX (CDATA attributes) share the same
expander. It limits each internal subset to 64,000 general references,
16 MiB of cumulative replacement text and 64 nested references. It rejects
external references in defaults without fetching them.

The [DTD section probe](../tests/fixtures/DomDtdSectionsProbe.java) compares
`DocumentBuilder` expansion of local parameter entities in the internal and
resolver-supplied external subsets. External subsets can insert parameter
values inside declarations and select nested `INCLUDE` and `IGNORE` sections.
Ignored text is skipped without interpreting its references. The parameter
expander allows up to 64 levels of nesting, 64,000 references and 16 MiB
of cumulative replacement text across both subsets. These are runtime limits.

The [nested DTD probe](../tests/fixtures/DomNestedDtdProbe.java) covers
external parameter entities referenced from either subset. The resolver
runs when a reference is expanded. A returned system ID sets the base URI
for declarations in that resource. The runtime accepts character and byte
streams with a combined limit of 16 MiB per parse, counting character input
as UTF-16. It propagates Java exceptions from nested resolver calls.
System IDs alone do not trigger I/O.

The [general entity probe](../tests/fixtures/DomGeneralEntityProbe.java)
covers parsed external entities in document content. DocumentBuilder resolves
each reference against the URI of the resource containing its declaration.
Replacement text may include elements and nested references. Comments, CDATA
and processing instructions retain their literal text. The runtime rejects
cycles, external references in attribute values and tags split across entity
boundaries. General and parameter entities share the expansion limits above.
The runtime expands content before building the tree, so resolver callbacks
may run before fastxml reports an earlier document syntax error.

The [DOM extension probes](../tests/compare-dom-extensions.sh) compare these
operations against the target JDK.

- `DocumentTraversal` supplies bidirectional node iterators and tree walkers
  over the existing document. The type mask runs before the Java filter.
  Rejecting a node prunes its subtree for a walker. An iterator still visits
  its descendants. When a subtree containing the iterator reference is
  removed, forward iteration resumes after the preceding node. Backward
  iteration resumes before the following node, falling back to the
  predecessor at the end. Removing the iterator root preserves its cursor.
  The original document holds weak cursor registrations. Adoption into
  another document does not transfer them.
  [Iterator comparison](../tests/fixtures/DomIteratorProbe.java)
- `DocumentRange` supports selection, boundary offsets, positions before and
  after siblings, common ancestors, collapse, cloning, detachment and text
  across nodes. Character offsets count UTF-16 units. The runtime can compare
  boundaries, clone, extract, delete, insert and surround content. Each
  document tracks active ranges, including clones, until `detach()`.
  Direct text insertions and deletions shift offsets. Whole-value changes,
  including `appendData` and `splitText`, reset offsets on the affected
  text node. Direct child edits adjust parent offsets. Removing or moving a
  selected subtree leaves its internal boundaries at the original removal
  position. Inserting a document fragment collapses its internal boundaries
  at the start of the emptied fragment. Normalization and text replacement
  update boundaries in the order that nodes are merged or removed. With
  `comments` disabled, `normalizeDocument()` keeps the following text node
  when a removed comment joins two text runs. As in OpenJDK, selecting the
  contents of a leaf counts its children (zero), while explicit character
  offsets count UTF-16 units. Insertion, deletion, extraction and surrounding
  content update other active ranges in the document. When insertion splits
  a text node, offsets strictly beyond the split follow the new tail.
  Extracting across branches under a detached element may raise
  `RangeException` after content has moved into the fragment. The
  [range comparison](../tests/fixtures/DomRangeEditProbe.java) checks
  the resulting selection and the moved nodes.
- `DOMImplementationRegistry` supports built-in XML, Core, LS, Events,
  MutationEvents, Traversal and Range feature queries and explicitly added
  sources. It does not discover providers from the system property or service
  descriptors. Provider objects share the runtime DOM implementation.
- `DOMImplementationLS` supplies input and output objects, synchronous parsing
  from a reader, byte stream, nonempty string or system ID, in that order.
  Relative input system IDs are resolved against the supplied base URI.
  Serialization supports strings and chooses a writer, byte stream or system
  ID in that order for `LSOutput`. File streams opened by the runtime are
  closed after use. Local file access uses the filesystem mounts. Other
  [system IDs](../tests/compare-dom-uri.sh) use the runtime URL handlers,
  including archive resources, HTTP and [application URL handlers](../tests/fixtures/DomHandlerProbe.java).
  The parser closes readers and registered byte inputs after filter callbacks.
  A byte input that fails on its first read is not registered. Parse failures
  retain the input exception as their cause. For a close failure javawc
  retains the Java exception directly, while OpenJDK wraps it in an internal
  Xerces exception. The serializer flushes caller and URL output streams
  without closing them. It sets HTTP PUT without reading the response.
  In the loopback comparison OpenJDK returned `true` even when the server
  received no PUT body. Applications requiring delivery confirmation should
  use an explicit HTTP request and check the response.
  The parser reads Java input in chunks of up to 4096 bytes or UTF-16 code
  units. It retains the decoded prolog through the first element for DTD
  metadata. As `fastxml` produces events, the runtime updates the DOM and
  calls [parser filters](../tests/fixtures/DomFilterProbe.java). `startElement`
  receives a detached element with its attributes and no children.
  `acceptNode` sees the processed subtree before later siblings are added.
  `FILTER_INTERRUPT` returns the document at that point. The parser
  [reports syntax errors](../tests/fixtures/DomFilterErrorProbe.java) when
  traversal reaches the end of the valid prefix, including errors in rejected
  subtrees. [Filter interruption and abort](../tests/fixtures/DomStreamingProbe.java)
  stop subsequent stream reads. Decoding can read ahead, so the exact
  number of bytes consumed can differ from OpenJDK.
  Serializer filters operate on a copy. As in OpenJDK, asynchronous parser
  creation raises `NOT_SUPPORTED_ERR`. Full schema validation is incomplete.
- `DocumentEvent` creates generic and mutation events. Explicit dispatch
  supports capture, target and bubble phases, cancellation and listener
  removal. Direct character data and attribute edits generate
  `DOMCharacterDataModified` or `DOMAttrModified`, followed by
  `DOMSubtreeModified`. This includes attribute replacement through
  `NamedNodeMap`. During a [namespace prefix change](../tests/fixtures/DomAttributeEventProbe.java),
  listeners see the renamed attribute detached, reattached with its old
  value, then updated. The Java attribute wrapper retains its identity.
  [Mutation comparison](../tests/fixtures/DomMutationProbe.java)
- Child edits validate the request before calling Java listeners. Removal
  events run while the child still has its old parent. Insertion events run
  after linking the child. Moves notify both parents. Document membership
  notifications visit descendants in preorder and do not bubble.
  For edits inside attributes the runtime counts attribute listeners per
  document. [Child edit comparison](../tests/fixtures/DomChildMutationProbe.java)
- During document root replacement, insertion and removal listeners see
  both elements in the child list. `getDocumentElement()` still returns the
  original element through the final subtree notification. Range offsets
  update after insertion notifications and before removal notifications.
  [Document replacement comparison](../tests/fixtures/DomDocumentEditProbe.java)
- Adoption removes the node from its original parent or owner element before
  transferring it. This fires removal events and adjusts ranges in the source
  tree. Listeners belong to the document where they were registered. They
  become active again if the node returns to that document. Dispatch takes
  a snapshot of the document and ancestor path before invoking callbacks.
  [Adoption comparison](../tests/fixtures/DomAdoptEventProbe.java)
- Range extraction and deletion notify listeners across text and element
  boundaries. The runtime copies partially selected branches and moves
  fully selected nodes into the fragment. It visits the right boundary in
  reverse order and prepends each node to preserve document order. If a
  selection spans containers, an empty text prefix or suffix still contributes
  a text node to cloned and extracted fragments.
  [Boundary comparison](../tests/fixtures/DomRangeBoundaryProbe.java)
- Inserting into text notifies listeners about the shortened text, then
  the new content and the trailing text. Other ranges follow the split.
  Wrapping accepts partial text when both ends resolve to the same parent.
  [Range event comparison](../tests/fixtures/DomRangeMutationProbe.java)
- Document and attribute boundaries use child offsets. The runtime exposes
  an inline attribute value as a text child when a range first needs it.
  For a selection inside one CDATA section, comment or processing instruction,
  OpenJDK checks character offsets but clones, extracts or deletes whole nodes.
  The difference between the offsets determines how many consecutive nodes
  to visit, starting at the container itself. A partial boundary across
  containers leaves these node values intact.
  [Node kind comparison](../tests/fixtures/DomRangeNodeProbe.java)
- When a document has listeners, `normalize()`, `normalizeDocument()` and
  container `setTextContent()` use individual edits so callbacks see the
  intermediate tree. Without listeners, Rust applies the edits in bulk.
  Removing a comment between text runs preserves the following text node.
  `normalizeDocument()` honors the comments and CDATA settings, while
  `normalize()` preserves both node kinds.
  [Normalization comparison](../tests/fixtures/DomNormalizeMutationProbe.java)
- Applications can implement `DocumentView` and `AbstractView`. Ordinary XML
  documents do not implement `DocumentView`, consistent with the JDK XML
  builder. UI and mouse event interfaces are available for application
  implementations. The XML builder rejects these event families.

[JAXP DocumentBuilderFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/parsers/DocumentBuilderFactory.html)
· [Java DOM Node](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/w3c/dom/Node.html)
· [Java DOM NamedNodeMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/w3c/dom/NamedNodeMap.html)
· [Java DOM Document](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/w3c/dom/Document.html#adoptNode(org.w3c.dom.Node))
· [fastxml](https://docs.rs/fastxml/0.12.1/fastxml/)

`javax.xml.validation.SchemaFactory` compiles supplied schemas
from stream, DOM, SAX or StAX sources, individually or in a `Source[]`. The Rust host
shares the compiled fastxml schema among validators. Each validator owns
its error handler. Without a handler the validator throws the first error.

`Validator.validate` accepts these sources with a null result or a matching
result type. For a `StreamResult` backed by a writer or byte
stream, the tested OpenJDK versions omit ordinary attributes from the
output while retaining namespace declarations needed by element names.
Attributes still participate in validation. For a `DOMResult`, specifying
the input node as the destination requests in-place augmentation. A new
or separate document receives a copy with defaults and type information.
For [an explicit xs:ID attribute](../tests/fixtures/XmlValidationIdProbe.java),
OpenJDK 8, 11, 17, 21 and 25 raised `NOT_FOUND_ERR` for both a fresh result
and a separate destination document. javawc returned an ID attribute in both
cases. ID lookup succeeded in the fresh result and failed in the separate
destination document. In-place augmentation and validation without an output
matched OpenJDK 21 and 25.

The [SAX comparison](../tests/fixtures/XmlValidationSaxProbe.java) covers
`InputSource` byte encodings, character readers, prefix mappings and schema
defaults. With an [explicit XMLReader](../tests/fixtures/XmlValidationReaderProbe.java),
both schema compilation and validation consume SAX callbacks, including
filtered and synthetic events. Text retains UTF-16 pairs across callbacks.
The reader receives the configured error handler. Without one, a reported
error aborts validation. The [locator comparison](../tests/fixtures/XmlValidationLocationProbe.java)
checks public and system IDs, lines and columns at each start and end tag.
Undeclared attributes use the opening tag and invalid integer content uses
the closing tag. Without a locator the IDs are null and both coordinates
are -1, even for a named input source.

For [entity requests from a custom reader](../tests/fixtures/XmlValidationEntityProbe.java),
`Validator` installs an `EntityResolver2` adapter for its `LSResourceResolver`.
`SchemaFactory` preserves the reader's own entity resolver. The adapter
prefers character streams, then byte streams, then nonempty string data.
When the response supplies a base URI, Java 8 resolves the requested
system ID against it. Java 11, 17, 21 and 25 resolve the returned ID.
The adapter does not fetch missing resources. The built-in SAX reader
uses this adapter for DTDs and parsed entities when validating a SAXSource
with an explicit reader.

The [StAX comparison](../tests/fixtures/XmlValidationStaxProbe.java) covers
cursor and event readers paired with either writer interface. A cursor
positioned at an element advances past its closing tag. With the separate
`nested` test argument, the event reader advances to the next sibling
where all five OpenJDK versions threw `SAXException`.

Input is buffered and SAX and StAX output is delivered after validation.
Callback timing, locations, diagnostic text and exception causes may differ.
The comparison checks standard output. OpenJDK 8 and 11 also printed StAX
datatype errors to standard error.

The [file comparison](../tests/compare-xml-validation-files.sh) covers
`newSchema(File)`, `newSchema(URL)`, mounted files, packaged resources and
file output via `StreamResult.systemId`. Explicit readers, writers and
streams take precedence over system IDs. The runtime closes streams it opens.
A missing schema raises `SAXParseException`, a missing validation input
raises `IOException` and an output open failure raises `SAXException`.

The [HTTP result comparison](../tests/fixtures/XmlValidationHttpResultProbe.java)
covers a StreamResult with only an `http:` system ID. No HTTP request is
sent. Validator throws SAXException without a cause. Transformer throws
TransformerException with ProtocolException as its cause before reading
the source or notifying the error listener. An explicit writer or byte
stream still takes precedence over that system ID.

The factory uses an [application resolver](../tests/fixtures/XmlValidationResolverProbe.java)
to supply imported and included schemas during compilation. Nested calls
receive the referring schema's system ID. The [redefinition comparison](../tests/fixtures/XmlValidationRedefineProbe.java)
checks simple type restrictions, namespace inheritance for an included
schema without a target namespace, rejection of conflicting namespaces
and imports of previously supplied schemas. A validator stores its own
resolver and clears it on reset. With [no explicit schema](../tests/fixtures/XmlValidationDynamicProbe.java),
the validator requests a grammar for the root namespace from that resolver.
Java 8 passes literal location hints. Later targets resolve them against
the document system ID. A reset clears the resolver but can retain the last
grammar lookup. The [reuse comparison](../tests/fixtures/XmlValidationReuseProbe.java)
checks that validators from one schema share root definitions by namespace
and expanded hint, independently of the system ID returned by the resolver.
A new validator can call the resolver and still use the prior definition.
These entries use strong references for the lifetime of the shared pool.
The [child namespace comparison](../tests/fixtures/XmlValidationChildProbe.java)
covers hints on the root and on children admitted by `xs:any`, as well as
global and local elements with implicit or explicit `xs:anyType`. Local
declarations and wildcards inherited through complex type extensions
participate in lookup.
Only used namespaces are requested. A missing lax grammar allows validation
to continue. Java 8 still requests a grammar for skipped content. Later
targets omit that callback. All versions skip validation of that content.

The runtime recompiles the accumulated sources when another namespace is
loaded. For open content the pool retains the root source so that child
schemas can be resolved independently for each document.
Automatic retrieval of missing schema dependencies remains unsupported.

The [built-in handler comparison](../tests/fixtures/XmlValidationHandlerProbe.java)
checks creation, settings, handler identity, document and prefix events,
locator forwarding, processing instructions, skipped entities and exception
propagation. The type information provider rejects queries outside element
callbacks. The [element comparison](../tests/fixtures/XmlValidationEventsProbe.java)
covers schema defaults, ID and specified flags, retained type information,
split character callbacks, error locations and recovery after exceptions.
The handler copies attributes before adding defaults. It exposes element
types during both element callbacks and attribute types during start only.
The [nil comparison](../tests/fixtures/XmlValidationNilProbe.java) covers both
boolean spellings of `xsi:nil`, suppressed defaults and callback locations.
A dynamic handler can request its root schema from the application's
[resource resolver](../tests/fixtures/XmlValidationDynamicProbe.java).

The built-in `ValidatorHandler` retains the event tree until document
completion. It checks required attributes at the opening tag and simple
values at the closing tag. For [child namespaces](../tests/fixtures/XmlValidationChildProbe.java)
admitted by a wildcard, the handler keeps the schema sources for the current
document. It consults the application resolver when a child needs a new
namespace and reuses that binding for later siblings.

The [sequence comparison](../tests/fixtures/XmlValidationSequenceProbe.java)
checks the ordering of validation errors and output events. A compiled
content model consumes each child at its opening tag and checks for
missing children when its parent closes. [Unordered groups](../tests/fixtures/XmlValidationAllProbe.java)
track which members have appeared, including optional groups with required
members. Anonymous extensions check inherited elements before their own.
[Content checks](../tests/fixtures/XmlValidationContentProbe.java) distinguish
empty content from element-only content, which permits XML whitespace.
Empty and simple types report nested elements at the enclosing end tag.
[Base type checks](../tests/fixtures/XmlValidationBaseProbe.java) cover
missing and recursive bases, forward references, and built-in types during
schema compilation. Document-wide constraints still run at the root
closing tag.

The [provider comparison](../tests/fixtures/XmlValidationProviderProbe.java)
uses a public application factory with a no-argument constructor, an application
ValidatorHandler and a TypeInfoProvider. Named provider selection uses the
build-time class set. A custom class loader cannot load a new implementation
at runtime. The [settings comparison](../tests/fixtures/XmlValidationSettingsProbe.java)
covers source feature queries, secure processing, external access properties,
reset and exceptions. These options do not enable external downloads or
replace the runtime's fixed entity limits.

[Local schema comparison](../tests/compare-xml-validation.sh)

The SAX1 adapters, SAX2 filters, namespace contexts, attribute and locator
helpers share the XML reader infrastructure. The [SAX comparisons](../tests/compare-runtime.sh)
use `--sax-api`. Diagnostic localization is incomplete.

`SAXParserFactory` creates SAX parsers that read a Java `Reader` or
`InputStream` and deliver fastxml events to Java handlers as parsing proceeds.
`SAXParser` and `XMLReader` provide document, element, namespace mapping,
character data, and processing instruction callbacks. Namespace-aware mode
exposes attribute names and values by expanded or qualified name. A character
stream takes precedence over a byte stream. For a byte stream, the parser
uses an explicit `InputSource` encoding when supplied. Otherwise it detects
UTF-8 and UTF-16 signatures and reads the encoding from an ASCII-compatible
XML declaration. The decoder handles split reads and reports unsupported
labels as `UnsupportedEncodingException`. Parsing closes the input,
propagates Java read and handler exceptions, and reports malformed XML through
`ErrorHandler.fatalError`. The locator counts columns in UTF-16 code units. Use the `http://xml.org/sax/properties/lexical-handler`
property on `SAXParser` or `XMLReader` to register a `LexicalHandler`, such as
a subclass of `DefaultHandler2`. It receives comments throughout the document
and the boundaries of CDATA sections, including empty sections. CDATA text
reaches the content handler between those boundaries. The factory and reader
expose the `namespaces`, `namespace-prefixes`, and `xmlns-uris` SAX features.
The reader applies feature changes to subsequent callbacks, and
`SAXParser.reset()` restores its initial features and clears the handlers.
Fastxml checks namespace well-formedness in both namespace modes.
For UTF-32 input, set the SAX `InputSource` encoding to `UTF-32BE` or
`UTF-32LE` to preserve supplementary characters. With no encoding specified,
SAX and StAX follow OpenJDK's UCS-4 detection. They reject a leading UTF-32
byte order mark and read one Java `char` per word when the document has no
encoding declaration. A matching UTF-32 declaration selects the full decoder
in SAX. StAX rejects that declaration during autodetection.
Run `bash tests/compare-runtime.sh --utf32` for [XML encoding cases](../tests/fixtures/Utf32XmlProbe.java)
and `bash tests/compare-runtime.sh --xml-streams` for SAX, StAX and properties XML streams.

SAX and StAX recognize the EBCDIC XML signature `4C 6F A7 94`, even when
the stream returns one byte per read. They read the declaration as CP037
and select CP037, CP500 or CP1047 for the document. Without an encoding
declaration they keep CP037. An explicit SAX InputSource encoding takes
precedence. This support is local to XML byte input.

The [external entity comparison](../tests/fixtures/SaxExternalEntityProbe.java)
covers resolver-supplied external DTDs, parameter entities, general entities
in element content, default attributes, Shift_JIS input and resolver exceptions.
When a returned stream has no system ID, nested declarations inherit the
referring base URI. The reader buffers the prolog and individual markup
and replacement fragments. It requests body entities as the parser reaches
their references. Unused declarations, comments, CDATA and processing
instructions cause no requests. No host fetch follows a null response.
When a lexical handler is present at parse start, the reader reports
`startDTD` and `endDTD` and identifies the external subset as `[dtd]`.
The [entity event comparison](../tests/fixtures/SaxEntityEventsProbe.java)
covers parameter entities between declarations, internal and external
general entities, nested references, and predefined XML entities. DTD
notifications are interleaved with resolver calls. An exception from an
internal parameter entity handler stops external subset resolution. Java 8
ends predefined entities before delivering their text. The tested Java 11
and later releases deliver the text first. Numeric references, attribute
values and CDATA do not generate entity callbacks. The [nested entity comparison](../tests/fixtures/SaxNestedEntityProbe.java)
checks that the reader delivers parent events before resolving a nested
general entity, with and without a lexical handler. A throwing handler
stops further resolution. The [locator comparison](../tests/fixtures/SaxEntityLocationProbe.java)
covers element, prefix mapping and entity boundaries before, inside and
after replacement text. Character callbacks may still differ.
[Java InputSource](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/xml/sax/InputSource.html)
· [XML encoding detection](https://www.w3.org/TR/xml/#sec-guessing)
· [Java XMLReader](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/xml/sax/XMLReader.html)
· [SAX feature IDs](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/xml/sax/package-summary.html#package-description)
· [Java LexicalHandler](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/xml/sax/ext/LexicalHandler.html)
· [Streaming comparison](../tests/fixtures/SaxStreamingProbe.java)
· [Lexical event comparison](../tests/fixtures/SaxLexicalProbe.java)
· [Namespace feature comparison](../tests/fixtures/SaxFeaturesProbe.java)

SAX validation checks element content models and attribute declarations
in internal and resolver-supplied external subsets. The [attribute comparison](../tests/fixtures/SaxAttributeTypesProbe.java)
covers ID, IDREF, IDREFS, NMTOKEN, NMTOKENS, ENTITY, ENTITIES, NOTATION
and enumeration values. Type names, normalization and declared and specified
flags apply even with validation disabled. Validation failures reach
`ErrorHandler.error`. Forward references are checked after the root closes.
Java 8 reports the first missing ID. The other tested versions report
each missing ID once. The SAX reader buffers the decoded DTD prolog.
[Default namespace declarations](../tests/fixtures/SaxNamespaceDefaultsProbe.java)
from internal and resolver-supplied DTDs apply to element and attribute
names. Explicit declarations take precedence. Prefix mappings are restored
on element exit, and Attributes2 distinguishes defaulted declarations from
explicit ones. XML Schema validation configured directly on the SAX parser
remains incomplete.
[SAX validation comparison](../tests/fixtures/SaxValidationProbe.java)

`XMLInputFactory` creates a StAX `XMLStreamReader` from a Java character or
byte stream. The cursor starts at `START_DOCUMENT` and pulls fastxml events
through `next()`, `nextTag()`, or `getElementText()`. It exposes namespace
lookup, declarations, attributes, document metadata, comments, processing
instructions, and text with UTF-16 range copying. `getName()` and
`getAttributeName(int)` return immutable `QName` values. The namespace context
follows the cursor's scope. `Location` snapshots preserve line, column, supplied
system ID, and the UTF-16 offset for character input. Parse exceptions carry a
location when the parser reports one. Both location-aware constructors of
`XMLStreamException` retain the supplied location and format its line and column
in the message. A supplied cause is also available from `getNestedException()`.
The coalescing setting is captured at cursor
creation. A worker thread per open cursor waits between events, and stream reads
call Java on the owning Wasm store. Closing the cursor releases the worker and
leaves the input stream open. Byte offsets, relative system ID resolution, DTD
and entity events, and additional factory properties are in progress.
[Java XMLStreamReader](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/stream/XMLStreamReader.html)
· [Java QName](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/namespace/QName.html)
· [StAX comparison](../tests/fixtures/StaxStreamProbe.java)
· [Name and location comparison](../tests/fixtures/StaxMetadataProbe.java)

`XMLInputFactory.createXMLEventReader` accepts a `Reader`, an `InputStream`,
or an existing `XMLStreamReader`. The stream overloads also support a system
ID or an explicit byte encoding. `peek()` keeps the same event object until
`nextEvent()` or `next()` consumes it. Events retain element and attribute
names, values, declarations, comments, and processing instructions after
the cursor advances. The [event comparison](../tests/compare-stax-events.sh)
checks all six input paths, lookahead identity, `nextTag()`, `getElementText()`,
and iterator exhaustion on Java 8, 11, 17, 21, and 25. The [filter comparison](../tests/fixtures/StaxFilterProbe.java)
uses a StreamSource backed by bytes or characters. A system ID alone is
insufficient. XMLReporter and XMLResolver settings are retained on the
reader, but parser warnings and external entities do not invoke them yet.

The [delegate comparison](../tests/fixtures/StaxUtilProbe.java) covers
parent replacement, subclass overrides and a custom allocator captured
by the source cursor. The [event factory comparison](../tests/fixtures/StaxFactoryProbe.java)
covers attributes, namespaces, iterator arguments, document metadata,
CDATA, comments, references, DTD text and locations.

`XMLOutputFactory` creates stream and event writers for a Java `Writer`,
an `OutputStream`, or a `StreamResult` backed by either. A system ID alone
is unsupported. The [output comparison](../tests/fixtures/StaxOutputProbe.java)
covers UTF-8, explicit namespace bindings, escaping, character array slices,
and empty elements followed by comments, CDATA or entity references.
Automatic namespace repair, namespace context lookup and translation of
underlying write failures to `XMLStreamException` remain incomplete.

`TransformerFactory.newInstance().newTransformer()` copies a `DOMSource`
or a `StreamSource` backed by an input stream or reader. `DOMResult` can
receive a fresh document or insert copies into an existing tree.
`StreamResult` writes to an output stream or writer, including `System.out`,
`ByteArrayOutputStream`, and `StringWriter`. XML output preserves namespace
bindings, comments, processing instructions, and CDATA. It supports output
properties for encoding, the XML declaration, indentation, and the document
type. The same API can serialize a signed DOM for verification by OpenJDK.
[Basic XSLT 1.0](../tests/fixtures/XmlStylesheetProbe.java) uses a shared
Rust evaluator for JAXP and JSTL. It handles simple template matches,
literal elements, attribute value templates, value extraction, loops,
conditionals, variables, named templates, modes, scalar parameters and
XML or text output. Explicit SAX readers can filter the source before
transformation. Subtree, attribute and scalar copying via `xsl:copy-of`
matched OpenJDK 25 in the comparison probe. Templates share compiled expressions and keep
parameters and output settings separate for each transformer.
[OpenJDK compatibility cases](ISSUES_OpenJDK.md) cover numeric predicates on
reused transformers, result tree fragments passed as parameters, shared
number counters and the difference between counting and iterating key results.
[External stylesheets](../tests/fixtures/XmlStylesheetModulesProbe.java)
support nested includes, imports and guest URIResolver callbacks.
[Document lookups](../tests/fixtures/XmlStylesheetDocumentProbe.java) cache
each URI within one transformation. File access uses guest mounts and
the factory's external stylesheet policy. [Multiple document lookups](../tests/fixtures/XmlDocumentSetProbe.java)
support a node set of URIs and a second argument for the base URI.
Key indexes and template matches are scoped to the selected document.
For [external numbering](ISSUES_OpenJDK.md), `level="any"` with `from="/"`
raises `VerifyError`. Reaching the document boundary without a matching
`from` raises `TransformerException` caused by `ArrayIndexOutOfBoundsException`.
[Relative references](../tests/compare-xml-stylesheet-urls.sh) in imported or
included modules use the defining module's system ID. The guest can read
mounted JARs and HTTP resources subject to JAXP and runtime permissions.
Remote JARs remain disabled even when JAXP allows HTTP.
Some complex match patterns remain in progress.
[JAXP TransformerFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/transform/TransformerFactory.html)
· [JAXP OutputKeys](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/transform/OutputKeys.html)

## Cryptography and TLS in binary archives

**SASL mechanism selection.** The first call to the built-in `Sasl`
factories or factory enumeration reads the security property
`jdk.sasl.disabledMechanisms`. Set it with `Security.setProperty` before
that call. Matching is case-sensitive. Disabled names are skipped before
any credential callback, and the client continues to the next candidate.
[Direct factory enumeration](../tests/fixtures/SaslDisabledProbe.java)
still lists the provider's supported names. Clients support EXTERNAL,
PLAIN and CRAM-MD5. Servers support CRAM-MD5.

**JGSS input.** The acceptor reads an initial context token header from
a byte array slice or an input stream. It reports `DEFECTIVE_TOKEN` for
invalid framing and `BAD_MECH` for an unsupported mechanism identifier.
A recognized header does not establish a security context. Credential
acquisition, the authenticated exchange and message protection remain
unimplemented.

**Kerberos keytabs.** [KeyTab tests](../tests/compare-keytab.sh) use synthetic
keys and private WASI directories. Explicit file paths, the
`[libdefaults]` settings `default_keytab_name` and `allow_weak_crypto`,
and the default `user.home/krb5.keytab` location are resolved within
guest mounts. This is a subset of Kerberos configuration. The runtime
retains configuration and the selected default path, with no key cache.

Each `getKeys` reads the current file. If the read or parse fails, the
result is empty even after a successful read. This intentionally differs
from the [Java 25 fallback recommendation](https://docs.oracle.com/en/java/javase/25/docs/api/java.security.jgss/javax/security/auth/kerberos/KeyTab.html#getKeys(javax.security.auth.kerberos.KerberosPrincipal)).
Install updates by atomically replacing the file to avoid transient
failures. Call `destroy()` on each returned key after use. Copies made
by the application, including `getEncoded()` results, remain the
application's responsibility.

The runtime supplies `DHKey`, `DHPrivateKey`, `DHPublicKey` and `PBEKey`
for both archive-defined keys and runtime-generated keys. Java 25 routes
`AsymmetricKey.getParams()` through the DH interface's covariant bridge.
An implementation that omits its own parameter accessor inherits the
Java 25 default returning `null`. Earlier targets keep the abstract DH
accessor and the older public and private key hierarchy.
[Key interface comparison](../tests/compare-crypto-interfaces.sh)

`KeyPairGenerator` creates DH keys from standard groups or an explicit
`DHParameterSpec`. It uses the supplied `SecureRandom` when present.
The private exponent length survives PKCS #8 and X.509 round trips.
`KeyFactory` reads DH key specifications and encoded keys.
`SecretKeyFactory` supports DES, DESede, the SunJCE PBE families and
PBKDF2 with HMAC-SHA1, SHA224, SHA256, SHA384 and SHA512. The Java 21 and
25 targets also accept SHA512/224 and SHA512/256 for PBE and PBKDF2.
PBKDF2 keys expose the password, salt and iteration count through `PBEKey`.
PBE keys store the password bytes and use UTF-8 on Java 25. Earlier
targets accept printable ASCII and the single NUL password. DES and
DESede specifications preserve the input bytes. Key generation adjusts
odd parity. Support for a key factory does not imply cipher support.
[Key factory comparison](../tests/compare-crypto-key-factory.sh)

The Rust runtime links to the platform OpenSSL libraries through the
`openssl` crate. Building the CLI requires development headers and
libraries for OpenSSL 1.1.1 or later. `MessageDigest` and `javax.crypto.Mac`
keep streaming digest and HMAC state in OpenSSL. They accept bytes, byte
array ranges, and NIO byte buffers. `SecretKeySpec` copies the encoded key.
[Rust OpenSSL bindings](https://docs.rs/openssl/latest/openssl/)
· [Java Mac](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/crypto/Mac.html)

Java subclasses of `MessageDigest` can supply their own `MessageDigestSpi`
callbacks. Calls through the base class dispatch to those callbacks,
including digest output ranges and heap, read-only, and direct byte buffers.
[Digest subclass comparison](../tests/fixtures/DigestSubclassProbe.java)

`javax.crypto.Cipher` keeps AES state in OpenSSL EVP. It supports ECB and CBC
with `NoPadding` or `PKCS5Padding`, and CTR, CFB, CFB8, OFB, and GCM with
`NoPadding`. The JAR runtime handles byte arrays and NIO byte buffers,
`IvParameterSpec`, `GCMParameterSpec`, and wrapping encoded secret keys.
`AlgorithmParameters` can import and export AES and GCM parameters in ASN.1
DER and pass them to `Cipher.init`.
GCM verifies the authentication tag before returning plaintext and rejects
reusing the encryption key and IV in the same cipher. Additional cipher
algorithms and the JCE provider API are in progress.
[Java Cipher](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/crypto/Cipher.html)

`Signature` uses OpenSSL for RSA with PKCS#1 padding, RSASSA-PSS, ECDSA,
DSA, Ed25519, and Ed448. It accepts individual bytes, byte array ranges,
and NIO buffers. RSA-PSS uses `PSSParameterSpec` and `MGF1ParameterSpec`,
and ECDSA and DSA support the fixed-width P1363 encoding. `KeyPairGenerator`
creates the signing keys, `KeyFactory` reads PKCS#8 and X.509 key encodings,
and `Signature.initVerify` can obtain a public key from an X.509 certificate.
OpenSSL supplies the randomness for key generation and signing.
[Java Signature](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/security/Signature.html)
· [Java KeyPairGenerator](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/security/KeyPairGenerator.html)

[JSSE contract comparisons](../tests/compare-jsse-contracts.sh) exercise
application SPI subclasses and HTTPS connection defaults. Each
`HttpsURLConnection` subclass instance captures the default hostname
verifier and socket factory at construction. This does not change how
`URL.openConnection()` selects the HTTP implementation. Handshake
listeners run synchronously in the guest.

`SSLContext`, `KeyManagerFactory` and `TrustManagerFactory` look up JSSE
services in registry order or use the provider selected by name or object.
The factories retain the selected provider when the registry changes.
Applications can pass an unregistered provider object or supply an SPI
through the protected constructors. The built-in SunJSSE provider uses
OpenSSL. Application services run in the guest through their SPI methods.
The native key manager still requires a key store and password. It cannot
yet load multiple key stores through `KeyStoreBuilderParameters`.
[JSSE service comparison](../tests/compare-jsse-services.sh)

`javax.net.ssl.SSLContext` supplies OpenSSL-backed client and server engines
for TLS 1.2 and 1.3. `SSLEngine.wrap` and `unwrap` use the runtime's NIO byte
buffers and report consumed and produced byte counts. The engine handles
handshaking, record protection, and TLS shutdown. Clients use the OpenSSL
trust store to verify server certificates by default. Set the endpoint identification
algorithm to `HTTPS` on the engine's SSL parameters to verify the peer
hostname or IP address. The engine accepts cipher suite and ALPN settings
from `SSLParameters` and exposes the negotiated suite and application
protocol. The enabled and supported cipher suites reflect the platform
OpenSSL provider.
[Java SSLEngine](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLEngine.html)
· [Java SSLParameters](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLParameters.html)

The `SSLSession` from an `SSLEngine`, `SSLSocket`, or binary `HttpClient`
exposes the negotiated peer and local X.509 certificates in leaf-first order.
Each call returns a fresh certificate array. The principal methods expose
the subject name of the corresponding leaf certificate. With no verified
peer, the peer methods throw `SSLPeerUnverifiedException`. The local methods
return `null` when the connection sent no local certificate. Certificates
also expose subject and issuer `X500Principal` objects with DER encoding and
RFC 2253, RFC 1779, and canonical names.
[Java SSLSession](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSession.html)

`SSLContext` exposes separate client and server session caches. The Java
session view supports IDs, creation and last-access times, lookup, enumeration,
cache size, expiration, and explicit invalidation. OpenSSL can resume TLS 1.2
and 1.3 with compatible settings within the same native context. Resumption
updates the last-access time. Servers use TLS 1.2 session IDs and stateful TLS
1.3 tickets, so invalidating, expiring, or evicting a cached session prevents
its reuse. Established streams can continue transferring data. OpenSSL
determines whether a session remains eligible following an unclean shutdown.
[Java SSLSessionContext](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSessionContext.html)
· [OpenSSL session ticket options](https://docs.openssl.org/3.5/man3/SSL_CTX_set_options/#options)
· [OpenSSL connection cleanup](https://docs.openssl.org/3.5/man3/SSL_free/)

`SSLSession` stores Java objects through `putValue`, `getValue`,
`getValueNames`, and `removeValue`. Cached and resumed sessions share their
application values. Replacing a value notifies the previous
`SSLSessionBindingListener` before notifying the new listener, and removing
a value notifies its listener. The HTTPS response exposes a read-only view
of the same bindings. Existing session views retain their values after
invalidation.
[Java SSLSession](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSession.html)
· [Java SSLSessionBindingListener](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSessionBindingListener.html)

Engine, socket, and HTTPS sessions expose `ExtendedSSLSession`. OpenSSL's
handshake supplies the offered signature schemes and requested names. A server
that skips the certificate request reports its locally enabled schemes shared
with the client. The session returns the SNI names in an immutable list and
copies the DER bytes of any stapled OCSP response exposed by OpenSSL. Java
applications can inspect the SNI type, ASCII hostname, and original encoding.
[Java ExtendedSSLSession](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/ExtendedSSLSession.html)
· [OpenSSL message callback](https://docs.openssl.org/3.5/man3/SSL_CTX_set_msg_callback/)
· [OpenSSL OCSP status callback](https://docs.openssl.org/3.5/man3/SSL_CTX_set_tlsext_status_cb/)

Java 25 engine and socket sessions support `exportKeyingMaterialData` and
`exportKeyingMaterialKey` for TLS 1.2 and 1.3. The Rust runtime uses OpenSSL
HMAC and HKDF. TLS 1.2 export requires the extended master secret extension
and rejects reserved TLS labels. Resumed connections share session IDs and
application bindings when the negotiated parameters match. Each connection's
session view retains its own exporter material, and lookup by ID returns
the newest view. HttpClient's read-only session follows the JDK's default
exporter methods, which throw `UnsupportedOperationException`.
[Java ExtendedSSLSession](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/ExtendedSSLSession.html)
· [OpenSSL exporter rules](https://docs.openssl.org/3.5/man3/SSL_export_keying_material/)

`SSLParameters` stores application algorithm constraints and copies signature
scheme and named group arrays. Engines and sockets apply supported names to
each connection. An explicit list with no usable entries fails the handshake.
Both lists participate in session cache lookup. HttpClient retains the
constraints and omits the two arrays.

For a new HTTPS connection, HttpClient calls the Java constraints on the
owning Wasmtime store before offering a cached session. The permitted protocols,
cipher suites, groups and signature schemes apply to the connection and session lookup. Reusing a
live connection does not repeat the checks. The public SSL parameters keep
their original lists. This requires recompiling older Wasm artifacts so they
export the constraint callback. The [loopback comparison](../tests/compare-http-tls-constraints.sh)
covers synchronous and asynchronous HTTP/1.1 requests, policy changes after
connection closure and an application `X509ExtendedTrustManager` that checks
the engine's policy and the server certificate.

The built-in engines and sockets evaluate application `AlgorithmConstraints`
when starting the handshake. Protocols, cipher suites and group names use
`CryptoPrimitive.KEY_AGREEMENT`. Signature schemes and their JCA names use
`SIGNATURE`. For Java 8 the group and signature checks use the underlying
algorithm names without the TLS names or signature key types. If a constrained
connection has no explicit list, javawc evaluates its [default candidates](../src/wasm/archive_runtime/tls_algorithms.rs)
in JSSE preference order. The platform OpenSSL version determines which
candidates are usable. Connections without custom constraints retain the
native defaults. The permitted subset affects resumption lookup and leaves
the public settings unchanged. EC group checks expose `ECGenParameterSpec`
and `ECParameterSpec` for P-256, P-384 and P-521. The generated name is an
OID through Java 21 and the curve name for Java 25. RSA-PSS signature checks
since Java 11 expose `PSSParameterSpec` with the matching SHA-2 digest,
MGF1 digest and salt length. Both parameter objects support DER encoding.
Finite-field groups expose `DHParameterSpec` and DER for the five RFC 7919
groups from 2048 to 8192 bits. The server uses the first allowed group for
TLS 1.2 DHE. A constrained client excludes DHE suites when no group remains.
Before publishing a new TLS 1.2 DHE session it also compares the peer's
modulus and generator with the allowed groups. This can reject a peer that
OpenJDK accepts when the application filters the advertised parameters but
allows all public keys. Signature key type checks still pass null.
When an application supplies a built-in trust manager initialized from a
key store, its connection-aware overloads check the verified OpenSSL path
from the first intermediate to the leaf, excluding the trust anchor.
[Certificate constraints](../tests/compare-tls-certificate-constraints.sh)
use the certificate's key usage flags for subject keys and the preceding
intermediate's key for signature checks. The issuer check precedes the
subject check on Java 21 and 25. With `CertPathTrustManagerParameters`,
constraints also apply to the validated peer chain or the path returned by
the PKIX builder. For a built path, the selected trust anchor supplies the
first issuer key. If the Java validator or the connection's constraints
reject a candidate, the JSSE builder searches the configured stores for
alternative issuers. OpenSSL verifies each candidate against a configured
anchor before Java checks it. The search tracks the current chain to
avoid cycles and stops after 100,000 search steps. Callback counts and
candidate ordering can differ from OpenJDK. A rejection during the
constraint check of a supplied chain is final.
For `SSLContext.getDefault()`, `getInstance("Default")` and a null trust
manager array, OpenSSL verifies the peer against the platform trust store.
When the deployment can supply `AlgorithmConstraints`, the built-in manager
also applies the connection's constraints to that verified path. An empty
trust manager array rejects the peer even if the platform trusts it.
For RSASSA-PSS certificate signatures, the policy receives the encoded
parameters and can query the digest, MGF1 digest, salt length and trailer
field through `PSSParameterSpec`. The certificate parameters are independent
of the TLS signature scheme. Other certificate signatures currently pass
null parameters.

For a constrained `SSLEngine`, the runtime calls `permits` with
`KEY_AGREEMENT` and the peer's ephemeral public key before publishing
the session. On TLS 1.2 servers it reconstructs the client key from the
public key exchange messages. TLS 1.3 servers pause ClientHello processing
to check each enabled X25519, X448, NIST P-curve or FFDHE share. When a
policy rejects a share, OpenSSL can select another approved share on the
same connection. Rejecting every eligible share aborts the handshake.
The number of shares offered by a client depends on its TLS provider.
OpenSSL 3.0 typically sends one. Hybrid key shares are outside this check.

For TLS 1.2 sockets and TLS client connections over `SSLSocket` and
`HttpClient`, the key check runs after OpenSSL finishes negotiation and
before javawc publishes the session or sends application data. The remote peer may therefore observe a completed handshake followed
by a closed connection. This applies to explicit and implicit socket
handshakes and to synchronous and asynchronous HTTPS requests. The
[HTTP comparison](../tests/compare-http-tls-constraints.sh) also checks that
the server receives no request on rejection and that a subsequent connection
from the same client invokes the key policy again.
Recompile older archives to enable the callbacks.
Use [the TLS comparisons](../tests/compare-tls-records.sh) with
`--constraints`, `--negotiation` and `--sockets`.

`setEnableSessionCreation(false)` requires a cached session for the selected
peer and negotiation settings. A server that declines the offered session
cannot fall back to a new handshake. Accepted sockets inherit the listener
setting. The [engine comparison](../tests/compare-tls-records.sh) uses
`--creation` for TLS 1.2 and 1.3, including a changed port and a replacement
server context. The comparison covers orderly closure and repeated resumption after discarding
an engine without a close notification on OpenJDK 8, 11, 17, 21 and 25.
Dropping a successfully negotiated in-memory engine preserves the session
cache. Explicit invalidation still prevents reuse. This rule does not change
socket shutdown or error handling. Use `--sockets` for loopback checks.

[Parameter comparison](../tests/compare-ssl-parameters-names.sh) ·
[OpenSSL groups](https://docs.openssl.org/3.5/man3/SSL_CTX_set1_curves/) ·
[OpenSSL signature algorithms](https://docs.openssl.org/3.0/man3/SSL_CTX_set1_sigalgs/)

Run `tools/low-load bash tests/compare-tls-records.sh --negotiation` for
in-memory engines and `--sockets` for loopback exchanges with OpenJDK.
The socket test uses a certificate signed with RSA-PSS SHA-256 to match
the client's certificate signature list. With `JAVAWC_TLS_CERTIFICATE=pkcs1`,
the same test reproduces a TLS 1.2 difference. An OpenJDK 25 client offering
only RSA-PSS SHA-256 accepts the self-signed SHA384withRSA certificate from
an OpenJDK server. The javawc server rejects this handshake with OpenSSL 3.0.13.

`SSLParameters.setServerNames` snapshots the supplied list. Client engines
and sockets can send an explicit `host_name` or disable SNI with an empty
list. HttpClient uses the request's DNS hostname when available and falls
back to the configured name for IP literals. With JSSE HTTPS endpoint
identification, OpenSSL verifies the certificate chain and checks the
requested hostname before falling back to the peer's DNS name or address.
TLS session resumption takes the transmitted name into account.
[Java SSLParameters](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLParameters.html)

Server engines and sockets use the `SNIMatcher` instances configured in
`SSLParameters`. OpenSSL pauses ClientHello processing for Java to check the
offered names. An engine exposes that check as a delegated task, and a socket
runs it during the operation that starts the handshake. The check runs again
on resumed connections. A ClientHello without SNI can proceed. The built-in
`SNIHostName.createSNIMatcher` handles whole-name patterns and internationalized
names using the Rust regex engine. Full Java `Pattern` syntax is in progress.
[Java SNIMatcher](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SNIMatcher.html)
· [OpenSSL ClientHello callback](https://docs.openssl.org/master/man3/SSL_CTX_set_client_hello_cb/)

`SSLEngine` and `SSLSocket` accept an application protocol selector through
`setHandshakeApplicationProtocolSelector`. On the server, Java receives the
connection and an immutable list of protocol names in the client's order.
Returning an advertised name selects it. Returning an empty string omits ALPN.
A null or unadvertised result rejects the handshake with the TLS
`no_application_protocol` alert. An engine runs the selector as a delegated
task. A socket runs it during explicit handshaking or the operation that
starts the handshake. The selected protocol is part of the server's session
resumption policy.
[Java SSLEngine selector](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLEngine.html#setHandshakeApplicationProtocolSelector(java.util.function.BiFunction))
· [Java SSLSocket selector](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSocket.html#setHandshakeApplicationProtocolSelector(java.util.function.BiFunction))

`SSLEngine.getHandshakeSession()` and `SSLSocket.getHandshakeSession()`
expose the current protocol, cipher suite, SNI, signature schemes, and
certificate chains as OpenSSL makes them available. The getter can be used
from ALPN and certificate selection callbacks. It returns `null` before a
session is available and after the handshake. On completion, that Java
session object becomes the connection's `getSession()` result, retaining
its application bindings. The TLS 1.2 ALPN callback runs earlier in the
OpenSSL handshake than it does in OpenJDK. If several suites are possible
at that point, the cipher suite remains unset until OpenSSL selects one.
[Java SSLEngine](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLEngine.html#getHandshakeSession())
· [Java SSLSocket](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSocket.html#getHandshakeSession())
· [OpenSSL pending cipher](https://docs.openssl.org/master/man3/SSL_get_current_cipher/)

`KeyStore` can load trusted certificate entries from PKCS#12. A
certificate read from a standalone DER or PEM stream can also be added to
an initialized store. It can store trusted certificates and private-key
entries, preserve passwords for individual keys, and protect the saved
container with a separate password. On OpenSSL 3, a separate library context
loads legacy RC2 certificate bags from older PKCS#12 files.
[PKCS#12 comparison](../tests/fixtures/Pkcs12StoreProbe.java)

`KeyStore` also reads and writes JKS trusted certificates and private keys.
Store integrity and key recovery use the supplied Java password characters,
and a private key can have a password distinct from the store password.
`CaseExactJKS` preserves case-sensitive aliases. With `keystore.type.compat`
enabled, the applicable `JKS` and `PKCS12` providers also accept the other
format and save it in the original format. JKS entry creation dates and
PKCS#12 private-key timestamps survive a round trip. `getEntry`, `setEntry`,
and `entryInstanceOf` support trusted certificate and private-key entries.
Entry wrappers return defensive certificate-chain and attribute snapshots.
`getCertificateAlias` compares certificate encodings and returns the alias
within the member store for a domain keystore.
[JKS comparison](../tests/fixtures/JksFixtureProbe.java)
· [Entry comparison](../tests/fixtures/KeyStoreEntryProbe.java)
· [Creation date comparison](../tests/fixtures/KeyStoreCreationDateProbe.java)
· [Certificate alias comparison](../tests/fixtures/KeyStoreCertificateAliasProbe.java)

`PKCS12Attribute` encodes text and binary values into DER and reads ASN.1
strings, numbers, object identifiers, booleans, and times. It returns defensive
copies of its encoding. PKCS#12 entries expose stored bag attributes and keep
their values and ordering when an existing store is saved again.
[PKCS#12 attribute comparison](../tests/fixtures/Pkcs12AttributeProbe.java)
· [Bag attribute interoperability](../tests/fixtures/Pkcs12BagAttributesProbe.java)

`CertificateFactory` creates X.509 certificate paths from certificate lists and
from PkiPath or PKCS#7 streams. A path retains its certificate order and exposes
an immutable list. Stream input consumes one DER or PEM block and leaves the
caller responsible for closing the stream. OpenSSL handles the certificates and
PKCS#7 parsing.

X.509 certificate and CRL factories can read individual blocks, concatenated
collections, and PKCS#7 collections. Callers can select the built-in `SUN`
provider by name or pass a Java `Provider` with its own certificate factory SPI.
Subject and issuer alternative-name collections preserve the selected Java
release's string and DER value forms. Raw extension bytes and mutable values
are returned as defensive copies.
[Certificate alternative-name comparison](../tests/fixtures/CertificateAlternativeNamesProbe.java)

The `Collection` `CertStore` reads certificates and CRLs from a live Java
collection. It accepts Java selectors and provider SPIs. `PKIXParameters`
copies its store list and target selector according to the Java API.
`PKIXBuilderParameters` adds the path-length constraint and supports
initialization from trust anchors or a key store.
[Builder parameter comparison](../tests/fixtures/PkixBuilderParametersProbe.java)

`CertPathValidator.getInstance("PKIX")` uses OpenSSL to validate a supplied
path against certificate-backed trust anchors and anchors identified by a CA name
and public key. It honors the PKIX validation date and reports Java failure
reasons and certificate indices. Empty paths preserve the selected anchor's
original public key. On nonempty paths it applies Java target selectors and
checks direct, complete X.509 CRLs supplied through `CertStore`. Revocation
failures include the CRL reason, date, and issuer. The returned policy tree
exposes policy identifiers, mappings, and DER qualifiers, and the validator
honors initial policies and policy inhibition settings. Network revocation
retrieval and indirect and delta CRLs are in progress.

`CertPathBuilder.getInstance("PKIX")` searches local certificate stores with
certificate-backed trust anchors, verifies the resulting path, and returns
the Java certificates and selected anchor. Provider overloads support a
supplied Java SPI. [CertPathBuilder](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/security/cert/CertPathBuilder.html)

`CodeSigner` and `Timestamp` retain their certification paths, with defensive
copies of timestamp dates. `CodeSource` accepts certificate or signer arrays
and exposes copied arrays. Its certificate view combines signer paths in
order, and its signer view groups X.509 certificates using their basic
constraints. Code source implication checks certificate or signer subsets,
URL path patterns, ports, fragments, and host matches. Application-defined
certificates compare their encodings and cache their Java hash codes.
[Code source comparison](../tests/fixtures/CodeSourceImplicationProbe.java)

`TrustManagerFactory` supports `PKIX` and `SunX509`
and takes a snapshot of the store's certificates. Pass its managers to
`SSLContext.init()` to use those anchors with `SSLEngine` and
`HttpClient`. An explicitly empty store rejects peers. Initializing a
factory with a null store uses the platform trust paths.
[Java TrustManagerFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/TrustManagerFactory.html)

The `PKIX` factory also accepts `CertPathTrustManagerParameters` and copies
the supplied builder parameters. JSSE uses the configured validation date,
trust anchors, intermediate certificate stores, and CRLs. OpenSSL checks
certificate purpose and the configured endpoint identity.
[PKIX trust manager comparison](../tests/fixtures/PkixTrustManagerProbe.java)

Client and server `SSLEngine` and `SSLSocket` connections accept Java-defined
`X509TrustManager` and `X509ExtendedTrustManager` instances. OpenSSL pauses
peer verification while Java checks the certificate chain and authentication
type. An extended manager also receives the connection and can inspect its
handshake session. The engine exposes verification as a delegated task.
The socket runs it within the operation that starts the handshake.
A rejected certificate aborts the connection and preserves the Java exception
as the cause. With a plain `X509TrustManager`, JSSE applies the endpoint
identification configured in `SSLParameters` after the callback. A custom
`X509ExtendedTrustManager` owns that check and can delegate to the built-in
manager's connection-aware overload. When a server requests client
authentication, it advertises the subjects returned by the trust manager's
`getAcceptedIssuers()` so the client can select a matching certificate.
[Java X509ExtendedTrustManager](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/X509ExtendedTrustManager.html)
· [OpenSSL 3.0 verification retry](https://docs.openssl.org/3.0/man3/SSL_set_retry_verify/)

PKCS#12 private-key entries and their certificate chains are available
through `KeyStore` and the built-in `KeyManagerFactory`. Initializing the
factory recovers each key with the supplied password. Its key managers can
be passed to `SSLContext.init()` for mutual TLS in `HttpClient` and
`SSLEngine`. OpenSSL selects an identity compatible with the peer's
certificate request. A server engine can request or require a client
certificate through `SSLParameters` or the engine's client-authentication
setters.
[Java KeyManagerFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/KeyManagerFactory.html)

`SSLContext.init()` also accepts Java-defined `X509ExtendedKeyManager`
instances for `SSLEngine` and `SSLSocket`. A socket can use a plain
`X509KeyManager` as well. OpenSSL pauses certificate selection, and Java
receives the connection, requested key types, and any issuer principals.
The runtime loads the selected alias's certificate chain and private key
into OpenSSL. It uses native credential handles when available and accepts
DER-encoded X.509 certificates and extractable PKCS#8 private keys from
Java providers. Engine callbacks run as delegated tasks. Sockets run the
callback during the operation that starts the handshake. Opaque provider
keys are in progress.
[Java X509ExtendedKeyManager](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/X509ExtendedKeyManager.html)
· [OpenSSL certificate callback](https://docs.openssl.org/3.4/man3/SSL_CTX_set_cert_cb/)

Binary archives can open TCP `Socket` and `ServerSocket` connections.
[`Socket.bind`](../tests/fixtures/SocketBindProbe.java) reserves a local port
before connect. The runtime passes the same TCP descriptor to connect, so
options and the assigned port survive the transition. A null bind address
currently selects the IPv4 wildcard. Explicit binds require a matching peer
address family. The [traffic class comparison](../tests/fixtures/SocketTrafficProbe.java)
also checks the hostname constructor with an explicit local endpoint.
[Listener options](../tests/fixtures/ServerSocketOptionsProbe.java) expose
receive buffer size, address and port reuse, IP traffic class and TCP quick
acknowledgments where the host supports them. The typed options and classic
accessors share the same transport state.

`SSLContext` also supplies factories for direct `SSLSocket` connections
and `SSLServerSocket` listeners. Their streams support reads, writes, and
close. `Socket` and `SSLSocket` expose `shutdownInput()`, `shutdownOutput()`,
and the two directional shutdown queries. A TCP sender can signal EOF and
continue receiving. TLS 1.3 permits the same pattern with `close_notify`.
TLS 1.2 acknowledges the peer's `close_notify` and closes the send side.
The runtime applies connect, read, and accept timeouts and uses the
configured trust anchors, key material, ALPN, and required client
authentication for TLS. Both `SSLSocketFactory.createSocket(Socket, …)`
overloads can layer TLS over a connected runtime TCP socket. The server
overload reads and closes a finite stream of previously consumed bytes when
creating the layer, then feeds those bytes to OpenSSL before reading from TCP.
The TLS layer shares the original socket's read timeout. When TLS shuts down
cleanly, `autoClose=false` leaves the original socket available for plaintext
I/O. If the peer ends TCP without a TLS close notification, closing the layer
reports an I/O error and closes the original socket. Nested TLS and adapters
for custom socket transports are in progress.
[Java SSLSocketFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/javax/net/ssl/SSLSocketFactory.html)

The binary `HttpClient` captures the current default `SSLContext` at build
time and accepts an explicit context with `HttpClient.Builder.sslContext()`.
`sslParameters()` copies the supplied configuration and can restrict the
enabled TLS versions and cipher suites. The HTTP client, TLS engine and TLS
sockets retain the maximum packet size and retransmission preference in
their [parameter snapshots](../tests/compare-http-client-packet.sh).
A nonzero maximum packet size limits the plaintext fragment sent by
OpenSSL on a new connection. The runtime reserves 85 bytes for record
overhead before cipher negotiation and clamps the fragment to 512–16,384
bytes. Very small limits are best effort. Record boundaries can differ
from OpenJDK. [TLS record comparison](../tests/compare-tls-records.sh)
checks the size bound and delivery for TLS 1.2 and 1.3. The retransmission
preference applies only to DTLS, which this transport does not implement.
Both `send()` and `sendAsync()` use
OpenSSL. The TLS transport dispatches Java trust and key managers on the
store that owns them. Extended managers receive the same `SSLEngine` for a
connection and can inspect the handshake session. A Java trust rejection
preserves the original certificate exception. The default configuration uses
OpenSSL's trust store and verifies the endpoint name.
Each HTTPS response, including a redirect response, exposes the negotiated protocol, cipher
suite, peer host, and port through `HttpResponse.sslSession()`. The embedded
WASI HTTP host also uses OpenSSL for HTTPS, including CONNECT tunnels.

For compiled archives, HTTPS prefers HTTP/2 and falls back to HTTP/1.1
according to OpenSSL's ALPN negotiation. Set the preference with
`HttpClient.Builder.version()` or override it on a request with
`HttpRequest.Builder.version()`. `HttpResponse.version()` and
`ResponseInfo.version()` report the actual protocol, including for a
response preceding a redirect. Each Java client can reuse an HTTP/2
connection to the same origin for parallel streams. Closing a response
stream releases that stream.
[Java HttpClient.Builder](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpClient.Builder.html)
· [Java HttpResponse](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.html)
· [HTTP/2 over TLS](https://www.rfc-editor.org/rfc/rfc9113.html#section-3.2)

[XML crypto comparisons](../tests/compare-xml-crypto.sh) cover context
properties, namespace mappings, ID lookup, manifest and object accessors,
and application-provided `TransformService` lookup by mechanism.
`Security.insertProviderAt`, `addProvider` and `removeProvider` update an
ordered list scoped to the deployment. `getProviders` returns a copy.
The built-in provider set is smaller than OpenJDK's, and native engines
do not all consult this list when choosing a default implementation. Native
signing does not yet marshal arbitrary XML objects or dispatch custom URI
dereferencers.

`XMLSignatureFactory` creates and validates enveloped DOM signatures with
OpenSSL. It resolves same-document references, including IDs registered on
the signing or validation context, and supports inclusive Canonical XML 1.0
and exclusive canonicalization. `KeyInfo` can carry RSA, EC, and DSA public
key values. Its `X509Data` entries preserve certificate chains, CRLs, subject
names, subject key identifiers, and issuer names with arbitrary-precision
serial numbers. Validation uses the key or `KeySelector` supplied by the
Java application. The signature retains the key selection result and
`SignedInfo` exposes the canonicalized bytes. Setting
`javax.xml.crypto.dsig.cacheReference` to `Boolean.TRUE` on the context
also retains digest input bytes for `Reference.getDigestInputStream()`.
External references, additional transforms, and custom
XML structures in `KeyInfo` are in progress.
[Java XMLSignatureFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml.crypto/javax/xml/crypto/dsig/XMLSignatureFactory.html)
· [Java X509Data](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml.crypto/javax/xml/crypto/dsig/keyinfo/X509Data.html)
· [XML Signature Syntax and Processing](https://www.w3.org/TR/xmldsig-core/)

`BigInteger` stores signed values in platform OpenSSL BIGNUMs and supports
radix conversions, signed byte arrays, arithmetic, modular operations,
and bitwise operations. The certificate runtime uses it for serial numbers.
Random constructors and `probablePrime` call the supplied Java `Random`
through virtual dispatch. Generation uses the caller's random values for
Miller–Rabin rounds. For candidates of 100 bits or more, OpenSSL performs
the additional primality check where OpenJDK uses a Lucas test.
`isProbablePrime` uses OpenSSL's default test strength for every positive
certainty. `nextProbablePrime` also uses OpenSSL. Probabilistic decisions
can differ from OpenJDK's.
`BigDecimal` reuses that arbitrary-precision storage and keeps the signed
decimal scale in WasmGC. It supports parsing, formatting, comparison, addition,
subtraction, multiplication, exact integer powers with `pow(int)`,
division with exact or explicit rounding,
integral quotients and remainders, exact conversions, and rescaling.
`MathContext` controls significant-digit rounding in constructors, arithmetic,
integer powers and square roots. Negative powers use a reciprocal at extended
precision. Square roots use integer arithmetic with extra digits to distinguish
ties. On Java 21 and 25, `BigInteger.parallelMultiply` uses the existing
OpenSSL multiplication path without scheduling additional tasks.
Run `bash tests/compare-runtime.sh --decimal-context` for the
[context operations](../tests/fixtures/DecimalContextProbe.java),
[square roots](../tests/fixtures/DecimalSqrtProbe.java) and
[large products](../tests/fixtures/IntegerParallelProductProbe.java).
[BigDecimal comparison](../tests/fixtures/BigDecimalProbe.java)
· [Decimal power comparison](../tests/fixtures/BigDecimalPowProbe.java)
· [Decimal division comparison](../tests/fixtures/BigDecimalDivideProbe.java)
· [MathContext comparison](../tests/fixtures/MathContextProbe.java)
· [Jackson Core decimal comparison](../tests/fixtures/JacksonDecimalProbe.java)

`NumberFormat` creates locale-specific number, integer, percent and currency
formatters. Parsing advances a `ParsePosition` over the matched prefix and
returns a `Long` or `Double` by default. With `setParseBigDecimal(true)`,
finite values use the parsed decimal digits directly, preserving precision
and scale through percent and per-mille conversion.
[Number format comparison](../tests/fixtures/NumberFormatProbe.java)
· [Decimal parsing comparison](../tests/fixtures/DecimalParseProbe.java)
· [Digit and grouping settings](../tests/fixtures/DecimalSettingsProbe.java)
· [Rounding and currency comparison](../tests/fixtures/DecimalRoundingProbe.java)

`DecimalFormat` formats `long` and `double` values using locale symbols or
an explicit symbol table. Pattern changes preserve the old pattern on an
invalid input, and formatters copy settings passed as `DecimalFormatSymbols`.
The default constructor follows `Locale.Category.FORMAT` independently
of the display locale.
[Decimal format comparison](../tests/fixtures/DecimalFormatProbe.java)

`DateFormat` creates date, time, and combined formatters from release-specific
patterns. The four styles range from FULL to SHORT. All 16 date/time
combinations retain the locale's own separators and wording. The CLI embeds
the [generated tables](../tests/generators/README.md).
[Date style comparison](../tests/fixtures/DateStyleProbe.java)

`DateFormatSymbols` uses the formatting locale or an explicitly supplied
locale. Era, month, weekday, and AM/PM names use the selected Java release's
locale data. Getters and setters copy the name arrays.
[Date symbol comparison](../tests/fixtures/DateFormatSymbolsProbe.java)

The [JNDI comparisons](../tests/compare-jndi-ldap.sh) cover LDAP controls,
directory factories and application-supplied providers. There is no built-in
LDAP network client or StartTLS provider. Page sizes and sort result codes
follow OpenJDK's LDAP decoder for signed BER values. A null attribute ID in a sort key
encodes as an empty octet string. `NamingManager.getInitialContext` creates
a factory per lookup on Java 8. Java 11 and later reuse the provider factory
in the linked image and pass the current environment on each lookup. An installed builder controls its own factory lifecycle.
`NamingManager.getContinuationContext`
returns an already resolved context directly. When a factory is needed,
it receives a shallow copy of the environment with `NamingManager.CPE` set
to the original exception. Full directory continuation support remains pending.

The JNDI reference types keep ordered addresses and factory metadata in WasmGC.
They support reference cloning, live address enumeration, and string and binary
address values. For references without an explicit factory, `NamingManager`
and `DirectoryManager` try string URL addresses in order. A URL factory gets
the full URL, caller name, context and environment. If no address resolves,
the managers try the configured object factories. Applications can implement `Context`, `NamingEnumeration`,
`NameParser`, and `ObjectFactory`, and use `NameClassPair` and `Binding`
for returned entries. Naming provider lookup remains in progress.
[JNDI reference comparison](../tests/fixtures/JndiReferenceProbe.java)
· [JNDI context comparison](../tests/fixtures/JndiContextProbe.java)

`SQLException` and its standard transient, non-transient, and recoverable
subclasses keep the SQL state, vendor error code, and next exception in WasmGC.
Exception iteration traverses the primary failure, its cause chain, and the
next exceptions and their causes. `SQLWarning` validates warning-chain types.
[SQL exception comparison](../tests/fixtures/SqlExceptionProbe.java)

## JDBC

`java.sql.Date`, `Time`, and `Timestamp` support legacy constructors, JDBC
text conversion, and the corresponding `java.time` conversions. The
runtime uses the guest's default time zone for legacy conversions and
preserves nanosecond precision in timestamps.
[JDBC date and time comparison](../tests/fixtures/SqlDateTimeProbe.java)

JDBC drivers can implement the runtime's `java.sql`, `javax.sql`, and XA
interfaces. Their declarations include release-specific methods, generic
signatures, checked exceptions, constants, and the standard default method
bodies. Pooled connection and statement events preserve their original source
and SQL exception. Complete database access is in progress.
[JDBC connection contract](https://docs.oracle.com/en/java/javase/25/docs/api/java.sql/java/sql/Connection.html)

### Disconnected row sets

[`CachedRowSet.execute(Connection)`](../tests/compare-rowset-connection.sh)
binds parameters, applies query settings and populates cached rows from a
JDBC result set. The caller retains ownership of the connection. The
comparison uses a JDBC proxy and does not cover writing edited rows back
to a database via `acceptChanges`.

[WebRowSet XML](../tests/compare-rowset-xml.sh) supports byte streams,
readers and writers. The codec accepts both `updateValue` and `updateRow`
documents. It stages the document in memory, rejects DTDs and does not
load a remote schema. Column update markers survive the XML round trip
even when the new value equals the original value. The writer records
SQL type names and their mapped class names. The reader resolves classes
using the bootstrap loader and rejects application-only classes with
`SQLException`.

[JoinRowSet](../tests/compare-rowset-join.sh) performs inner joins of
cached row sets by column index or name. It groups right-hand rows by
their Java keys and retains duplicates. The comparison covers composite
keys and empty results. For a connected `JdbcRowSet`, set numeric match
columns on the row set and use `addRowSet(Joinable)`. This consumes the
remaining rows, copies their metadata and keeps a disconnected snapshot.
The caller closes the live row set and its JDBC resources. The overload
that takes an explicit column index rejects a connected input, as on
OpenJDK. Connection lookup supports JDBC URLs. JNDI data sources are
still unsupported.

## JAR resources

The binary archive compiler embeds resources under their slash-separated
classpath paths. Use the path without a leading slash with
`ClassLoader.getSystemResourceAsStream`.

```java
try (java.io.InputStream stream =
         ClassLoader.getSystemResourceAsStream("config/defaults.properties")) {
    if (stream != null) {
        byte[] content = stream.readAllBytes();
    }
}
```

## Preferences

The CLI resolves preference paths inside WASI mounts. To share preferences
between commands, mount the same directory with `--dir /host/path::/prefs`
and set `java.util.prefs.userRoot` to `/prefs` before calling
`Preferences.userRoot()`. The user tree lives in `.java/.userPrefs` under
that property or `user.home`. The system tree uses an existing
`.systemPrefs` under `java.util.prefs.systemRoot` (default `/etc/.java`),
then falls back to `java.home/.systemPrefs`. If the corresponding home
property is absent, the relative path resolves under the guest working
directory when mounted. Without an accessible default location, the
tree stays in memory.

`flush()` and `sync()` merge pending edits with the current Linux OpenJDK
`prefs.xml` files for the node and its cached descendants. Normal CLI exit
also writes pending edits. On Linux, each write locks the OpenJDK lock file
for that tree. Set `-Duser.name` to the same value as the reference JVM to
share its user lock.

For mounted stores, one runtime thread synchronizes both trees every
30 seconds by default. Set `-Djava.util.prefs.syncInterval=5` before
initializing the first tree to change the interval in seconds (minimum 1).
The runtime saves pending edits even while the application is idle.
Reads pick up external changes from the latest sync and preserve local
edits made since then.

Registering the first listener starts one daemon thread for the preferences
tree events in the runtime. Node and value changes share a FIFO queue.
The dispatcher snapshots the listeners when it takes each event. Changes
made in a callback are queued for later delivery.

Application subclasses of `AbstractPreferences` can supply their own storage
through the protected SPI methods. Each such tree has an independent root
and a cache of materialized children.

XML import and export use the standard Preferences DTD locally. Import
rejects custom DTDs and internal subsets. Parse errors do not reproduce
the JDK parser's detailed messages or source positions.

## Files in WASI mounts

`java.io.File` uses Unix-style guest paths. Use `--dir HOST::GUEST` with
`javawc-cli run` or `javawc-cli serve` to make a host directory available to
Java. Relative paths use the guest working directory, which defaults to
`/`. The runtime uses preopened WASI directory capabilities for metadata,
listing, creation, rename, deletion, and last-modified updates. Permission
queries and filesystem capacity queries use the Linux filesystem host.
`File.toURI()` quotes guest paths and appends a slash to directory URIs.
The deprecated `File.toURL()` preserves spaces and URL delimiters and rejects
paths containing a NUL character.

On Java 21 and 25, `FileInputStream.transferTo` uses file channels for regular
files copied to a `FileOutputStream`. It advances the source position and
passes any remaining bytes to the stream loop. The [transfer comparison](../tests/fixtures/FileTransferProbe.java)
checks file contents, both channel positions and the fallback to a byte array
output stream.
`File(URI)` validates and decodes an absolute hierarchical `file:` URI.
`File.getCanonicalPath()` and `getCanonicalFile()` resolve the existing path
prefix under the mount and normalize missing suffixes. Canonical names use
guest paths. A symlink that escapes the preopened directory raises `IOException`.
[File URI comparison](../tests/fixtures/FileUriProbe.java)
· [Canonical path comparison](../tests/fixtures/FileCanonicalProbe.java)

`Paths.get`, `Path.of` on Java 11 and later, and `File.toPath` use the same
default filesystem's path rules. The built-in paths support name traversal,
normalization, resolution, relative paths, conversion to `File`, and file
URI round trips through `Path.toUri()` and `Paths.get(URI)`.
[The path comparison](../tests/compare-path-defaults.sh) covers default
methods for custom `Path` implementations on profiles 11 and later and
retains Java 8's abstract declarations. On profile 25, both variable-arity
`resolve` overloads resolve the supplied elements in order.
`Files.createDirectory` dispatches to the path's provider, and
`Files.createDirectories` creates missing ancestors on the default WASI
filesystem. The WASI provider supports directory creation with default
attributes.
[Java Files](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/Files.html)

On Linux, `WatchService` and `Path.register` use inotify on directory
descriptors resolved within WASI preopens. [The comparison](../tests/compare-watch-service.sh)
covers creation, modification and deletion, relative event contexts,
key reuse, reset, cancellation, timed polling, interruption before a wait
and closure. Empty waits yield in 1 ms intervals. Linux accepts sensitivity hints and rejects
application-defined modifiers even if the name matches a hint. A custom
event kind supplies the error message through its own `name()` method.
[Registration tests](../tests/fixtures/ExtendedWatchProbe.java) cover
validation order and closed services. Other host platforms remain unsupported. [Queue tests](../tests/fixtures/WatchQueueProbe.java)
cover concurrent close and interruption, coalescing modifications and
retaining pending events after cancellation or closure. On profile 25
the first key registration reads `jdk.nio.file.WatchService.maxEventsPerPoll`.
Previously compiled Wasm retains the default limit of 512. The queue reports
`OVERFLOW` at its configured limit. Run
`tools/low-load bash tests/check-watch-overflow.sh` on Linux to exercise
kernel overflow independently of the Java event limit. This test checks
delivery to active and idle watches, cancellation and recovery after reset.
It skips hosts with a kernel queue limit above 65,536 events.

`FileSystems.getDefault()` and `Path.getFileSystem()` share the WASI-backed
default filesystem. The runtime discovers additional URI-scheme providers
through `ServiceLoader` and supports glob matching and Rust-compatible regex
matching through `FileSystem.getPathMatcher()`. On Linux, `Path.toRealPath`
uses preopened directories and supports both symbolic-link resolution and
`NOFOLLOW_LINKS`. The read-only JRT provider (Java 11+) resolves paths against
the application’s virtual resource table. For example, `jrt:/java.base/java/lang/String.class`
maps to `/modules/java.base/java/lang/String.class` even on the Java 11 profile.
It does not search the host JDK or load another runtime image from `java.home`.
The provider supports directory iteration, sequential reads, `toRealPath`,
`FileStore`, `BasicFileAttributeView` and named `basic:` and `jrt:` attributes.
The [attribute comparison](../tests/fixtures/JrtAttributesProbe.java) covers
package links, including the difference between typed and named attribute
reads with `NOFOLLOW_LINKS`. Virtual resources have no host image timestamps
or compressed image entries. Times use the Unix epoch, `compressedSize` is
zero and file keys use canonical virtual names.

The guest property `java.home` grants no filesystem access. If set, it can
supply a guest path for [Kerberos configuration](../src/runtime_cli/archive/kerberos/keytab.rs)
and the fallback [system preferences directory](../src/runtime_cli/archive/filesystem/preferences.rs).
These lookups use the same directory grants as ordinary guest file operations.
System preferences may create `.systemPrefs` in a writable directory.
[Java File](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/File.html)
· [Java Path](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/Path.html)
· [FileSystems](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/FileSystems.html)

`Files.newDirectoryStream` reads directory entries lazily and supports both
glob filters and Java filter callbacks. `Files.readSymbolicLink` returns the
stored target, including relative paths and targets that do not exist. Both
methods delegate to the provider of the supplied path. The default provider
uses WASI directory capabilities.
[Files](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/Files.html)

`Files.walk` visits the starting path first and traverses directories lazily
in depth-first order. Both overloads use the path provider and support
`FOLLOW_LINKS`. The stream closes directories as traversal finishes. Use
try-with-resources to release remaining handles after early termination.
`Files.find` applies the supplied `BiPredicate` to the path and the
`BasicFileAttributes` already obtained during traversal. Matching starts
when the stream is consumed. A rejected directory can still contain matching
descendants. Run `bash tests/compare-runtime.sh --files-walk` to compare
[file tree traversal](../tests/fixtures/FilesWalkProbe.java) and
[attribute matching](../tests/fixtures/FilesFindProbe.java) with OpenJDK.

The default `FileSystem.getUserPrincipalLookupService()` resolves Unix
user and group names from the guest's `/etc/passwd` and `/etc/group`.
Use `--dir ./accounts::/etc` with a directory containing the two account
files to supply names. The runtime does not query the host account database.
Numeric IDs and the special user names `OWNER@`, `GROUP@` and `EVERYONE@`
work without a mount. On Java 25 the service omits the failed name from
`UserPrincipalNotFoundException` by default. Set
`-Djdk.includeInExceptions=userInfo` to include it.
Run `bash tests/compare-runtime.sh --principal-lookup` to compare
[principal lookup](../tests/fixtures/PrincipalLookupProbe.java) with OpenJDK.

[File type comparisons](../tests/compare-file-type-provider.sh) exercise
`Files.isDirectory`, `Files.isRegularFile` and `Files.isSymbolicLink` with
custom providers. The default provider uses WASI metadata directly. The
Java 21 and 25 profiles also expose `FileSystemProvider.readAttributesIfExists`.
Its default implementation returns null on `NoSuchFileException` and
propagates `AccessDeniedException`.

`Files.getOwner` and `Files.setOwner` use the path provider's
`FileOwnerAttributeView`. On Linux, the default provider reads and changes
the owner of files inside WASI preopens. Changes require write access to
the preopen and permission from the host OS. The provider resolves the UID
using the guest's `/etc/passwd` and returns the decimal ID when no name
matches. The owner view and string attributes `owner:owner`, `posix:owner`,
`unix:owner` and `unix:uid` honor `NOFOLLOW_LINKS`.
Run `bash tests/compare-runtime.sh --file-owner` to compare
[file ownership](../tests/fixtures/FileOwnerProbe.java) and
[custom provider dispatch](../tests/fixtures/CustomOwnerProbe.java) with OpenJDK.

[ACL entries](../tests/fixtures/AclViewProbe.java) support builder copies,
permission and inheritance flag sets, enum aliases and independent snapshots.
`Files.getFileAttributeView` forwards the requested ACL view and link options
to the path provider. On Linux the default provider returns null for
`AclFileAttributeView`, and the file store reports no ACL support. Applications
can supply a view through a custom provider. Run `bash tests/compare-acl-view.sh`
to compare both paths with OpenJDK.

On Linux, `Files.readAttributes(path, PosixFileAttributes.class)` captures
the owner and group IDs, permission bits, size and timestamps from the same
file status record. The runtime resolves group names through the guest's
`/etc/group` and falls back to the numeric GID. Each `permissions()` call
returns an independent set. A `PosixFileAttributeView` reads fresh attributes
after changes to the file. The default provider also supports `posix:group`,
`unix:group` and `unix:gid` through `Files.getAttribute` and `Files.setAttribute`.
Run `bash tests/compare-runtime.sh --posix-view` to compare
[POSIX snapshots and updates](../tests/fixtures/PosixViewProbe.java) and
[custom provider permissions](../tests/fixtures/CustomPosixProbe.java) with OpenJDK.
On Linux, [the ID change test](../tests/compare-principal-change.sh) compares
numeric and typed updates on new empty files in private temporary directories.
It checks the resulting IDs when allowed and the exception and unchanged ID
when the host rejects a request. New Wasm uses `file-principal-set` to
distinguish unmapped IDs from permission errors. The runtime still handles
the original owner and group imports for previously compiled applications.

Both `Files.walkFileTree` overloads dispatch to the application's
`FileVisitor` or `SimpleFileVisitor`. The walker honors depth limits,
`FOLLOW_LINKS` and all four `FileVisitResult` decisions. At the depth
limit the visitor receives a directory through `visitFile`. Opening a
missing path triggers `visitFileFailed`. An exception thrown by the
visitor propagates to the caller after cleanup. Run
`bash tests/compare-runtime.sh --walk-file-tree` for the
[visitor comparison](../tests/fixtures/WalkFileTreeProbe.java).

`Files.move` delegates to the path provider. On Linux the default provider
supports preopen-confined renames, atomic moves on one filesystem, and
non-atomic moves of regular files, symbolic links, and empty directories
between mounted filesystems.
[File move comparison](../tests/fixtures/FilesMoveProbe.java)

`Files.copy` supports path-to-path copies through the selected provider and
stream copies through Java streams and the target provider. The default Linux
provider supports replacing existing paths, preserving regular-file attributes,
and copying links with `NOFOLLOW_LINKS`. Stream overloads leave the stream
supplied by the caller open.
[Path copy comparison](../tests/fixtures/FilesPathCopyProbe.java)
· [Stream copy comparison](../tests/fixtures/FilesStreamCopyProbe.java)

Across providers, JavaWC streams the file contents and copies directories
without their children. A move deletes the source after copying succeeds.
If setting attributes fails, the runtime attempts to delete the destination
and records any cleanup exception as suppressed. Run
`bash tests/compare-foreign-files.sh` to check both transfer directions,
attribute handling and unsupported atomic moves.

Run `bash tests/compare-file-system-path.sh` to compare the Path overloads
of `FileSystems.newFileSystem`. The runtime tries installed providers and
then providers visible to the supplied class loader.

The [ZipFS provider](../src/wasm/bytecode/filesystem/path/system/zip.rs)
opens existing local ZIP and JAR files under WASI directory permissions.
URI mounts are registered until close. Path mounts have independent lifetimes.
The `encoding` mount option selects the charset for entry names (default UTF-8).
[ZipEncodingProbe](../tests/fixtures/ZipEncodingProbe.java) checks Windows-31J
names, aliases and invalid options. The Java 8 profile matches the caught
exception type but omits the extra diagnostic stack trace printed by 8u514.
On 17, 21 and 25, even a read-only mount checks an explicit
[`compressionMethod`](../tests/fixtures/ZipCompressionOptionProbe.java)
against `STORED` and `DEFLATED`, ignoring case.
Entry channels decompress on demand and reopen the entry for backward seeks.
Directory filters, basic attributes and ZIP metadata including CRC, compressed
size and method are supported. [Named ZIP attributes](../tests/fixtures/ZipAttributesProbe.java)
follow the requested order, ignore unknown names and keep the first position
of each repeated name. A standalone `*` uses the provider's attribute order.
The root and implicit directories have zero size, compressed size and CRC,
and use the `STORED` method. On Java 8, their last modification time is
−1 millisecond relative to the epoch and the other two times are null.
Later profiles use the same mount time for all three timestamps.
On Java 17, 21 and 25, [zip:permissions](../tests/fixtures/ZipPermissionsProbe.java)
reads stored Unix permission bits. Missing permission data returns null.
Set `enablePosixFileAttributes` to `true` on those releases to expose
[POSIX and owner views](../tests/fixtures/ZipPosixProbe.java).
The mount accepts `defaultOwner`, `defaultGroup` and `defaultPermissions`.
These defaults do not change the raw `zip:permissions` attribute or grant
access to host files. The Java 8 profile permits seeking as in newer JDKs.
Mounts are read-only. Remote JARs, archive creation and writes are unsupported.
For [multi-release JARs](../tests/fixtures/ZipReleaseProbe.java), use
`multi-release` on Java 11 or later. Java 17, 21 and 25 also accept
`releaseVersion`, which takes precedence. These options affect the logical
view of that mount only. Raw version paths stay accessible.
ZipFS includes numeric version directories below 9 when the selected
version permits them. If two names represent the same number, such as
`010` and `10`, the first directory encountered supplies the entire
subtree for that number. Only files create aliases, so empty versioned
directories do not appear at the root. These rules apply only to ZipFS.

On Java 21 and 25, ZipFS `Path.toUri()` normalizes the absolute path and
uses the physical entry selected by the mount, even after the mount closes.
Java 8, 11 and 17 retain the original absolute path, including dot segments.
`toRealPath()` returns the normalized logical path. A logical alias and its
physical entry remain distinct for `Files.isSameFile`. Paths on different
mounts compare unequal even if the files do not exist.

Run `tools/low-load bash tests/compare-zip-filesystem.sh` to compare with
OpenJDK and check the guest restrictions separately. Java 8 comparisons
use sequential reads as the reference for seeks. URI comparisons use
each reference JVM directly. Java 8 quotes the archive URI twice, so
[archive names containing spaces](ISSUES_OpenJDK.md#zip-uri-8) can cause
`Paths.get` to throw `FileSystemNotFoundException`. On all five targets,
member names may contain literal question marks and square brackets.

The default filesystem exposes one store per distinct mount visible through
WASI directory preopens. Without preopens, the iterable is empty.
Run `bash tests/compare-file-stores.sh` to check repeated traversal and aliases.

On Linux, `Files.getFileStore` exposes mount metadata and live capacity.
`Files` also supports reading and changing POSIX permission sets and DOS flags
within preopened directories. Basic attribute snapshots expose file kind, size,
timestamps, and file identity. The basic view updates access and modification
times using the selected Java release's precision.
[FileStore](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/FileStore.html)
· [BasicFileAttributes](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/attribute/BasicFileAttributes.html)

[The DOS attribute view comparison](../tests/compare-dos-view.sh)
covers archive, hidden, read-only and system flags, inherited basic
attributes, timestamps, symbolic links and malformed metadata. The Linux
provider reads the basic metadata and `user.DOSATTRIB` from the same
descriptor and requires filesystem support for user extended attributes.

Run `bash tests/compare-named-attributes.sh` to compare string-based
`Files.readAttributes`, `Files.getAttribute` and file system provider
dispatch. The default provider supports named selections and wildcards
for the basic, POSIX, Unix, owner and DOS views. The probe covers immutable
maps, symbolic links with and without traversal, invalid selections and
custom providers. Named writes include last access and modification times
and `unix:permissions`. As on Linux, setting creation time has no effect.
For symbolic link timestamps with `NOFOLLOW_LINKS`, the Java 8 and 11
profiles report an error while later profiles update the link itself.
On Linux, `bash tests/compare-user-attributes.sh` compares the `user:`
namespace for named reads and writes, including wildcard enumeration and
buffer positions. Attribute operations use descriptors opened within WASI
preopens. [The typed view comparison](../tests/compare-user-view.sh) covers
all six `UserDefinedFileAttributeView` methods, including direct buffers,
read-only destinations and insufficient space. Listing names returns an
unmodifiable snapshot without fetching the values. On Linux the probe compares
messages for read-only destinations, short buffers and missing attributes,
including the reason reported by `FileSystemException`.

Run `bash tests/compare-file-types.sh` to compare `Files.probeContentType`.
The runtime loads `FileTypeDetector` services once and tries them in order.
Run `bash tests/compare-user-mime-types.sh` to check the guest's
`user.home/.mime.types` through WASI preopens. Java 8 reads the mutable
property on first use. Later releases use the startup value. Each runtime
caches its table. Fallbacks include the host's public `/etc/mime.types`,
built-in extension mappings and, from Java 11, the URL connection file
name map. On Linux, Java 8 targets try the optional system GIO library
(`libgio-2.0.so.0`) before the extension tables for existing files in the
default provider. The runtime checks a pinned file descriptor under a WASI
preopen and passes only the basename and up to 16 KiB of regular file data
to GIO. Directories, empty files and unambiguous names require no content
read. Results depend on the installed MIME database. Without GIO the
runtime uses the extension tables.

Run `bash tests/compare-write-files.sh` to compare `Files.write` with an
iterable of lines and, from Java 11, both overloads of `Files.writeString`.
The latter encodes the entire input before opening the file, so an encoding
failure leaves existing contents intact. For built-in charsets on the default
Unix path provider, the writer uses the occupied range of the encoder's
heap buffer directly. Custom charsets and providers receive an isolated
copy.

[The file input comparison](../tests/compare-provider-input.sh) exercises
short reads, inaccurate size reports and close propagation on custom channels.
On the default provider, the Java 8 profile observes a pending thread
interrupt during stream I/O. Profiles 11 and later continue with the
interrupt flag set for streams opened by `Files`. Explicit adapters over
file channels retain their normal interrupt handling. This comparison
does not cover interrupts delivered while an operation is blocked.

The default implementation of `FileSystemProvider.newOutputStream` delegates
to the path provider's byte channel. [The provider comparison](../tests/compare-provider-output.sh)
covers partial writes, close propagation, default and explicit options,
rejection of read mode and access checks on custom paths.

The default provider implements `Files.newOutputStream` and both
`Files.newBufferedWriter` overloads over WASI preopened directories.
File streams support append, truncation, exclusive creation, delete on close,
and synchronous writes. Buffered writers use UTF-8 by default and report
malformed input and unmappable characters with Java encoding exceptions.
[Files](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/Files.html)
· [StandardOpenOption](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/StandardOpenOption.html)

`FileChannel` and `Files.newByteChannel` use the supplied path's provider.
The default provider supports sequential and positioned I/O on WASI
descriptors. `Channels` wraps readable and writable byte channels as Java
streams. `Files.newInputStream` accepts read options, and
`Files.newBufferedReader` decodes strictly with UTF-8 or the supplied charset.
`Files.readAllBytes`, `readAllLines`, and `readString` use the same input path.
`Files.lines` opens a reader when the stream is created and decodes lines
on demand. The stream owns the reader. Closing a derived stream also closes
the reader, including after short-circuiting. Read and close failures surface
as `UncheckedIOException`. The implementation uses a buffered iterator for
all charsets. Run `bash tests/compare-runtime.sh --files-lines` for the
[line decoding](../tests/fixtures/FilesLinesProbe.java),
[provider lifetime](../tests/fixtures/FilesLinesCloseProbe.java) and
[directory stream](../tests/fixtures/FilesListProbe.java) comparisons.
`FileChannel.map` exposes mapped views with shared or copy-on-write modes.
`AsynchronousFileChannel` supports positioned I/O and locking through futures
and completion handlers, with optional application executors.
[File input comparison](../tests/fixtures/FileInputProbe.java)
· [FileChannel](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/channels/FileChannel.html)
· [Asynchronous channel comparison](../tests/fixtures/AsyncFileChannelProbe.java)

`Class.getProtectionDomain()` exposes the defining class loader and code
source. Named modules loaded by the platform or system loader use `jrt:`
locations. Application classes use logical `javawc:` locations that
distinguish nested archive units. The compiler verifies PKCS#7 signatures and
supported digests before linking signed classes and embedding verified JAR and
WAR resources. Signed class
mirrors expose the verified signer certificates through `Class.getSigners()`
and the certification paths through the class's `CodeSource`. Timestamp
authority processing, code source URL stream handlers, and Java permission
policies remain in progress.
[ProtectionDomain](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/security/ProtectionDomain.html)
· [Signed class comparison](../tests/fixtures/CodeOriginProbe.java)

`PropertyPermission` checks read and write actions for exact and wildcard
property names. Its permission collection combines matching action grants.
[Property permission comparison](../tests/fixtures/PropertyPermissionProbe.java)

`FilePermission` checks file action masks, path wildcards and recursive
grants with the selected release's lexical or canonical path rules.
[File permission comparison](../tests/fixtures/FilePermissionProbe.java)

Application subclasses of `java.security.Provider` can supply provider identity,
version and description through protected constructors. The runtime exposes these
values through the Java accessors and reserves the provider identity properties.
Providers can explicitly register and remove services with algorithms, aliases,
and attributes. `getServices()` returns an immutable snapshot. Discovery of
built-in providers and registration through legacy property strings remain in
progress.
`Provider.Service.supportsParameter()` checks the service's supported key
formats and classes. `Provider.Service.newInstance()` resolves an application
implementation through its provider's class loader and invokes its public
constructor.
[Provider comparison](../tests/fixtures/SecurityProviderProbe.java)
· [Provider version comparison](../tests/fixtures/SecurityProviderVersionProbe.java)
· [Provider service comparison](../tests/fixtures/SecurityProviderServiceProbe.java)
· [Provider key comparison](../tests/fixtures/SecurityProviderKeyProbe.java)
· [Provider instantiation comparison](../tests/fixtures/SecurityProviderInstanceProbe.java)

The Rust runtime implements Gregorian `Calendar` field resolution, date
arithmetic, and locale-dependent week numbering. It uses the configured
default time zone and supports lenient and strict validation, mutable
Gregorian cutover dates, week dates, field limits and rolling, comparisons,
and conversion to and from `Date`. It accepts explicit `TimeZone` instances
with region or fixed-offset rules.

`Calendar.Builder` retains the last assignment of each field in order and
creates independent calendars on repeated builds. ISO week dates use Monday
and a four-day minimum first week with a proleptic Gregorian calendar.
The [builder comparison](../tests/fixtures/CalendarBuilderProbe.java) covers
Buddhist year conversion and Japanese era selection for instants. Historical
era boundaries, era-specific field limits and arithmetic in these calendars
still need work. Run `tools/low-load bash tests/compare-runtime.sh --calendar-builder`.

[Calendar subclasses](../tests/fixtures/CalendarProtectedProbe.java) can use
`internalGet`, `complete`, `computeTime`, `computeFields` and the protected fields.
The runtime synchronizes subclass storage with native calendar calculations.
Clones have separate field and flag arrays. Factory-created built-in instances
keep their arrays in native storage. Reflective access to that storage and
subclasses that replace the arrays with null or change their length remain
unverified. Run `tools/low-load bash tests/compare-runtime.sh --calendar-protected`.

`Calendar.getDisplayName` and `getDisplayNames` share a release-specific
[name table](../tools/calendar-names.py) for Gregorian, Buddhist and Japanese
calendars. The [generator](../tests/generators/CalendarNames.java) records
single names and reverse mappings independently because narrow labels can
be ambiguous. Each call that returns a map creates a fresh mutable copy.
The [comparison](../tests/fixtures/CalendarDisplayProbe.java) checks the
entries, including standalone forms and Java 8's handling of style 3.
The concrete map class and iteration order can differ from OpenJDK.
Run `tools/low-load bash tests/compare-runtime.sh --calendar-display`.

[Calendar](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Calendar.html)
· [GregorianCalendar](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/GregorianCalendar.html)
· [TimeZone comparison](../tests/fixtures/LegacyTimeZoneProbe.java)

`Instant` stores epoch seconds and the nanosecond adjustment in WasmGC. It
supports the epoch factories, arithmetic, comparison, ISO formatting and
parsing, the wall clock, and conversions to and from `Date`. Java 8 and 11
use their release's UTC-only ISO instant syntax. The ISO formatter uses the
proleptic Gregorian calendar across the complete Instant range.
[Instant comparison](../tests/fixtures/InstantProbe.java)

`Instant.until` accepts units from nanoseconds through days and delegates
custom units to `TemporalUnit.between`. Java 8, 11 and 17 use epoch
milliseconds for millisecond differences and nanoseconds for microsecond
differences. Java 21 and 25 compute each difference at the requested
precision. Run `bash tests/compare-runtime.sh --instant-until` to compare
rounding, overflow and truncation before the epoch.

Run `bash tests/compare-runtime.sh --instant-fields` to compare the public
methods of `Instant`, field access and adjustment, custom fields, temporal
queries and `Instant.now(Clock)` with a fixed clock.

`TemporalQueries.zoneId()`, `chronology()` and `precision()` consult the
accessor's `query` implementation. `ZoneId.from` uses the zone query, which
prefers a region and falls back to the offset. `ZoneOffset.from` requests
the offset directly. `OffsetTime.from` and `OffsetDateTime.from` preserve
the underlying date-time exception when a conversion fails.
Run `bash tests/compare-runtime.sh --temporal-queries` to compare custom
accessors, parsed values, invalid fields and daylight saving overlaps with
the selected OpenJDK release.

Application classes can inherit the default methods of `TemporalAccessor`,
`Temporal`, `TemporalUnit` and `TemporalField`. For example, subtracting
`Long.MIN_VALUE` delegates to two additions, and a custom unit can probe
backwards if a forward step exceeds the temporal's range.
Run `bash tests/compare-runtime.sh --temporal-defaults` to compare these
calls, field validation and reflection with OpenJDK.

`Period` accepts other `TemporalAmount` values expressed in years, months
and days. Date arithmetic combines years and months before adjusting days
so that a leap day plus one year and one month lands on March 29.
Run `bash tests/compare-runtime.sh --period-amount` to compare calendar
arithmetic, overflow and the declared public methods of `Period` and
`ChronoPeriod` with OpenJDK.

The default `Chronology.period` retains the calendar that created the
period. When `MONTH_OF_YEAR` has a fixed range within integer bounds,
`normalized()` uses its size as the number of months per year. Otherwise
years and months remain separate and are applied in that order, followed
by days. Run `bash tests/compare-runtime.sh --chrono-period` to compare
fixed and variable month ranges, arithmetic, invalid operands and
chronology mismatches with OpenJDK.

`Duration` parses signed ISO day and time components, including fractional
seconds up to nanosecond precision. Addition, subtraction, negation, and
absolute values use normalized seconds and nanoseconds. `multipliedBy(long)`
and `dividedBy(long)` use integer arithmetic with nanosecond precision.
Java 9 and later also support `dividedBy(Duration)` for whole ratios.
Run `bash tests/compare-runtime.sh --duration-scale` to compare rounding,
overflow and the causes of parse exceptions with OpenJDK. `Duration.of`
accepts exact units and treats a day as 24 hours. Other estimated units
raise `UnsupportedTemporalTypeException`.
[Duration arithmetic comparison](../tests/fixtures/DurationArithmeticProbe.java)
· [Duration unit comparison](../tests/fixtures/DurationOfUnitProbe.java)

Run `bash tests/compare-runtime.sh --duration-shift` to compare the public
method signatures of `Duration` and exercise signed unit arithmetic,
truncation, comparison, hashing, and conversion from `TemporalAmount`.
The probe also applies durations to `Instant` through `Temporal` and checks
custom `TemporalUnit` implementations. The selected Java release controls
the availability of `truncatedTo` (Java 9) and `isPositive` (Java 18).

`LocalDate` uses a proleptic Gregorian epoch day. It supports the Java year
range, ISO parsing and formatting, date arithmetic, and comparisons.
`LocalDate.now()` uses the configured default time zone.
On Java 11, 17, 21 and 25 targets, both `datesUntil` overloads return
a lazy, sized stream with an exclusive end date. Each step applies the
accumulated months and then days to the original date, so a January 31
monthly sequence returns to March 31 after February. Run
`bash tests/compare-runtime.sh --dates-until` to compare with OpenJDK.
[LocalDate comparison](../tests/fixtures/LocalDateProbe.java)

`Year`, `YearMonth`, and `MonthDay` share the Gregorian calendar calculations.
They support ISO text, comparisons, and conversion to calendar dates.
`MonthDay.atYear` adjusts February 29 to February 28 in a non-leap year.
Support for custom formatters and temporal queries remains incomplete.
[YearMonth comparison](../tests/fixtures/YearMonthProbe.java)
· [Year and MonthDay comparison](../tests/fixtures/PartialDateProbe.java)

`LocalTime` and `LocalDateTime` support ISO parsing and formatting, local
arithmetic, and conversion from instants with region or offset time zones.
Both support `now(Clock)` with fixed or application-defined clocks.

Run `bash tests/compare-tick-clock.sh` to compare `Clock.tick`, the
millisecond, second and minute factories and, from Java 17, `InstantSource.tick`.
For a tick shorter than one millisecond, the Java 8 through 21 targets
raise `ArithmeticException` on `millis()`. Java 25 uses the base clock's
millisecond value.

`Clock.offset` and, from Java 17, `InstantSource.offset` support positive,
negative and zero adjustments. An offset clock delegates `instant()` and
`millis()` separately. Run `bash tests/compare-offset-clock.sh` to check
submillisecond adjustments, overflow, zone changes and custom clocks.
`LocalDate`, `LocalTime` and `LocalDateTime` expose `format` and `query`.
Run `bash tests/compare-runtime.sh --local-access` to compare their public
method descriptors and selected operations against OpenJDK. This includes
the Java 8 return type of `LocalDate.getEra()` and the bridge used by
`ChronoLocalDate.atTime` on a `LocalDate`.

For `ChronoLocalDate` and `ChronoLocalDateTime`, `timeLineOrder()`,
`isBefore`, `isAfter` and `isEqual` compare epoch days and, for date-times,
nanoseconds within the day. Natural order also considers the chronology.
For instance, two dates on the same day can satisfy `isEqual` and still
have a nonzero `compareTo` result. Run
`bash tests/compare-runtime.sh --chrono-order` to compare ISO and custom
dates and check how local and zoned date-times call a custom chronology's
`compareTo` implementation.

For application-defined dates, the default `ChronoLocalDate.atTime` keeps
the original date and time in a WasmGC object. Date and time fields delegate
to their respective components. A custom field receives the combined object.
Run `bash tests/compare-runtime.sh --chrono-at-time` to check identity, field
access, leap years, comparisons, temporal adjustments and instant conversion.
For these pairs, `plus`, `minus` and field-based `with` delegate calendar
changes to the original date. Time-based arithmetic carries whole days into
that date and preserves nanoseconds. Run
`bash tests/compare-runtime.sh --chrono-arithmetic` to check signed amounts,
month boundaries, application-defined units and fields, and calls through
`Temporal`. For `until`, the starting chronology converts the endpoint
before the calculation. Time units combine whole days and the time
difference, each converted separately. Date units adjust the ending date
when its time precedes the starting time. Run
`bash tests/compare-runtime.sh --chrono-until` to check both directions,
overflow, custom units and conversion failures.

For custom pairs, `atZone` preserves the original local date-time unless
the wall time falls in a gap. It moves the time forward by the duration
of the gap. During an overlap, it selects the earlier offset by default.
`withZoneSameLocal` keeps the previous offset when valid in the new zone.
`withZoneSameInstant` uses the original chronology to construct the new
local date-time. Run `bash tests/compare-runtime.sh --chrono-zone` to check
fixed offsets, the Paris overlap, gaps of 30 minutes, one hour and one day,
and conversions through UTC. The probe also checks both
`Chronology.zonedDateTime` overloads, including a temporal accessor
that provides a zone and local time without an instant.

For these custom zoned values, `plus` and `minus` apply standard units
to the local date-time. Across the spring transition in Paris, adding
24 hours to noon on March 30, 2024 yields noon the next day. The elapsed
time is 23 hours. For standard units, `until` converts the endpoint through
the starting chronology and uses the starting offset for both endpoints.
Application-defined units and fields receive the zoned value. Run
`bash tests/compare-runtime.sh --chrono-zone-math` to compare both daylight
saving transitions, offset and instant field changes, custom callbacks,
and errors for invalid fields and incompatible results.

On Java 11, 17, 21 and 25 targets, `LocalDate` and `LocalTime` expose
`ofInstant` and `toEpochSecond`. Both epoch-second overloads use the supplied
offset and discard fractional seconds. Run
`bash tests/compare-runtime.sh --local-epoch` to compare boundary values
and check method availability, including their absence on Java 8.
[Local clock comparison](../tests/fixtures/LocalClockProbe.java)

`TemporalAdjusters` provides calendar and weekday adjustments, including
ordinal weekdays and month and year boundaries. The date and date-time
types invoke application-defined adjustments through `Temporal`.
[TemporalAdjusters](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/time/temporal/TemporalAdjusters.html)

`TemporalAdjusters.ofDateAdjuster` invokes the guest operator with the
local date and applies the result to the original temporal. `JulianFields`
uses epoch days for the Julian day, modified Julian day and Rata Die.
Resolution uses the chronology of the supplied temporal. The runtime
loads `ChronoField` labels from [per-release locale data](../tools/chrono-field-names.py).
Run `tools/low-load bash tests/compare-runtime.sh --temporal-fields` to
compare field access, range errors, resolution and date operators.

`IsoFields` supports quarter and ISO week dates. Run
`tools/low-load bash tests/compare-runtime.sh --iso-fields` to compare
field values, date adjustments and parsing under all three resolver styles.

`Month` and `DayOfWeek` support cyclic arithmetic, temporal field access,
queries and adjustment. `Month.adjustInto` requires an ISO date. Run
`tools/low-load bash tests/compare-runtime.sh --calendar-enums` to check
these operations, the bounds of `Year`, `OffsetTime` and `OffsetDateTime`,
and the default identity semantics of user-defined clocks.

`ZoneId.normalized()` returns a fixed offset for zones with constant rules.
`ZoneId.getDisplayName` uses generic names for six text styles from the
[reference profiles](../tools/zone-names.py). The bundled tables cover
25 locale tags per release. Lookup tries the language with script, the
language with region, then the language alone. Missing languages fall back
to English. Offsets and zones without a matching name use the ID.

`ZonedDateTime` converts between instants and local dates in region and offset
zones. `ZoneId` and `ZoneOffset` use the Rust runtime's bundled time-zone data.
`ZoneId.systemDefault()` follows the Java `TimeZone` default. `ZoneRules`
resolves local offsets in gaps and overlaps and finds the previous and next
offset transitions. For `getStandardOffset`, `getDaylightSavings` and
`isDaylightSavings`, the runtime estimates the standard offset from nearby
seasonal transitions in TZif data. Historical changes to the base offset
can differ from OpenJDK. Run `bash tests/compare-zone-savings.sh` to check
fixed offsets, seasonal adjustments and transition boundaries.

`ZonedDateTime.toOffsetDateTime()` preserves the instant,
local time, and resolved offset. `OffsetDateTime` and `OffsetTime` provide
component factories, getters, conversions, and timeline comparisons.
Both accept ISO text and explicit formatters through `parse`. The
`ISO_OFFSET_TIME` formatter also works in a formatter builder.
`LocalDateTime.atOffset` and `LocalDate.atTime(OffsetTime)` combine local
values with a fixed offset and preserve nanoseconds. `LocalDate.atStartOfDay(ZoneId)`
selects the earliest valid local time, including when a gap begins on the
previous day or skips the entire date. Run
`bash tests/compare-runtime.sh --local-zone-composition` to compare these
conversions with OpenJDK.
`LocalDateTime.atZone` advances across a gap and selects the earlier offset
in an overlap. `ZonedDateTime.ofLocal` can use a preferred valid offset,
and date and time adjusters retain the current offset when it remains valid.
`ZonedDateTime.from` uses the instant when available and otherwise resolves
the local date and time in the supplied zone. `ofStrict` rejects gaps and
invalid offsets. The three-argument `ofInstant` preserves the instant
specified by the local time and offset, even when the zone uses a different
offset. Run `bash tests/compare-runtime.sh --zoned-from` to check both
transitions and field access on zoned and offset values.

For ISO dates, the timeline comparators on `OffsetDateTime` and
`ChronoZonedDateTime` compare instants to nanosecond precision. Natural
ordering can distinguish two representations of the same instant.
Run `bash tests/compare-runtime.sh --zoned-order` to compare ordering,
`OffsetTime` conversions, fixed clocks and the public method signatures
of these two types, `OffsetTime` and `ZonedDateTime` with OpenJDK.
The Java 8 target omits `OffsetTime.toEpochSecond(LocalDate)`.

Run `bash tests/compare-temporal-behavior.sh` with Python 3 and a JDK
supporting the reference release. It generates a call per public method
declared by the seven local, offset and zoned types above, including
bridge signatures through their interfaces. It compares representative
ISO values and exception classes. The no-clock variants of `now` check
only for a non-null result. Local time and date-time formatting uses the
fields available on the input even for predefined ISO formatters.

Use `Chronology.from(accessor)` to obtain the chronology exposed by a
temporal accessor. It falls back to ISO when the accessor supplies none.
`ChronoZonedDateTime.from` calls the supplied chronology's
`zonedDateTime` method and requires a chronology for conversion.
`IsoChronology.INSTANCE` supports numeric dates, year-day and epoch-day
dates, clocks, local and zoned date-time conversion, field ranges and
period creation. The numeric `epochSecond` overload is available from
Java 9 and `isIsoBased` from Java 19. Run
`bash tests/compare-runtime.sh --iso-chronology` to check these paths
and dispatch to a chronology implemented in the application.

The era overloads of `date`, `dateYearDay` and `epochSecond` use the
chronology's `prolepticYear` conversion. For example, 1 BCE corresponds
to year 0 and 2 BCE to year -1. `LocalDate.getEra()` returns the matching
`IsoEra` constant. Run `bash tests/compare-runtime.sh --iso-era` to check
both eras, field access, date adjustment, invalid inputs and the
release-specific behavior of `IsoChronology.eras()`.

`JapaneseEra`, `MinguoEra`, `ThaiBuddhistEra` and `HijrahEra` support
constant lookup, field access, ranges and localized display names.
`JapaneseEra` uses names such as `Reiwa` for `valueOf`. The other three
are enums. Run `bash tests/compare-runtime.sh --calendar-eras` to
compare the six text styles for every locale in the target date table.

The Japanese, Minguo, Thai Buddhist and Hijrah chronologies expose their
own local and zoned date-time factories. Run
`tools/low-load bash tests/compare-runtime.sh --calendar-factories` to
check declared methods, local time and instant preservation, missing zones
and Hijrah leap years.

`MinguoDate` and `ThaiBuddhistDate` share epoch-day storage with
`LocalDate`. Run `bash tests/compare-runtime.sh --shifted-calendars` for
date factories, era transitions, field ranges, arithmetic, comparisons,
conversion to local and zoned date-times, and formatting. The tests
cover explicit chronology overrides on pattern formatters and Java 8's
distinct era labels for dates. The `DD` pattern has a fixed width of two
on Java 8 and accepts three digits on Java 11 and later.

`JapaneseDate` and `JapaneseChronology` support dates from 1873-01-01
(Meiji 6). Run `bash tests/compare-runtime.sh --japanese-calendar` for
era transitions, year lengths, date arithmetic, unsupported aligned
fields, local and zoned date-times, and localized era patterns.

`HijrahDate` and `HijrahChronology` support the default Umm al-Qura
calendar for AH 1300 through 1600. Separately configured variants are
unsupported. Run `bash tests/compare-runtime.sh --hijrah-calendar` for
arithmetic, ranges, errors and localized patterns. The `--hijrah-days`
probe checks all 106,665 days against OpenJDK 25.

`Chronology.resolveDate` resolves a mutable field map for the five built-in
calendars and subclasses of `AbstractChronology`. It consumes the fields
used for the date and can return null with a partially normalized map.
Run `bash tests/compare-runtime.sh --chronology-resolve` to compare dates,
remaining entries and errors for all three resolver styles. The probe
covers epoch days, proleptic months, years of era, ordinal dates, aligned
weeks and conflicting fields across Japanese era boundaries.

`Chronology.of` and `ofLocale` recognize ISO, Japanese, Minguo, Thai Buddhist
and Hijrah calendars. The aliases `Hijrah` and `islamic` work with `of`.
The locale extension requires `ca-islamic-umalqura` rather than `ca-islamic`.
`getAvailableChronologies()` returns a fresh mutable set including
application providers of the `java.time.chrono.Chronology` service.
Run `bash tests/compare-runtime.sh --chronology-lookup` to check both
lookup and enumeration. This also checks the inherited comparison,
equality, hashing and string representation of an application subclass
of `AbstractChronology`.

For application chronologies, `dateNow()` and `dateNow(ZoneId)` call
the provider's `dateNow(Clock)`. Its default implementation passes the
clock's local date to `date(TemporalAccessor)`. The default display name
uses the localized label for `japanese`, `buddhist`, `roc` or
`islamic-umalqura` when the provider returns one of these calendar types.
Other types, including `iso8601` and a null type, use the provider ID.
Run `bash tests/compare-runtime.sh --iso-chronology` to check these defaults
and the propagation of exceptions from provider overrides.

`DateTimeFormatter.withChronology` uses the selected built-in calendar
when parsing year, era, month, day and ordinal date patterns. Two-digit
years use the selected calendar's representation of 2000-01-01 as the
base. A resolved date retains its chronology for queries and subsequent
formatting, and exposes the same epoch day to `LocalDate.from`.
Run `bash tests/compare-runtime.sh --calendar-parse` to check these paths,
including localized names, offsets and all three resolver styles. The
probe also checks `BASIC_ISO_DATE`, `ISO_ORDINAL_DATE` and `ISO_WEEK_DATE`
across year boundaries.

For an application-defined chronology, `DateTimeFormatter.parse` passes
the field map and resolver style to the provider's `resolveDate`. The
returned date supplies calendar fields. Its epoch day supplies the ISO
local date and instant calculations. Run
`bash tests/compare-runtime.sh --provider-parse` to check a 13-month
calendar, incomplete dates, conflicting weekdays, time overflow and
provider exceptions. The test also checks [null calendar types](ISSUES_OpenJDK.md#null-calendar-type).
For these providers all profiles use the JDK 21 cause message when parsing
text fields. Numeric month parsing still succeeds. To compare an older
profile with a pre-21 build JDK, set `JAVAWC_REFERENCE_JAVA21` to a JDK 21
or later Java executable.
The same comparison checks formatting parsed values, provider dates,
local date-times and zoned date-times. Date fields come from the provider.
A different calendar override converts the date through the target
chronology. The comparison also covers zone changes and era and month
names for date-times in the four built-in non-ISO calendars.
For `uu` and `yy`, the provider converts ISO 2000-01-01 to the base
date for `YEAR` and `YEAR_OF_ERA`, respectively. Tests include positive,
zero and negative base years.

Provider text patterns use the Unicode calendar type to select era and
month labels independently of date arithmetic. A provider reporting
`japanese` uses raw calendar era numbers, including zero. Only the built-in
Japanese chronology offsets these numbers. Unknown calendar types fall
back to numeric eras. Run `bash tests/compare-runtime.sh --provider-eras`
to compare Japanese and Islamic era zero in three text widths for every
locale in the selected release. Each calendar text field requests its
calendar type when reached. Skipping an optional section skips its
remaining requests. Rolling back that section restores the input and
parsed fields without replaying earlier calls. The provider comparison
also tests exception propagation and reentrant parsing with the same
formatter.

Run `bash tests/compare-runtime.sh --provider-week` to check localized
week values, ranges and formatting for a 13-month calendar starting on
February 1. The runtime reads the weekday, ordinal and period length from
the accessor. At a week-year boundary the provider supplies the adjacent
date. The probe compares direct dates and dates parsed from year and
day of year. The same suite checks week-based year adjustments, parsing
by week of month and week of week-based year, and formatting partial
week dates under US and French week rules. Adjustments clamp the week
to the last week of the target year. Parsing checks the week number
according to the target JDK and resolver style.

The provider receives the parsed fields before individual fields resolve.
When field resolution changes the inputs, the runtime calls the provider
again. The suite checks the callback order, dates and times supplied by
application fields, and rejection of dates with a different chronology.

Localized week patterns (`Y`, `w`, `W`, `e`, `c`) and `WeekFields` use
the same first day of the week and minimum number of days in week one.
Run `bash tests/compare-runtime.sh --calendar-week` to compare all five
built-in calendars, including the Japanese era transition in 2019,
the start of Hijrah year 1442, locale overrides and changes of week-year.
With UK rules, SMART parsing of `2021-W53-1` gives 2021-12-27 on Java
8, 11 and 17. Java 21 and 25 reject week 53 for this year.

The same command checks partial week dates with `PartialWeekProbe`.
A formatter can reuse a parsed week-year, week of week-based-year or
week of month when the first day and minimum days match. A localized
weekday is converted to ISO day of week and can be printed with different
week rules. On Java 8 and 11 the fields of `WeekFields.ISO` are distinct
from the fields of `WeekFields.of(Locale.UK)` used by the parser.
For a resolved date, `parsed.getLong(field)` delegates to the calendar
date. Calling `field.getFrom(parsed)` or `field.rangeRefinedBy(parsed)`
uses the parse result's general field ranges, which can yield different
values around year boundaries.

A formatter can print fields retained by an incomplete parse, such as a
year and month or an era and year of era. Optional sections omit missing
fields and required sections report the first missing field. Applying a
different chronology to a partial date raises `DateTimeException`.
The order of field names in the exception detail can differ from the
reference VM's map iteration order. Run
`bash tests/compare-runtime.sh --partial-date-format` for these cases,
custom fields, partial times and fractional second conversions.

`Era`, `IsoChronology`, `Month` and `DayOfWeek` expose localized display
names for all six `TextStyle` values. The formatter uses the same narrow
names for `MMMMM`, `LLLLL`, `EEEEE` and `ccccc` when formatting and parsing.
For example, Japanese narrow month names preserve both digits of October
through December. Run `bash tests/compare-runtime.sh --time-display-names`
to compare the results with OpenJDK.

The Rust runtime reads bundled label tables. To refresh a table, compile
`tests/GenerateTimeText.java` with `javac --release 8` and run it on the
corresponding reference JDK with `-Dfile.encoding=UTF-8`. Pass
`src/runtime_data/date-format-<release>.tsv` as its argument and save
standard output to `src/runtime_data/time-text-<release>.tsv`.

For application implementations of `ChronoZonedDateTime`, the default
`query` method calls the application's zone, offset, chronology and time
accessors. Timeline comparisons use epoch seconds and local nanoseconds.
Run `bash tests/compare-runtime.sh --chrono-zoned-defaults` to compare an
ISO implementation with OpenJDK, including exceptions from adjustments
and arithmetic. OpenJDK checks the result of these default methods against
its internal `ChronoZonedDateTimeImpl` class. Returning a `ZonedDateTime`
from the callback can therefore throw `ClassCastException`.

Date-based arithmetic on `ZonedDateTime` uses local time. Time-based
arithmetic follows the instant, so adding one day and adding 24 hours
can produce different wall times. `withEarlierOffsetAtOverlap` and
`withLaterOffsetAtOverlap` choose between the two instants for a repeated
wall time. `withZoneSameLocal` retains the original offset when valid in
the new zone. `withFixedOffsetZone` keeps the current offset for future
calculations. Run `bash tests/compare-runtime.sh --zoned-arithmetic` to
compare addition, subtraction and `until` across transitions, including
the 30-minute overlap on Lord Howe Island, and fixed-offset calculations
on `OffsetTime` and `OffsetDateTime`.

`with` accepts temporal fields and adjusters on zoned and offset values.
Changing `OFFSET_SECONDS` on a zoned value selects another valid offset
during an overlap. An offset that is invalid for the local time leaves
the value unchanged. `truncatedTo` operates on local time and retains the
selected offset when possible. Run
`bash tests/compare-runtime.sh --zoned-adjust` to compare field updates,
adjuster callbacks and truncation with OpenJDK.

`DateTimeFormatter` supports ISO zoned date-time and RFC 1123 parsing and
formatting, including offsets used in HTTP headers. `withLocale` updates the
localized names used for formatting and parsing while preserving the zone
override and the original formatter. Formatters can set, inspect, and clear
the chronology override. Pattern formatting supports all five built-in calendars.
Localized formatters select a date and time pattern for the target JDK and
locale. Run `bash tests/compare-runtime.sh --era-patterns` to check all six
era text styles for Japanese, Minguo, Thai Buddhist and Hijrah dates.
Standalone styles use numeric era values for ISO and the effective
calendar's date labels for these four calendars. Long time-zone names
remain incomplete.

Java 17, 21 and 25 support day-period patterns `B`, `BBBB` and `BBBBB`.
Rules come from the target JDK and include exact noon and midnight, ranges
that wrap across midnight and labels shared by more than one range.
Parsing a period without a time uses its midpoint in SMART and LENIENT
mode. STRICT leaves the hour unresolved. Java 8 and 11 reject unquoted
`B`. Run `bash tests/compare-runtime.sh --day-periods` for the comparison.
The resolver style controls date validation, month-end adjustment, and
overflow into the next day. A formatter can return a `TemporalAccessor` that exposes its resolved date, time, instant, offset, and
zone. The parse result can be queried directly or converted to a matching
`Instant` or `OffsetDateTime`.
ISO era patterns use `G` through `GGG` for abbreviated names, `GGGG` for
full names and `GGGGG` for narrow names. Parsing keeps the era (`G`),
year of era (`y`) and proleptic year (`u`) separate until resolution.
In strict mode, a year of era alone remains unresolved. For example,
`BC 1-02-29` with `G y-MM-dd` in US English resolves to `0000-02-29`.
The builder accepts `appendText(field)` and `appendText(field, style)`
for ISO era, month and weekday names. Run
`bash tests/compare-runtime.sh --era-patterns` to check both the pattern
and builder APIs.

`appendText(field, map)` copies a `Map<Long, String>` when the builder
receives it. Later changes to the map leave existing formatting rules
intact. Values without a label print as numbers. Parsing looks for the
longest matching label and rejects unregistered numbers. Run
`bash tests/compare-runtime.sh --formatter-text-map` for the comparison.

`appendValue`, `appendText` and `appendFraction` accept application-defined
`TemporalField` objects. Each formatter retains a snapshot of its field
references. Parsing merges repeated keys and passes unresolved values to
`TemporalField.resolve` with the selected resolver style. A resolver can
return a date or time or replace its entry with standard fields.
Run `bash tests/compare-runtime.sh --formatter-custom-fields` for examples.
Formatting requests each custom value in pattern order. A missing field
skips the rest of its optional section, including callbacks. Width, sign
and fraction range errors include the field's Java string representation.

`DateTimeFormatter.ISO_INSTANT` and both `appendInstant` overloads share
the runtime's UTC instant conversion. The default form emits fractional
seconds in groups of three digits. Passing -1 trims all trailing zeros,
and a width from 0 to 9 controls the number of printed digits. Parsing
retains leap-second information for `parsedLeapSecond()`. Time patterns
can also report day overflow through `parsedExcessDays()`. Run
`tools/low-load bash tests/compare-runtime.sh --instant-formatter` for
fraction widths, extreme years, leap seconds and resolver styles.

`DecimalStyle.of` obtains the zero digit, minus sign and decimal separator
from `DecimalFormatSymbols`. The runtime uses [per-release numbering data](../tools/decimal-numbering.py)
for supported Unicode `nu` extensions with contiguous BMP digits.
`DateTimeFormatter.withDecimalStyle` creates an immutable formatter whose
numeric fields use the selected symbols. Literals and zone offsets retain
their own syntax. Run `tools/low-load bash tests/compare-runtime.sh --decimal-style`
to compare the symbols and date-time round trips with OpenJDK.

The four-argument `appendValue` supports all five `SignStyle` values.
When parsing adjacent numbers, variable-width fields reserve digits for
following fixed-width unsigned fields. `DateTimeFormatter.formatTo` buffers
the formatted text in a guest `StringBuilder` before calling `Appendable`.
An `IOException` becomes the cause of a `DateTimeException`. If formatting
fails, a destination `StringBuilder` remains unchanged. OpenJDK may leave
a partially written prefix in that case. Run
`tools/low-load bash tests/compare-runtime.sh --sign-style` to compare
signed values, error positions and application-defined output sinks.

`DateTimeFormatterBuilder` supports pattern and literal appends, parsing
case directives, and independent formatter snapshots. Optional sections can
nest in patterns (`uuuu-MM-dd['T'HH:mm[:ss]]`) or use `optionalStart()`,
`optionalEnd()` and `appendOptional(...)`. A failed optional match restores
the input position and parsed fields. Formatting skips a section when a
required field is unavailable. Run
`bash tests/compare-runtime.sh --optional-date-parts` to compare with OpenJDK.
Offset patterns
support `X`, `x`, and `Z`, including localized GMT prefixes.
[Zoned date-time comparison](../tests/fixtures/ZonedDateTimeProbe.java)
· [Zone rules comparison](../tests/fixtures/ZoneRulesProbe.java)
· [Zone transition comparison](../tests/fixtures/ZoneOffsetTransitionProbe.java)
· [Zoned adjustment comparison](../tests/fixtures/ZonedAdjusterProbe.java)
· [Offset values comparison](../tests/fixtures/OffsetValuesProbe.java)
· [Local date and time parsing comparison](../tests/fixtures/LocalParseProbe.java)
· [Offset parsing comparison](../tests/fixtures/OffsetParseProbe.java)
· [Offset adjustment comparison](../tests/fixtures/OffsetAdjustmentProbe.java)
· [Formatter parse result comparison](../tests/fixtures/TemporalFormatterParseProbe.java)
· [Formatter builder comparison](../tests/fixtures/DateTimeFormatterBuilderProbe.java)
· [Formatter locale comparison](../tests/fixtures/FormatterLocaleProbe.java)
· [ISO optional offset comparison](../tests/fixtures/OptionalOffsetProbe.java)
· [Localized style comparison](../tests/fixtures/LocalizedStyleProbe.java)
· [Resolver style comparison](../tests/fixtures/ResolverStyleProbe.java)
· [ISO chronology comparison](../tests/fixtures/FormatterChronologyProbe.java)
· [Spring Web header round trip](../tests/fixtures/SpringContentDispositionProbe.java)

`Period` supports ISO year, month, and day amounts, checked arithmetic,
normalization, and calculating calendar differences between two `LocalDate`
values. `Period.parse` accepts signed fields and converts weeks to days
with checked integer arithmetic.
[Period arithmetic comparison](../tests/fixtures/PeriodProbe.java)
· [Period parsing comparison](../tests/fixtures/PeriodParseProbe.java)

The Java 25 Class-File API can parse class bytes and expose names, versions,
access flags, interfaces, field models, method models, and their UTF-8 entries.
Class, field and method elements support ordered traversal through lists,
iterators and streams. Attribute views include signatures, source files,
inner classes, code sizes, visible and invisible declaration and parameter
annotations, and annotation defaults.
Use `findAttribute` and `findAttributes` with standard `Attributes` mappers
to look up attributes on classes, fields and methods. Annotation values can
be inspected without loading the referenced classes.
Run `bash tests/compare-runtime.sh --class-elements` with JDK 25 to compare
these views against OpenJDK. Use `--symbolic-descriptors` to compare
`ClassDesc` and `MethodTypeDesc` queries on JDK 17, 21 or 25.
Run `bash tests/compare-runtime.sh --type-descriptor` to compare generic
`TypeDescriptor.OfField` and `OfMethod` calls on class mirrors, method types
and their symbolic descriptors. The bridge methods check the runtime type
of the entire varargs array, even when it is empty.
Run `bash tests/compare-runtime.sh --constant-descs` to check shared
`ConstantDescs` fields and reference identity in method descriptors.
Java 17 exposes the 46 class descriptors and `DEFAULT_NAME`. Java 21 and
25 also expose `MTD_void`, `INIT_NAME` and `CLASS_INIT_NAME`. Java 25
reuses primitive descriptors and the parsed `()V` constant. Bootstrap
method handles and the dynamic null and boolean constants remain unsupported.

Use `--edit-descriptors` to compare package and nested names, method
descriptor factories and parameter and return type edits without loading
the named classes. Java 17 retains the varargs array passed to
`MethodTypeDesc.of`. Java 21 and 25 copy it and also support the list
overload.

Run `bash tests/compare-runtime.sh --resolve-descriptors` with JDK 17, 21
or 25 to check class and method type identity, hidden components, lookup
visibility and lazy initialization. A missing parameter type during method
resolution raises `TypeNotPresentException` on Java 17 and 21 and
`ClassNotFoundException` on Java 25.

Use `--constant-values` for boxed int, long, float, double and string identity
through the erased interfaces, including NaN payloads. Other boxed types
that require dynamic constant descriptors remain unsupported.

Run `bash tests/compare-boot-descriptors.sh /path/to/spring-boot-loader.jar`
to repeat descriptor resolution with the application class in the classes
directory and its nested type and hidden class resource in a library JAR.
Append `--reveal-direct` to put the interface used by the method handle in
the nested library and compare `MethodHandleInfo` across that boundary.
The test runs both Spring Boot launchers and moves each archive out of the
way before executing its compiled Wasm.

Class generation and modification through `CodeBuilder` remain in progress.
[Class-File API comparison](../tests/fixtures/ClassFileApiProbe.java)

## Java compiler APIs

The [processor comparison](../tests/fixtures/ProcessingProbe.java) covers
`AbstractProcessor` initialization, option and annotation declarations,
module-prefix stripping for a Java 8 source environment, diagnostics and
union queries on a supplied round environment. Run it with
`tools/low-load bash tests/compare-runtime.sh --processing`. Conversion
uses already-built archives and never starts annotation processors.
Automatic compiler rounds and all diagnostic warnings are not covered.

JavaWC implements `SourceVersion`, `ElementKind`, `TypeKind`,
`Diagnostic.Kind`, and `Completions` in Rust, using the corresponding OpenJDK
releases as the reference. The implementation uses release-specific enum
constants and Unicode identifier properties. On Java 11 and later, these
types belong to the `java.compiler` module.
[Java compiler API](https://docs.oracle.com/en/java/javase/25/docs/api/java.compiler/module-summary.html)

The language model visitors dispatch to application-provided
`Element`, `TypeMirror`, and `AnnotationValue` implementations through
`accept`. The Rust implementation handles default actions, primitive
boxing, unknown-entity exceptions, and the release-specific visitor
hierarchies. `ElementScanner` walks model children, and `ElementFilter`
preserves encounter order for element lists and sets. On Java 11 and
later, module directives support visitor dispatch and filtering by kind.
Integration of these model objects into annotation processing remains in
progress.
[Visitor comparison](../tests/compare-model-visitors.sh)
· [Scanner and kind visitor comparison](../tests/compare-model-scanner.sh)
· [Module directive comparison](../tests/compare-model-directives.sh)

The `MirroredTypeException` and `MirroredTypesException` constructors
retain the original type mirror identities in a read-only list. Later
changes to the caller's list do not change the exception. Type mirror
methods expose the generic visitor and list signatures through reflection.
[Mirrored type exception comparison](../tests/compare-mirrored-types.sh)

`ToolProvider.getSystemJavaCompiler()` supplies JavaWC's Rust reimplementation
of the compiler to Java applications. Both `run` and `getTask` compile source
in-process in `javawc-cli`'s embedded Wasmtime host and produce JVM classfiles.
The Java-facing provider, front end, type resolution, classfile generation,
and platform type declarations come from JavaWC's Rust implementation. The
`com.sun.tools.javac.api.JavacTool` name preserves the provider's Java-visible
identity. OpenJDK's compiler classes serve as the behavioral reference. A
separate JDK is used for differential tests and regenerating compatibility
data. Building and running JavaWC are independent of OpenJDK binaries,
including `libjvm`, compiler JARs and JMODs, and the `javac` executable.
Cargo excludes the OpenJDK and Tomcat reference directories from the package.
[Compiler implementation](../src/java/compiler.rs) · [Runtime compiler entry point](../src/runtime_cli/archive/compiler.rs)

The `run` method accepts UTF-8 source files, dependency JARs on
the class path, and an output directory through WASI preopens. It writes JVM
classfiles and reports diagnostics through the supplied error stream or
`System.err`. On Java 11 and later, `--release` can select Java 8, 11, 17, 21,
or 25 up to the current runtime release. The CLI converts JAR and WAR archives
to Wasm.
[Java compiler provider](https://docs.oracle.com/en/java/javase/25/docs/api/java.compiler/javax/tools/ToolProvider.html)
· [Compiler entry point](../src/runtime_cli/archive/compiler.rs)

Both `JavaCompiler.run` and `getTask` accept `-parameters`. Generated JVM
classfiles retain source parameter names and modifiers, with the implicit
parameters of inner class and enum constructors and the synthetic parameters
of bridge methods marked as appropriate. Canonical record constructors retain
their parameter names by default. The Java 21 and 25 compiler modes also retain
implicit and synthetic parameter flags when names are omitted.
[The `javac` command](https://docs.oracle.com/en/java/javase/25/docs/specs/man/javac.html)
· [JVM `MethodParameters` attribute](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.24)

For Java 25, both `run` and `getTask` compile compact source files. The
implicit class takes its name from the source file. JavaWC emits its default
constructor, fields, and member classes, resolves implicit `java.base`
imports, and checks for a launchable `main` method. Put the generated
classfiles in a JAR with `Main-Class` to run them with `javawc-cli`.
[Implicitly declared classes](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.1.8)

Both compiler entry points resolve registered standard types and members
against the selected release's Rust runtime declarations. This includes
core types such as `String`, `StringBuilder`, and `System`, with module
readability and exports applied on Java 11 and later. The shared declarations
provide JVM descriptors. Full generic signatures and standard API coverage
are in progress.
[Runtime declarations](../src/wasm/bytecode/declarations.rs)
· [JLS packages and modules](https://docs.oracle.com/javase/specs/jls/se25/html/jls-7.html)

The compiler also resolves registered Jakarta Servlet types on the application
class path. Explicit dependency declarations take precedence. When a
deployment has no `.class` entry for a registered Servlet type, the
application class loader can return a virtual declaration with the generic
method signatures and declared exceptions of its registered members.
[Servlet method metadata](../src/runtime_data/servlet-methods-6.1.tsv)

The compiler emits declaration annotations on types, fields, methods,
constructors, and formal parameters using annotation types from the same
compilation, the runtime, or the class path. It emits JVM annotation
interfaces from `@interface` declarations, checks their element types and
defaults, and applies their retention and target policies. It validates
`@Repeatable` containers and packs repeated declaration annotations in source
order. It checks `@Override` against inherited signatures, copies declaration
and parameter annotations to generated bridge methods, and applies the
selected release's rules for `@SafeVarargs`.
[Annotation compilation](../src/java/compiler/emit/annotations.rs)
· [Repeatable annotation interfaces](https://docs.oracle.com/javase/specs/jls/se25/html/jls-9.html#jls-9.6.3)

JavaWC reports a compile error when a single repeatable annotation is used
alongside multiple explicit annotations of its container. The JLS requires
this error. OpenJDK 25.0.2 accepted this combination in the comparison.
[Multiple annotations of the same interface](https://docs.oracle.com/javase/specs/jls/se25/html/jls-9.html#jls-9.7.5)

The Rust declarations include the Servlet 6.1 annotation types and their
defaults. `@WebServlet`, `@WebFilter`, `@WebListener`, and
`@MultipartConfig` emitted by either compiler API are recognized during WAR
deployment. Runtime-retained annotations and element defaults are available
through reflection.
[Servlet annotation declarations](../src/wasm/bytecode/annotation/jakarta.rs)

The compiler preserves type-use annotations in class hierarchies and on
field, method, constructor, and record component signatures. JVM type paths
retain the position of annotations on array dimensions, nested types, type
arguments, and wildcard bounds. Record component annotations propagate to
component fields, implicit accessors, and derived canonical constructor
parameters according to their targets. The `Code` attribute preserves
annotations on local, resource, and pattern variable types, catch alternatives,
casts, non-pattern `instanceof` tests, object and array
creation, and method and constructor reference qualifiers. It also
preserves annotations on explicit type arguments of calls, constructor
delegation, and method and constructor references. A pattern variable's
type annotations share one range table across the control-flow paths where
the variable has a value. Reflection through `AnnotatedType` is in progress.
[JVM type annotations](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.20)
· [Java record components](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.10.1)

Casting a reference to an intersection evaluates it once and checks each
bound. The compiler uses the bounds to resolve members and assignment
conversions and records their indices in type annotations. Lambdas and
method references cast to an intersection implement the target interfaces,
including bridges for compatible abstract methods with covariant returns.
Serialization and deserialization of these function objects are in progress.
[Java casting expressions](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.16)
· [LambdaMetafactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/LambdaMetafactory.html)

`JavaCompiler.getTask` reads Java file objects through `getCharContent` when
the task is called. A task can run once. Generated classfiles go to WASI
preopened directories or to a supplied file manager's class output streams.
Source errors can be collected through a diagnostic listener or written to a
Java writer. Diagnostics retain the originating file object and use UTF-16
offsets where the compiler has a source span. Input lookup through custom
managers, annotation processing, and full language and platform API coverage
are in progress.
[Compilation task](https://docs.oracle.com/en/java/javase/25/docs/api/java.compiler/javax/tools/JavaCompiler.CompilationTask.html)
· [Task implementation](../src/wasm/bytecode/compiler/task.rs)

`getStandardFileManager` creates Java file objects from names, `File`
objects, and supported `Path` objects. File objects use WASI preopened
directories and decode source text with the requested charset. A compilation
task checks the configured `CLASS_PATH` for dependency JARs and classfile
directories, and writes generated classes to `CLASS_OUTPUT` or alongside
file-backed sources. For configured locations, the file manager lists files
by package and kind, optionally descends into subpackages, and looks up
classes, sources, and resources in search-path order. JAR file objects can
read members through byte streams or as text. The file manager caches each JAR
view and uses the compilation target when opening a new multi-release view
after a task is configured. On Java 11 and later the file manager finds
module locations in configured binary and source paths, including modular
JARs, automatic modules, and exploded modules. Module locations support
package lookup and module-specific output paths. On Java 11 and later,
`SYSTEM_MODULES` exposes the selected release's module locations. The file
manager serves module descriptors and virtual classfiles for registered
runtime classes using `jrt:` URIs. JavaWC generates the classfiles from its Rust
declarations. See the [JRT comparison test](../tests/compare-jrt.sh) for URI and path handling.
[Standard Java file manager](https://docs.oracle.com/en/java/javase/25/docs/api/java.compiler/javax/tools/StandardJavaFileManager.html)
· [File manager implementation](../src/wasm/bytecode/compiler/manager.rs)
· [Virtual classfile inputs](../src/java/compiler/platform.rs)

On Java 11 and later, a compilation task can compile a single named module
from `module-info.java` and its Java sources. It writes the JVM `Module`
attribute, including dependencies, exports, opens, and service declarations.
Nested service providers are recorded by binary name. The compiler checks
the return type of a public static `provider()` method or checks that the
provider can be constructed through a public no-argument constructor.
Named and automatic module dependencies are resolved through
`--module-path` or the standard file manager's `MODULE_PATH` location.
Multiple source modules in one task and complete platform type metadata are
in progress.
[JVM Module attribute](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.25)
· [Named module classfile generation](../src/java/compiler/emit/module_class.rs)
· [OpenJDK service directive checks](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Modules.java#L1007-L1063)

`JavaCompiler.run` and `getTask` compile package annotations in
`package-info.java` and module annotations in `module-info.java`. The
generated classfiles preserve class and runtime retention and encode
repeated annotations in their declared container. With the default package
descriptor policy, a source annotation also triggers `package-info.class`
generation, with its annotation value kept only in source.
[Java annotation targets and retention](https://docs.oracle.com/javase/specs/jls/se25/html/jls-9.html#jls-9.6.4)
· [OpenJDK Lower](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Lower.java)

The Rust runtime implements `FileObject`, `JavaFileObject`, and
`SimpleJavaFileObject`. Subclasses can supply source text and byte streams.
The base class validates URI paths, handles kind and name matching, and opens
readers and writers through the subclass's overrides. Java 25 also supports
`SimpleJavaFileObject.forSource` for in-memory source strings.
[SimpleJavaFileObject](https://docs.oracle.com/en/java/javase/25/docs/api/java.compiler/javax/tools/SimpleJavaFileObject.html)

The Rust compiler front end tokenizes UTF-16 Java source after translating
Unicode escapes and line endings. It records the original source spans of
tokens and comments and handles release-specific identifiers, numbers,
quoted literals, and text blocks.
[Tokenizer](../src/java/compiler.rs) · [Java lexical structure](https://docs.oracle.com/javase/specs/jls/se25/html/jls-3.html)

The parser handles qualified, parameterized, and annotated types, including
wildcards and array dimensions. It parses packages, imports, module directives,
and type declarations, including Java 25 compact source files, records,
and sealed types.
Expressions and annotation values have syntax trees. Expression nodes cover
operators, casts, lambdas, method references, object and array creation, and
switch rules with patterns and guards. Executable blocks have statement
trees for local declarations, branches, loops, `switch`, synchronization,
and exception handling with try-with-resources. Lambda blocks and switch arms
use the same statement parser. Type bodies include fields, methods,
constructors, initialization blocks, nested types, enum constants, and
annotation defaults. Constructor bodies retain qualified superclass calls
and Java 25 constructor prologues.
[Parser](../src/java/compiler/syntax.rs) · [Java class declarations](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html)

On Java 11 and later, classfile generation infers the types of `var` locals
from supported standalone initializers in blocks and basic `for` loops. This
covers primitive and reference values, arrays, and short-circuit boolean
expressions. Java 25 also supports unnamed local declarations in these
contexts. The compiler checks the initializer's type, evaluates its side
effects, and discards its value. Generic inference is in progress.
[Local variable types](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.4.1)
· [OpenJDK Attr](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Attr.java)

Local declarations with an explicit type can omit the initializer. The
compiler tracks assignments through branches, loop exits, switch arms, and
supported exception handlers. A lambda can capture a local that is already
assigned at the lambda expression and remains final or effectively final.
Constant boolean conditions, short-circuit operators, and boolean `? :`
propagate assignment facts separately for true and false outcomes. The
compiler still checks types in arms that a constant test will skip.
[Definite assignment](https://docs.oracle.com/javase/specs/jls/se25/html/jls-16.html)
· [OpenJDK Flow](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Flow.java)

The compiler emits static initializer blocks into `<clinit>` and instance
initializer blocks after the superclass constructor call. Blocks and field
initializers run in declaration order. A constructor that delegates through
`this(...)` uses the initialization performed by the delegated constructor.
The compiler tracks assignment of blank `final` fields across branches and
checks simple-name forward references, initializer scope, and checked exceptions.
[Initializer code generation](../src/java/compiler/emit/body.rs)
· [Java class initialization](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.4)
· [Java object construction](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.5)

The compiler records primitive and `String` constant variables in a classfile's
`ConstantValue` attributes. It resolves constant expressions across source
types and dependency classfiles, including interface fields. Compiled reads of
static constants use the embedded value without initializing the declaring
type. Reads through an instance preserve evaluation of the receiver expression
and its null check where required. Other `final` fields still initialize at
runtime.
[Constant expression evaluation](../src/java/compiler/constants.rs)
· [Java constant expressions](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.29)
· [Java binary compatibility](https://docs.oracle.com/javase/specs/jls/se25/html/jls-13.html#jls-13.1)

The compiler, reflection, and generated `.class` resources share the constants
of Rust-backed Java types. Availability follows the selected Java release,
including `Math.TAU` and `Float.PRECISION` on Java 21 and 25. The runtime
also exposes the Jakarta Servlet 6.1 status codes and request attributes on its
registered types. Filesystem separator fields keep their runtime values.
[Platform constant metadata](../src/runtime_data/platform-constants.tsv)
· [Jakarta Servlet constant values](https://jakarta.ee/specifications/servlet/6.1/apidocs/constant-values)

The Rust compiler emits JVM monitor instructions for `synchronized` blocks.
It evaluates the monitor expression once and releases the acquired monitor
when control leaves the block, including on a return, loop transfer, or
exception. The same JVM classfiles can run on a JVM or be packaged in a JAR
and converted to Wasm by `javawc-cli`.
[Monitor lowering](../src/java/compiler/emit/body/control.rs)
· [OpenJDK Gen](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/jvm/Gen.java)

`JavaCompiler.run` and `getTask` also lower `assert` statements. The generated
classfiles consult the assertion status of the enclosing top-level type during
class initialization. Interfaces share a synthetic assertion holder within
that type. Disabled assertions skip both expressions. Failed assertions
evaluate the optional detail once and use the corresponding `AssertionError`
constructor.
[Assertion code generation](../src/java/compiler/emit/assertions.rs)
· [The `assert` statement](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.10)

Conditional values support numeric promotion, boxing and unboxing, and
reference targets, including functional interfaces. Method and constructor
arguments participate in overload resolution and evaluate left to right.
Standalone `var` initializers derive a result type from the two operands.
Full intersection-type inference and functional-interface specificity are
in progress.
[Conditional operator](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.25)

The built-in compiler lowers string `+` and `+=` to `StringBuilder` on Java
8 and `StringConcatFactory` on Java 11 and later. A left-associated chain
preserves numeric addition before the first string, evaluates operands once,
and converts references before the next operand is evaluated. Constant
concatenations of supported primitive and string expressions produce interned
literals. Decimal and hexadecimal floating-point literals share the same
rounding code as `Float.parseFloat` and `Double.parseDouble`.
Compound assignments to type variables are in progress.
[String concatenation](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.18.1)

Enhanced `for` supports arrays and `Iterable`. Both evaluate the source
expression once, assign each element to a loop-local binding, and support
labeled `break` and `continue`. Iterable lowering resolves element types from
source declarations, runtime collections, and dependency classfile signatures.
Element assignment handles widening, boxing, and unboxing. `var` and unnamed
bindings follow the selected Java release.
[Compiler loop generation](../src/java/compiler/emit/body/control.rs)
· [Enhanced for specification](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.14.2)
· [OpenJDK Lower](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Lower.java)

Generated classfiles preserve generic type parameters and bounds on classes,
interfaces, records, methods, and constructors in JVM `Signature` attributes.
The compiler uses erased descriptors for JVM calls and fields, inserts
reference casts for specialized member reads, and emits bridge methods for
overrides whose inherited descriptors differ. Full checking of type argument
bounds and capture conversion is in progress.
[Compiler type resolution](../src/java/compiler/resolve/generic_types.rs)
· [JVM signatures](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.9.1)
· [OpenJDK TransTypes](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/TransTypes.java)

Generic method and constructor calls support explicit type arguments and
argument-based inference for supported signatures. The compiler uses
substituted parameter types for overload selection, checks declared bounds
from both source and dependency classfiles, and retains the erased JVM
invocation descriptor. Expanded varargs use the inferred component type
when allocating the argument array. After overload selection, the compiler
uses assignment and return types to refine a generic method's return type,
including calls in array initializers and switch results. A generic method
call used as an argument to a method, constructor, or enum constant is
checked against each candidate's formal parameter type. This includes
explicit `this(...)` and `super(...)` invocations and canonical record
constructors. The compiler emits the selected calls in Java evaluation
order. For ordinary class creation with diamond syntax, the compiler infers
class and constructor type arguments together, then applies the surrounding
assignment, return, or invocation target to the selected constructor. It
reads type parameter bounds from source and dependency classfiles and emits
the erased constructor descriptor. Anonymous class creation,
inference across interdependent arguments, full least upper bounds, and
capture conversion remain in progress.
[Invocation type resolution](../src/java/compiler/resolve/methods/invocation.rs)
· [Nested invocation resolution](../src/java/compiler/resolve/methods/nested.rs)
· [Constructor resolution](../src/java/compiler/resolve/constructors.rs)
· [JLS constructor selection](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.9.3)
· [JLS method invocation](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.12.2)
· [JLS invocation type inference](https://docs.oracle.com/javase/specs/jls/se25/html/jls-18.html#jls-18.5.2)

The Rust compiler can target-type method references in assignments, return
expressions, casts, and invocation arguments. It resolves the functional
interface's abstract method from source or classfile declarations and emits
a `LambdaMetafactory` call site with a typed adapter. Static, bound, unbound,
and qualified superclass references, constructor references, and array
creation and clone references use the same path. Bound reference receivers
are evaluated once and checked for null when the reference is created.
Covariant interface return types can require an `altMetafactory` bridge.
Generic abstract methods and full overload specificity for functional
expressions remain in progress.
[Functional interface resolution](../src/java/compiler/resolve/methods/functional.rs) · [Method reference generation](../src/java/compiler/emit/body/expression/references.rs) · [JLS method references](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.13)

Lambda expressions use the same call sites for expression and block bodies.
The compiler checks explicit and inferred parameter types and return values
against the target method. It captures the initialized locals the body
references, checks that they are final or effectively final, and preserves
the lexical receiver for `this`, `super`, and nested lambdas. Capture analysis
uses the selected Java release's syntax for parameters, including `var` and
unnamed parameters. Full definite assignment and overload inference remain
in progress.
[Lambda generation](../src/java/compiler/emit/body/expression/lambdas.rs) · [JLS lambda expressions](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.27)

The declaration stage registers packages, module descriptors, and top-level
and member types across source files. It records canonical and JVM binary
names and reports duplicate declarations and conflicting package and type
names. Compact source files get file-derived binary names, and their implicit
classes can only be looked up by binary name.
[Declaration entry](../src/java/compiler/enter.rs) · [Java binary names](https://docs.oracle.com/javase/specs/jls/se25/html/jls-13.html#jls-13.1)

The Rust compiler emits member classes, member interfaces, enums, and
records as separate classfiles with their JVM binary names and `InnerClasses`
metadata. This includes implicitly static types such as classes declared
inside interfaces. Starting with Java 11, private access between members of
the same nest uses `NestHost` and `NestMembers`. For Java 8 the compiler emits
synthetic accessors and delegating constructors as needed. An inner member
class stores its enclosing instance and receives it as a hidden constructor
parameter. The compiler follows that reference for implicit outer member
access and qualified `Outer.this`. Qualified `outer.new Inner(...)` evaluates
and checks the qualifier before allocating the object or evaluating its
arguments. The enclosing parameter is also handled in default, delegating,
and qualified superclass constructor calls. Parameterized enclosing types
remain in progress.
[Nesting metadata](../src/java/compiler/emit/nesting.rs) · [Java 8 private access](../src/java/compiler/emit/private_access.rs) · [JVM InnerClasses attribute](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.6)

Named local types are resolved within their block or switch statement group
and get distinct JVM binary names. The `EnclosingMethod` attribute records
the enclosing method or constructor, including its full descriptor. An
ordinary local class can refer to its enclosing method's type parameters
and access the enclosing instance when declared in an instance context.
An ordinary local class can also read definitely assigned final or effectively
final variables and parameters from an enclosing scope. The compiler inlines
constant variables and stores other captured values in synthetic fields.
Constructor calls, delegation, and constructor references pass captured values
as hidden arguments.
[Local type declarations](../src/java/compiler/enter.rs) · [Java scopes](https://docs.oracle.com/javase/specs/jls/se25/html/jls-6.html#jls-6.3) · [JVM EnclosingMethod attribute](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.7)
[Captured locals](../src/java/compiler/emit/body/captures.rs) · [Java inner classes and enclosing instances](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.1.3)

The Rust compiler emits anonymous classes for object creation expressions
and enum constants with class bodies. An anonymous constructor forwards
arguments to the selected superclass constructor, stores captured values,
and runs instance initializers. Checked exceptions from initializers are
checked at the creation site. Qualified creation passes the enclosing
instance required by the superclass. In Java 11 and later, the supported
modes also infer anonymous superclass and superinterface type arguments
from diamond expressions.
[Anonymous constructor generation](../src/java/compiler/emit/anonymous.rs) · [Java anonymous classes](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.9.5)

For `Outer.super` member references, fields are selected from the superclass
and use the enclosing object. Calls from an inner class to superclass
instance methods use a synthetic accessor in the enclosing class so
`invokespecial` selects the superclass method.
Cross-package protected fields and static methods also use accessors in the
enclosing class. `Interface.super` invokes the default through the named
direct superinterface and checks for intervening overrides. The override
check for public `Object` methods follows the selected Java release.
[Superclass field access](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.11.2) · [Qualified super invocation](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.12.3)

The type-name resolver uses source declarations and class and module metadata
from JARs supplied by the compilation task. It handles explicit and on-demand
type imports, static imports of member types, and Java 25 module imports
through transitive requirements and qualified exports. Hierarchy lookup
follows source and binary supertypes, tracks visibility across packages and
modules, and distinguishes a single declaration reached by several paths
from ambiguous inherited names. The compiler reports cycles and invalid
source superclass and interface declarations. Automatic modules, full type
checking, and annotation processing remain in progress.
[Type-name resolver](../src/java/compiler/resolve.rs) · [Java import declarations](https://docs.oracle.com/javase/specs/jls/se25/html/jls-7.html#jls-7.5)

Field binding uses declared and inherited fields from source and dependency
JARs. It handles simple names, typed qualifiers, `super`, and static field
imports. The binding records the declaring class, the class named in a JVM
field reference, access flags, and the erased field descriptor. Erasure uses
the leftmost type parameter bound and retains array dimensions from the type
and declarator. Expression attribution and constant folding remain in progress.
[Field binding](../src/java/compiler/resolve/fields.rs) · [Java symbolic references](https://docs.oracle.com/javase/specs/jls/se25/html/jls-13.html#jls-13.1)

Method binding accepts already typed arguments and searches source and binary
methods in lexical, inherited, and static import scopes. It considers strict
fixed-arity, loose fixed-arity, and variable-arity applicability in that
order. The binding supplies the selected JVM method descriptor and argument
conversions. Generic inference and target typing of poly expressions remain
in progress.
[Method binding](../src/java/compiler/resolve/methods.rs) · [Java overload resolution](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.12.2)

Constructor binding applies the same overload search to the constructors of
the target class for `new`, `this(...)`, `super(...)`, and enum constants. It
accounts for default constructors, canonical and compact record constructors,
and constructor visibility. The JVM descriptor includes the enclosing
instance of an inner member or local class or the implicit enum name and
ordinal. Complete constructor body validation remains in progress.
[Constructor binding](../src/java/compiler/resolve/constructors.rs) · [Java constructor declarations](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.8)

The Rust compiler's `java::compiler::emit::compile` API emits JVM classfiles
from batches of UTF-16 source. It supports classes, interfaces, enums, and records with
superclass calls, constructor delegation, field initialization, local variables,
arithmetic, and fixed-arity and variable-arity calls. Method bodies support `if`, `while`,
`do-while`, basic `for`, short-circuit conditions, and labeled jumps.
Integral, boxed integral, `String`, and enum switch statements support
fallthrough and arrow rules. Switch expressions can produce field and local initializers
and method results, with release checks for arrow rules, `yield`, and
`case null`. The compiler writes JVM stack maps and exception tables for
`throw`, multi-catch, and `finally`. A `finally` block runs on
normal exit and on transfers such as `return`, `break`, `continue`, and `yield`.
It can replace a pending transfer by completing abruptly. Try-with-resources
closes acquired resources in reverse order, skips null resources, and adds
close failures to a pending exception as suppressed exceptions. Existing
resource variables, `var`, and unnamed resources follow the selected release.
[Classfile generation](../src/java/compiler/emit.rs) · [JVM classfile format](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html)

The compiler reads `throws` declarations from source and dependency
classfiles and writes JVM `Exceptions` attributes. It checks checked
exceptions from `throw`, method and constructor calls, and implicit resource
closure against enclosing handlers and declarations. Checks also cover
precise rethrow of effectively final catch parameters and the throws clauses
of lambda and method reference targets. Coverage of platform method
declarations and generic exception inference is in progress.
[Exception analysis](../src/java/compiler/emit/body/exceptions.rs) · [Java exception checking](https://docs.oracle.com/javase/specs/jls/se25/html/jls-11.html#jls-11.2) · [JVM Exceptions attribute](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.5)

Enum emission includes constructor delegation, declaration-order initialization,
and the implicit `values()` and `valueOf(String)` methods. `values()` returns
a fresh array, and enum switch dispatch uses constant names across dependency
reordering. An exhaustive switch expression reports an unmatched constant from
a newer dependency using the exception defined for its Java release.
[Enum classfile generation](../src/java/compiler/emit/enum_class.rs) · [Java enum declarations](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.9)

For Java 17, 21, and 25, the compiler emits the `Record` attribute,
implicit component accessors, canonical and compact constructors, and
`ObjectMethods` bootstrap calls for implicit `equals`, `hashCode`, and
`toString`. It supports variable-arity record components and preserves
explicit implementations of record methods. Propagation of record-component
annotations remains in progress.
[Record classfile generation](../src/java/compiler/emit/record_class.rs) · [Java record declarations](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.10)

The compiler handles type patterns in `instanceof` and scopes bindings through
short-circuit conditions, `if`, and loops. Java 21 and 25 also support guarded
`switch` cases and nested record patterns over source and library records.
Accessor exceptions surface as `MatchException` with the original cause.
Switch exhaustiveness follows non-generic sealed hierarchies from source and
library classfiles, including sealed component types inside record patterns.
Generic hierarchy exhaustiveness remains in progress.
[Pattern matching](../src/java/compiler/emit/body/control/patterns.rs) · [Java patterns](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.30)

The compiler reads and emits `PermittedSubclasses` for Java 17 and later.
Sealed classes and interfaces support explicit `permits` and inference
from direct subtypes in the same source unit. The Wasm linker checks direct
supertypes against their permitted-subclass metadata. The runtime exposes
`Class.isSealed()` and `Class.getPermittedSubclasses()` for archive classes
and classes defined by a Java class loader. The query returns a fresh array
of loadable direct subtypes without initializing them.
[Sealed hierarchy resolution](../src/java/compiler/resolve/sealed.rs) · [JVM permitted-subclass attribute](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.31)

`ClassLoader.defineClass()` resolves the direct superclass and interfaces
through the defining loader before publishing the class. The runtime checks
type kind, package access, final superclasses, and sealed parent permissions.
The loader checks final methods on both archive classes and runtime classes,
including `Object.notify()`. Run `bash tests/compare-runtime.sh --final-override`
to compare the exceptions and messages with the selected OpenJDK release.
[Class definition](../src/wasm/bytecode/resource/defined.rs) · [JVMS class derivation](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.3.5)

Run `bash tests/compare-async-channel-streams.sh` for the
`AsynchronousByteChannel` overloads of `Channels.newInputStream` and
`Channels.newOutputStream`. The adapters wait for the pending operation
after an interrupted wait, restore the interrupt flag on exit and handle
partial writes. The comparison also covers exceptional completion and
close propagation.

Run `bash tests/compare-text-channels.sh` to compare the six
`Channels.newReader` and `Channels.newWriter` overloads, including the
`Charset` variants from Java 11. The runtime uses `InputStreamReader` and
`OutputStreamWriter` as the concrete classes. Through Java 21, a requested
writer capacity below four bytes is raised to four so a multibyte character
can make progress.

Run `bash tests/compare-stream-channels.sh` to compare both
`Channels.newChannel` stream adapters, partial reads, chunked writes,
direct and read-only buffers, file channel identity and close propagation.
Run `bash tests/compare-blocking-adapters.sh` to check cross-thread
interruption during reads and writes, both directly and through a custom
Files provider. The interrupt closes the active adapter and the blocked
operation throws `ClosedByInterruptException` even if its delegate clears
the interrupt status. This covers cooperative guest waits only.

`ByteBuffer.asCharBuffer()` shares heap, direct and file-backed storage
with the source byte buffer. The view retains its original byte order.
Run `bash tests/compare-byte-char-views.sh` to compare reads, writes,
read-only views, compacting and the resulting mapped file.

Run `bash tests/compare-numeric-buffers.sh` to compare `ShortBuffer`,
`FloatBuffer` and `DoubleBuffer` values and views over byte buffers.
The comparison covers NaN and signed zero, mismatch offsets from Java 11
and absolute transfers on supported targets from Java 16. Run
`bash tests/compare-mapped-numeric-views.sh` to check short, int, long,
float and double views backed by a file mapping. Changes through a
writable view are visible through the original buffer.

Run `bash tests/compare-nio-mismatch.sh` to check ByteBuffer equality,
ordering, hashing and text output. The script also compares
`ByteBuffer.mismatch` on Java 11 and later and `Files.mismatch` on Java 12
and later, including unequal lengths and differences across read boundaries.

`File.list` and `File.listFiles` invoke application-defined `FilenameFilter`
and `FileFilter` callbacks within the directory capabilities of the store.
Run `bash tests/compare-file-filters.sh` to compare filtered listings,
object identity, null filters, exceptions and relative paths.

For `print(Object)` and `println(Object)`, `PrintStream` converts the object
to a string before acquiring the stream monitor. For output streams,
Java 8 captures the line separator at construction. Later supported
releases use the startup value. Run `bash tests/compare-print-stream-object.sh`
to compare monitor ownership and line endings with both default and
custom startup properties.

`System.setOut` and `System.setErr` accept Java `PrintStream` instances over
an `OutputStream`. Command output, Java 25 `IO` calls, and exception traces
follow the replacement streams. Print streams support explicit encodings,
automatic flushing, `checkError()`, `printf`, `format`, and the
`Appendable` methods. The `String` and `File` constructors open files through
WASI directory capabilities and validate a supplied charset before changing
the file. `FileOutputStream` supports path-based creation, truncation, and
append through the same WASI file operations.
[Java PrintStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/PrintStream.html)
· [Java FileOutputStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/FileOutputStream.html)

## Formatting and localization

The runtime's `Formatter` writes to an `Appendable` and supports string
builders, print streams, output streams, and files. The `%s` conversion
invokes guest `Formattable.formatTo` with the current sink, locale, flags,
width, and precision. The callback can format recursively or append to the
same output. Date and time conversions remain in progress.
[Java Formatter](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Formatter.html)
· [Java Formattable](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Formattable.html)

Java 25's `java.lang.IO` flushes prompts through the current `System.out`.
The first read creates a shared `BufferedReader` over an `InputStreamReader`
using the current `System.in` and `stdin.encoding`. Subsequent changes to
either setting leave that reader intact. An `IOException` becomes the cause
of an `IOError`. The reader uses `Charset.forName(name, fallback)` with UTF-8
as its fallback. This overload accepts unsupported or malformed names and
returns the supplied fallback, including null. A null name still throws
`IllegalArgumentException`. Run `bash tests/compare-runtime.sh --standard-io`
to compare charset lookup and Java 25 stream handling with OpenJDK.
[Java 25 `IO`](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/IO.html)

Archive classes can extend all six `java.text.spi` providers. Their inherited
`LocaleServiceProvider.isSupportedLocale` removes extensions from both the
requested locale and each entry returned by the provider. A number provider
that omits compact formatting inherits the JDK's unsupported-operation error.
[Provider comparison](../tests/compare-text-spi.sh)

On Java 11 and later, a leading `SPI` in `java.locale.providers` lets text
factories consult providers declared by the deployment through `ServiceLoader`.
The requested locale goes to the first supporting provider that returns a
result. The built-in factory handles the fallback. Java 8 keeps application
class path providers out of this lookup. Provider priorities after CLDR,
parent-locale lookup and combined available-locale lists remain in progress.
[Factory selection comparison](../tests/compare-text-spi-selection.sh)

The Rust runtime computes `BreakIterator` character, word, line, and sentence
boundaries using the selected OpenJDK release's tables and Thai dictionary.
Java 21 and 25 use their respective extended grapheme cluster rules.
`StringCharacterIterator` and custom `CharacterIterator` ranges keep Java's
UTF-16 offsets. Rule-based iterators detect changes to the source even
without a new `setText` call. They use a separate cursor if an iterator
rejects or clamps its end index. Java 21 and 25 grapheme boundaries are
fixed when the text is installed.
[BreakIterator](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/text/BreakIterator.html)

`Collator.getInstance()` and `getInstance(Locale)` use the selected OpenJDK
release's locale rules and weights. The Rust runtime implements comparison
strengths, Unicode decomposition, and collation keys with Java's byte order.
Custom rule strings and element iterators remain in progress.
[Collator](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/text/Collator.html)

The runtime implements `MessageFormat` for positional substitution, quoted
text, decimal number styles, and `choice` patterns with nested arguments.
Pattern offsets and parse positions use UTF-16 code units. The runtime uses
the selected OpenJDK release's decimal patterns and symbols, with the locale
captured when an explicit number subformat is created. Instance formatting,
parsing, and the static convenience method share the same implementation.
[Custom subformats](../tests/fixtures/MessageCustomAttributeProbe.java)
can supply their own attributed iterators. The result preserves guest
attribute keys and values and uses the enclosing argument index for
`MessageFormat.Field.ARGUMENT`. Adjacent equal maps form one run.
Only nonempty custom iterators require a combined `AttributedString`
with one map reference per UTF-16 code unit. Standard format cursors
continue to use compact field spans.
[MessageFormat](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/text/MessageFormat.html)

The runtime supplies the standard `java.util.logging.Level` constants and
numeric and localized level parsing. Standard labels use the selected
OpenJDK release, and user-defined levels can use archive resource bundles.
Named `Logger` instances inherit levels from their parents. They support
filters, mutable `LogRecord` values, and ordered delivery to Java handlers.
The default console handler writes to standard error. `LogManager` can load
properties from a Java input stream, and handlers validate configured encodings.
Logger reconfiguration and file and network handlers remain in progress.
[Level](https://docs.oracle.com/javase/8/docs/api/java/util/logging/Level.html)
· [JUL comparison](../tests/fixtures/JulLoggerProbe.java)

JUL `Formatter` subclasses can localize log messages through the record's
resource bundle and apply `MessageFormat` to positional arguments. Handlers
retain the application formatter object.
[JUL formatter comparison](../tests/fixtures/JulFormatterProbe.java)
· [JUL configuration comparison](../tests/fixtures/JulConfigurationProbe.java)
· [JUL error manager comparison](../tests/fixtures/JulErrorManagerProbe.java)

On Java 21 and 25, the Rust runtime implements the command-line argument
parsing behavior of OpenJDK's tool launcher. It prepends options from the guest
environment, expands argument files through WASI preopens, and preserves literal
`@` arguments. It reads
`InputStream` arguments incrementally and reports Java exceptions for
unmatched quotes and unreadable files.
[javac arguments and environment](https://docs.oracle.com/en/java/javase/25/docs/specs/man/javac.html#environment-variables)

Runtime subclasses of `ResourceBundle` can look up values, fall back to a
parent bundle, and enumerate keys. `ListResourceBundle` builds its lookup
table from the subclass's `getContents()` on first use and retains Java
object references as values. `getBundle(String)` and
`getBundle(String, Locale)` search the caller's archive classpath. The runtime
selects locale candidates, links their parents, and shares cached instances
until eviction. For requests with a script and no country, javawc checks
the current parent chain before reusing a script bundle. The
[regional cache test](../tests/compare-bundle-script-parent.sh) switches
between Serbian and Chinese regions without clearing the javawc cache.
Archive bundles can also supply `.properties` resources.
The explicit `getBundle(String, Locale, ClassLoader)` overload shares the
archive cache when passed the application loader. For other loaders it
caches both hits and misses by loader identity, caller module, base name
and locale. `clearCache(loader)` removes entries for that loader. The
no-argument form clears the calling loader's cache on Java 8 and the
calling module's entries on later profiles.
Run `bash tests/compare-runtime.sh --bundle-loader` to compare delegation,
locale fallback and cache isolation with OpenJDK.

`PropertyResourceBundle` accepts streams and readers. On Java 11 and later,
class initialization captures `java.util.PropertyResourceBundle.encoding`
once per runtime. Later changes leave the decoder unchanged. Java 8 uses
ISO-8859-1 for byte streams. Readers supply decoded characters on all
profiles. Run `bash tests/compare-runtime.sh --bundle-encoding` to compare
initialization through constructors and `Class.forName`.

On Java 11 and later, `getBundle(String, Module)` and
`getBundle(String, Locale, Module)` search the selected deployment module.
A package opened to the caller can supply both class and properties bundles
through these overloads. Loader fallback for properties requires an
unqualified opening. The cache distinguishes the caller from the target
module. Run `bash tests/compare-module-bundles.sh` to compare a pair of
modular JARs with OpenJDK. The test removes both JARs from their original
paths before executing the compiled Wasm.

The classpath overloads of `getBundle` accept `ResourceBundle.Control`.
Built-in controls select classes, properties or both, with optional fallback
to the default locale. Custom controls can supply formats, locale candidates,
fallbacks and bundle instances, and can disable caching via `TTL_DONT_CACHE`.
Run `bash tests/compare-runtime.sh --bundle-control` for examples.

For the Hebrew, Indonesian and Yiddish language codes, Java 8 and 11
look up only the legacy ISO spelling. Starting with Java 17, the default
control tries the alternate spelling within each format before moving
to the next format. This preserves class precedence when only a legacy
class and a modern properties file exist. Run
`bash tests/compare-runtime.sh --bundle-language` to compare direct
`newBundle` calls, custom bundle names and cached lookups.

For lookups with an explicit control, the runtime checks expired entries via
`needsReload`. It renews unchanged bundles, retries expired misses and rebuilds
children when their parent changes. The default policy checks the JAR entry
timestamp or the URL connection's last modification time. A properties reload
disables URL connection caching. The embedded archive retains the contents
selected at compile time.

On the classpath, calls with and without a control share cached hits and
misses for the same loader, base name and locale. A cached class bundle can
therefore satisfy a later properties-only request until eviction. An exact
hit with a valid parent chain skips the format and candidate callbacks.
Run `bash tests/compare-runtime.sh --bundle-cache` to compare these cases
and loader-specific eviction with OpenJDK.

For Java 11 and later, classpath applications can register
`java.util.spi.ResourceBundleControlProvider` implementations in
`META-INF/services`. The system loader creates the providers once. Each
implicit lookup consults them in registration order until one returns a
control. Explicit controls and named-module lookups bypass this selection.
Java 8 ignores control providers registered in application JARs. Loading
Java 8 installed extensions remains unsupported. Run
`bash tests/compare-runtime.sh --bundle-control-provider` to compare the
release profiles.

Named deployment modules can supply a `java.util.spi.ResourceBundleProvider`
through a bundle-specific interface. For example, a consumer of `demo.Messages`
declares `uses demo.spi.MessagesProvider`. A translation module registers its
implementation with `provides`. The loader reuses provider instances across
locale candidates within one search. Run
`bash tests/compare-bundle-providers.sh` to compare a factory, a constructor,
parent lookup, cache eviction and module-local providers with OpenJDK.

A subclass of `AbstractResourceBundleProvider` can override `toBundleName`
to locate bundles in its own module. The default constructor searches for
properties files. The varargs constructor accepts `java.class` and
`java.properties` in the desired search order. The provider returns a fresh
bundle for each direct lookup. `ResourceBundle.getBundle` manages caching
and parent selection. Run `bash tests/compare-abstract-bundles.sh` for
the two-module example.

[Cache entries](../tests/fixtures/BundleSoftProbe.java) hold bundles through the
copying collector's soft references. Reclaimed bundles are reloaded on demand.
A cached miss remains distinct from a reclaimed value. If concurrent or
[recursive factory calls](../tests/fixtures/BundleInitProbe.java) construct
the same candidate, the cooperative scheduler retains the first live value
published to the cache. The comparison also exercises `TTL_DONT_CACHE`.
Concurrent publication across multiple CPUs remains unverified.

Direct lookup of [JDK-internal bundles](../tests/fixtures/BundleInternalProbe.java)
remains incomplete. The reference probe tests eight bundle names from a
classpath application on Java 8, 11, 17, 21 and 25.
[ResourceBundle](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ResourceBundle.html)
· [ListResourceBundle](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ListResourceBundle.html)
· [PropertyResourceBundle](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/PropertyResourceBundle.html)

`Hashtable` uses synchronized WasmGC storage with live map views and legacy
enumerations. It reads and writes Java object streams, including subclass state
and shared references. `Properties` adds default chains, property listings, and text
load and store through streams and readers or writers. It commits entries in
input order as it reads them. The fastxml-backed XML path supports properties DTD
validation, charset selection, and Java stream lifecycle behavior. The separate
`Properties` object-stream format is in progress.
[Hashtable](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Hashtable.html)
· [Properties](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Properties.html)
· [Hashtable object-stream comparison](../tests/fixtures/SerializedHashtablesProbe.java)

The archive runtime provides the reference stream operations used to build
javac's option sets, along with `EnumSet`, `Arrays.asList`, and
`LinkedHashSet` construction and iteration. Enum sets store membership in
WasmGC bit arrays and iterate in declaration order. `Class.getEnumConstants`
returns a fresh array of the concrete enum type. `Arrays.asList` shares the
input array and applies the same run-time store checks as the array.
[EnumSet](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/EnumSet.html)

`HashSet` and `LinkedHashSet` store elements as keys in the runtime hash
maps. They accept initial capacity and load-factor settings, and iterators
detect structural changes. `LinkedHashSet` iterates in insertion order.
On Java 21 and 25, `addFirst` and `addLast` reposition existing elements.
`reversed()` returns a live view whose first element is the backing set's
last element. Calling `reversed()` on the view returns the original set.
Run `bash tests/compare-runtime.sh --linked-set-sequence` to compare end
operations, iterator removal, array conversion, and subclass dispatch.
`HashSet.clone()` and `LinkedHashSet.clone()` rebuild the backing map,
preserving the concrete subclass and sharing the original element references.
`ArrayList.clone()` copies the active array slots and resets the modification
count. Run `bash tests/compare-runtime.sh --collection-clone` for the
[set and list comparison](../tests/fixtures/CollectionCloneProbe.java) and
[tree map comparison](../tests/fixtures/TreeMapCloneProbe.java).
[HashSet](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/HashSet.html)
· [LinkedHashSet](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/LinkedHashSet.html)

The archive runtime stores `HashMap` entries in WasmGC buckets. Lookups use
the key's Java `hashCode()` and `equals()` implementations, with support for
null keys and values, live collection views, and fail-fast iteration.
`LinkedHashMap` adds a doubly linked list of entries for insertion or access
order. Its entries retain their order across bucket resizes, and subclass
overrides of `removeEldestEntry` can evict mappings. For Java 21 and later,
the map also provides live reversed views and the sequenced operations at
both ends. The sequenced map's entry-returning methods expose snapshots.
Cloning preserves the runtime class and shares keys and values. The clone
has independent entries, views, and access order. The copy constructor,
`clone()`, and `putAll` size an unallocated table from the source size
and load factor. An empty source skips entry iteration. Run
`bash tests/compare-runtime.sh --map-clone` for the
[map copy comparison](../tests/fixtures/HashMapCopyProbe.java) and
[map cloning comparison](../tests/fixtures/HashMapCloneProbe.java)

Java object streams round-trip both maps while preserving aliases and
`LinkedHashMap` encounter order.
[LinkedHashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/LinkedHashMap.html)
· [SequencedMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/SequencedMap.html)
· [Map serialization comparison](../tests/fixtures/SerializedHashMapsProbe.java)

`Map.of`, `Map.ofEntries`, and `Map.copyOf` produce read-only maps. A
single entry stores its key and value directly. Larger maps use an open
addressing table of interleaved WasmGC references. The factories reject
nulls and duplicate keys, and entries exposed by the maps are read-only.
`Collections.singletonMap` supports null keys and values. Java object
serialization for these maps is in progress.
[Map](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Map.html)

`IdentityHashMap` uses WasmGC reference equality for keys and values. Iterated
entries write through to the map, array conversions return detached entries,
and entry spliterators and streams expose immutable snapshots. On Java 21
and later, conditional removal and replacement compare value references.
Earlier releases use the corresponding `Map` defaults. Object streams retain
distinct equal keys, shared references, and cycles across Java runtimes.
Both set views use membership in the supplied collection when removing in
bulk.
[IdentityHashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/IdentityHashMap.html)
· [Object-stream comparison](../tests/fixtures/SerializedIdentityMapsProbe.java)

`Collections.emptyList`, `emptySet`, and `emptyMap` return the corresponding
public singleton fields. The empty map shares the empty set for its views.
Empty list and set array conversions preserve the type of the supplied array.
`Collections.addAll` adds each element to the destination collection.
`Collections.frequency` compares the sought object to each element.
`Collections.enumeration` exposes a collection's iterator through
`Enumeration`, and `Collections.list` copies an enumeration in order into a
mutable `ArrayList`.
`Collections.unmodifiableList` and `unmodifiableCollection` wrap existing
collections. The views reflect changes through the original collection,
and their iterators disallow mutation. The list view preserves RandomAccess.
`Collections.unmodifiableMap` exposes live read-only key, value, and entry
views. Array conversions and traversal expose read-only entry objects.
`Collections.newSetFromMap` follows its backing map's membership and order.
On Java 21 and later, `newSequencedSetFromMap` supports operations at both
ends and a reversed view. `Collections.disjoint` follows the selected
collection's membership rules when checking for a common element.
[Collections](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Collections.html)
· [Collection utility comparison](../tests/fixtures/CollectionsUtilityProbe.java)

`Set.of` and `Set.copyOf` build immutable sets on the same hash table.
Colliding entries use chains. Array identity hashes can collide for arrays
of the same length.
[Java HashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/HashMap.html)

The archive runtime provides character output through `BufferedWriter`,
`OutputStreamWriter`, and `PrintWriter`. Stream constructors accept Java
`OutputStream` and `Writer` implementations. Encoding preserves UTF-16 pairs
across writes, and `PrintWriter` records I/O errors for `checkError()`. Servlet
response writers use the same `PrintWriter` methods and retain the response's
charset and buffer handling.

Run `bash tests/compare-array-reader-dispatch.sh` for single-character reads
from `StringReader` and `CharArrayReader` and for the release-specific
`CharArrayReader.read(CharBuffer)` override. The single-character paths
read directly from the backing store.

Run `bash tests/compare-writer-append.sh` to check subsequences and calls
through `Appendable`, `Writer` and `PrintWriter`, including the bridge methods
for covariant return types.

Run `bash tests/compare-print-writer-dispatch.sh` to compare overrides of
`print` and `println`, conversion before locking for `println(Object)`,
and lock release after exceptions with both default and custom separators.

Run `bash tests/compare-buffered-writer.sh` to compare individual UTF-16
code units, string slices and line separators with OpenJDK. A custom
`Writer` can modify the characters it receives without changing the
source string. Run `bash tests/compare-writer-buffer.sh` to check buffer reuse,
locking and exceptions in the default `Writer` methods.

`PrintWriter` accepts paths and `File` objects with the default encoding, a
charset name or a `Charset` instance. The overloads taking a `Charset` are
available on Java 11 and later among the supported targets. `PrintWriter`
and `Formatter` resolve charset names before opening files. Both use the
same buffered output path for application-defined encoders. `PrintWriter`
replaces unmappable characters. `Files.newBufferedWriter` preserves the
encoder's default error reporting.
Run `bash tests/compare-runtime.sh --print-files` to compare stdout and file
bytes for the [file output probe](../tests/fixtures/PrintFileProbe.java) and
[charset overloads](../tests/fixtures/PrintCharsetProbe.java). Use
`bash tests/compare-runtime.sh --print-writer` to check stream output,
formatting and error handling.
[Java PrintWriter](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/PrintWriter.html)

## jdk.unsupported

The Rust runtime supplies compatibility classes for the three packages
exported by this module. The deployment does not link an OpenJDK image.
`com.sun.nio.file` options are enum values. Linux watch registration accepts
sensitivity modifiers and rejects recursive `FILE_TREE` registration.
`DIRECT` is omitted for Java 8.

`sun.misc.Signal` uses Linux guest signal numbers. Each handled `raise`
schedules a separate guest daemon in the system thread group. It captures
the handler and signal object registered at the time of the call. Delivery
uses cooperative scheduling and follows the guest thread's uncaught exception
path. The runtime does not send or intercept host OS signals, coalesce pending
signals or model all of HotSpot's reserved signals.
Run `bash tests/compare-signal-thread.sh` to compare the current JDK with
the corresponding target. Pass target versions as arguments to compare
multiple targets with one reference JDK.

`Unsafe` layout constants describe a 64-bit guest with
compressed references. Application calls to `getUnsafe()` throw
`SecurityException`. The private `theUnsafe` field supports reflective access.
Aligned accesses use the array element type directly. Other numeric views
use little-endian byte offsets into primitive array storage. Instance and
static field offsets are opaque tokens scoped to the singleton. They refer
to the same storage used by ordinary Java field accesses. Reflection rules
still constrain writes to final fields. The runtime supports plain, volatile
and ordered accesses, compare-and-swap, get-and-set and integer addition.
Fences rely on cooperative guest scheduling. These tests do not establish
cross-thread memory ordering.

On Java 8, 11, 17 and 21, [`Unsafe.ensureClassInitialized`](../tests/fixtures/UnsafeInitializeProbe.java)
uses the guest class initializer. `shouldBeInitialized` observes its state
for linked application classes, including initialization in progress and
failed attempts. The query returns false for primitives, arrays and runtime
types without guest initialization state.

`allocateMemory`, `reallocateMemory` and `freeMemory` operate on WasmGC byte
arrays. Guest addresses are checked against live allocations before use.
Each allocation fits in a signed 32-bit length. Java 25 uses a shared arena
per allocation and supports numeric access to live byte-backed arena storage.
`copyMemory` handles overlapping ranges and primitive array storage.
The address space does not expose host pointers. Mapped regions and direct
buffers outside the arena registry are not general-purpose Unsafe addresses.

`park` and `unpark` share permits with `LockSupport`. `getLoadAverage` uses
host OS metrics. `invokeCleaner` detaches the backing of an owning direct
buffer and rejects heap buffers and borrowed views. Outstanding views retain
their storage until collection. Immediate OS unmapping is not guaranteed.

`allocateInstance` initializes linked concrete application classes and
allocates zeroed objects without calling their constructors. Availability
for runtime-defined and platform classes depends on the linked metadata.
The linker partitions allocation targets into ranges of 64 local class
indices. A binary search selects a range and a Wasm branch table selects
the allocator. Missing indices follow the instantiation failure path.
Run `bash tests/compare-unsafe.sh AllocatePages` to compare 193 interleaved
abstract and concrete classes in reverse order, including repeated
allocation, zeroed fields and virtual calls.
Run `bash tests/compare-unsafe.sh` for the array, field, allocation, native
memory and runtime probes. The runtime probe requires Java 11 or newer.
`JAVAWC_TEST_RELEASES="8 11 17 21 25"` compares all guest targets against
the selected reference JVM. The first four probes use Java 8 classfiles.
Run `bash tests/compare-unsafe-foreign.sh` for Java 25 arena interoperability
and `bash tests/compare-unsafe-declarations.sh` for public Unsafe signatures.
`bash tests/check-unsafe-guest-bounds.sh` checks range errors, failed resize
and retired addresses in the guest only. These invalid address cases are
excluded from the OpenJDK comparison.

`sun.reflect.ReflectionFactory` uses linked class metadata for externalization,
serialization hooks, static initializer detection and persistent fields.
For linked application classes, both `newConstructorForSerialization`
overloads can create an instance while bypassing serializable subclass
constructors. Automatic selection uses the first non-serializable superclass
and its accessible no-argument constructor. Explicit selection accepts
ancestor constructors with arguments and preserves the identity of a
constructor declared by the target itself. Generated constructors are
excluded from ordinary reflective lookup. Runtime-defined classes and
platform classes beyond `Object` are outside this path.
The linker groups candidates by target class in a packed table. The
explicit overload compares constructors only within the selected row.
Run `bash tests/compare-serialization-constructor.sh` to compare with OpenJDK.
Add `--rows` to exercise both overloads across 260 subclasses in reverse
order and check that each instance has the requested runtime class.

On the Java 25 target, `defaultReadObjectForSerialization` and
`defaultWriteObjectForSerialization` create typed handles for linked
serializable application classes. They call the guest stream's overridable
`readFields`, `putFields` and `writeFields` methods. Reads stage the values
before updating the receiver. Records, enums, interfaces, arrays,
externalizable classes and classes with unmatched persistent fields return
`null`. The handles do not cover runtime-defined or platform classes.
Run `bash tests/compare-serialization-defaults.sh` with JDK 25 to compare
stream callbacks, field values, exceptions and the virtual class's public
declarations.

Run `bash tests/compare-jdk-unsupported.sh` and
`bash tests/compare-extended-watch.sh` on Linux to compare with OpenJDK.
