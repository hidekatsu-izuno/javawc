# javawc

JavaWC compiles Java applications packaged as JARs and WARs to WebAssembly
with garbage collection (WasmGC). The `javawc-cli` command runs the resulting
modules using embedded Wasmtime and a Java runtime implemented in Rust.

You can keep your existing Maven or Gradle build and use its output as input
to JavaWC. The deployment host needs the JavaWC runtime but no JVM or JDK.

## Features

- Target Java **8, 11, 17, 21 or 25** when reading an archive.
- Run executable JARs directly or compile them once for repeated use.
- Inspect manifests, nested dependencies and multi-release JARs. JavaWC
  recognizes Spring Boot executable JAR and WAR layouts.
- Deploy Servlet applications and static resources from WARs. JavaWC compiles
  supported JSP pages when it builds the Wasm artifact.
- [Export a public static Java method](docs/COMPATIBILITY.md#compile-a-static-method-from-a-binary-archive)
  and invoke it from the CLI.

**Java and Jakarta API support is partial.** An application
can fail to compile or run if it uses an unsupported API. See
[API support](#api-support) for the current scope and known limitations.

## Installation

Build from source with the latest stable Rust toolchain, Cargo, a C toolchain
and OpenSSL development files. On Linux, install `pkg-config` so the build
can locate OpenSSL.

```sh
git clone https://github.com/hidekatsu-izuno/javawc.git
cd javawc
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
```

This puts `javawc-cli` on the path for the current shell. To install it in
Cargo's binary directory instead, run `cargo install --path . --locked`
from the repository root.

## Quick start

If you already have an executable JAR, skip to [Usage](#usage). To build a
sample JAR, save the following as `Hello.java` and use JDK 17 or later.

```java
public class Hello {
    public static void main(String[] args) {
        String name = args.length == 0 ? "world" : args[0];
        System.out.println("Hello, " + name + "!");
    }
}
```

```sh
javac --release 17 -d classes Hello.java
jar --create --file hello.jar --main-class Hello -C classes .
javawc-cli compile --java-version 17 hello.jar -o hello.wasm
javawc-cli run hello.wasm -- JavaWC
```

The application prints the following greeting.

```text
Hello, JavaWC!
```

## Usage

### Inspect and run a JAR

`inspect` reports the archive layout, entry point, classfile versions and
nested libraries. For a direct launch, `run` converts the archive to Wasm
before executing it. Arguments after `--` go to the Java application.

```sh
javawc-cli inspect --java-version 17 app.jar
javawc-cli run --java-version 17 app.jar -- first "two words"
```

JavaWC uses the manifest's `Main-Class` for ordinary JARs and `Start-Class`
for Spring Boot executable archives. Choose the Java version when compiling
or running the archive. The compiled Wasm artifact retains that choice.

### Java assertions

By default, archive conversion strips recognized `javac` assertion checks,
including their condition and detail expressions. This also affects assertions
that class loaders enable or that run during recursive class initialization.
Explicit `throw new AssertionError(...)` statements remain intact.

Use `--keep-assertions` to preserve the checks for runtime selection. This
option alone leaves them disabled under the usual Java defaults.

```sh
javawc-cli compile --keep-assertions app.jar -o app.wasm
javawc-cli run -ea app.wasm
javawc-cli run -ea app.jar
```

When running an archive directly, an enabling switch such as `-ea` also
preserves assertions. A Wasm file marked as stripped must be recompiled
before assertions can be enabled. In `jwc.config.json`, add
`"--keep-assertions"` to the `compile` or `run` argument array.

### Inspect allocation decisions

Use `javawc-cli compile --lifetime-report allocations.json app.jar -o app.wasm`
to record how the compiler handles temporary objects and arrays. The optional
[JSON report](docs/COMPATIBILITY.md#allocation-decisions) contains bytecode
offsets and source lines where available. In `jwc.config.json`, add
`"--lifetime-report", "allocations.json"` to the `compile` array.

### Serve a WAR

```sh
javawc-cli compile --java-version 17 app.war -o web.wasm
javawc-cli serve --addr 127.0.0.1:8080 web.wasm
```

Open <http://127.0.0.1:8080/>. JavaWC serves the application at the root
context. To package a [WASI HTTP component](docs/COMPATIBILITY.md#wasi-http),
add `--wasi-http-component` to `compile`. The component still imports the
JavaWC Servlet runtime.

### Split dependency JARs into separate Wasm files

By default, `compile` writes one Wasm file. Repeat `--split-jar [NAME=]PATTERN`
to place selected dependencies in separate core Wasm modules. Use a JAR
filename or a path shown by `inspect` (add `--resolve-class-path` for manifest
dependencies). Quote patterns containing `*` to prevent shell expansion.

```sh
javawc-cli compile app.jar --split-jar codec.jar -o app.wasm
javawc-cli run app.wasm

javawc-cli compile app.war --split-jar 'vendor=WEB-INF/lib/vendor-*.jar' \
  --split-report deps.json -o web.wasm
javawc-cli serve web.wasm
```

The first command writes `app.wasm` and `app.libs/codec.wasm`. The WAR example
groups all matching JARs in `web.libs/vendor.wasm`. Without a group name,
each match uses its filename without `.jar`. Unmatched patterns, ambiguous
exact names and overlapping selections fail the build. The optional JSON
report lists source paths, SHA-256 digests, function counts and resource
block counts.

Deploy the main file and its sibling `.libs` directory together. Both
`run` and `serve` load the modules automatically. To relocate one, use
`javawc-cli run --module codec=/opt/libs/codec.wasm app.wasm`. JavaWC
checks each module's SHA-256 digest before startup.

JavaWC partitions the linked program's compiled methods and packed resources.
The modules share Java state, type information and classpath resolution.
Build and update them together. The main file retains linkage metadata,
and constants already copied into callers by `javac` stay there. Splitting
does not determine whether a distribution meets a license's terms.
This option is incompatible with `--wasi-http-component`.

### Configure the runtime

Use `--dir HOST::GUEST` to expose a host directory at a guest path.
Pass `-D` for Java system properties and `--env` for environment variables.
These options work with both `run` and `serve`.

```sh
javawc-cli compile --java-version 17 app.jar -o app.wasm
mkdir -p data
javawc-cli run --dir "$PWD/data::/data" -Dapp.home=/data --env APP_MODE=local app.wasm
```

### Save command options in jwc.config.json

Pass `--config FILE` before or after the command to load a trusted file.
JavaWC never loads a file automatically. Each optional section in the
[example configuration](docs/jwc.config.json) holds an array of CLI arguments,
one string per argument. For example, `"run": ["--env", "APP_MODE=local"]`
sets a default environment variable for `run`.

```sh
javawc-cli --config jwc.config.json compile app.jar -o app.wasm
javawc-cli run --config jwc.config.json --env APP_MODE=test app.wasm -- input.txt
```

CLI values override single-value defaults and matching names for `-D`,
`--env`, `--module`, `--allow-process` and guest paths for `--dir`.
Repeatable options such as `--split-jar` accumulate in file order followed by
CLI order. Relative paths use the working directory. Strings receive no shell
expansion. Keep the input file, `--` and application arguments on the CLI.

The configuration only supplies CLI options. JavaWC always returns `null`
from `System.getSecurityManager()`, including for Java 8, 11 and 17.
Setting `java.security.policy` does not import permissions into the CLI.

## API support

Each count shows **matching declarations / reference declarations** in the
runtime's virtual classfiles. A dash means the reference declares no members
in that category. Matching all declarations does not guarantee matching behavior.
See the [comparison tests and known limits](docs/COMPATIBILITY.md).

**Preview APIs** are outside the compatibility target for releases where
they are in preview. The Java 25 inventory includes the final versions of
`java.lang.foreign` and `java.lang.ScopedValue`. This policy leaves the
existing language preview switches unchanged.

**Current exclusions on all Java targets** include `java.applet`, `javax.swing`,
`java.awt.datatransfer`, `java.awt.desktop`, `java.awt.dnd`, `java.awt.event`,
`java.awt.im` and all their subpackages. The Java SE counts exclude these
packages, desktop controls, windowing types and desktop operations on
`Toolkit`, `GraphicsDevice` and `GraphicsConfiguration`.

Headless rendering, image processing, fonts, print output and JavaBeans
remain in scope. See [Headless AWT](docs/COMPATIBILITY.md#headless-awt)
for the boundaries and [the inventory](docs/JAVA_SE_25.md) for counting rules.

The references are [OpenJDK 25](docs/JAVA_SE_25.md) and Jakarta Servlet 6.1, Annotations 3.0,
Dependency Injection 2.0, JSON Processing 2.1 and CDI 4.1. The CDI counts
include the full API. JavaWC targets CDI Lite.

Every registered `jakarta.*` runtime type also accepts its `javax.*` name
by default. Both names resolve to the same class. For additional Jakarta
types in the archive, JavaWC infers aliases unless a legacy class or Java SE
package takes precedence. See [namespace compatibility](docs/COMPATIBILITY.md#jakarta-namespace-compatibility).
Use `--no-javax-to-jakarta` to disable this mapping when compiling or running
an archive. Java SE packages such as `javax.crypto` retain their original names.

<!-- api-support:start -->

| Package | Types | Methods + constructors | Fields | Runtime notes |
|---|---:|---:|---:|---|
| **Java SE 25 total** | 1,773/3,115 | 15,303/27,521 | 2,035/5,429 | 114/157 packages have at least one matching type. |
| **Jakarta total** | 159/318 | 1,022/1,756 | 131/181 | 15/24 packages have at least one matching type. |
| `jakarta.annotation` | 9/9 | 14/14 | 2/2 | Lifecycle callbacks run in the embedded container. |
| `jakarta.annotation.security` | 5/5 | 3/3 | — | Role checks use the deployment's configured realm. |
| `jakarta.annotation.sql` | 2/2 | 19/19 | — |  |
| `jakarta.decorator` | 2/2 | — | — | Concrete decorators on CDI interface injection sites. Supports priority and beans.xml ordering. |
| `jakarta.enterprise.context` | 9/22 | 17/38 | 0/17 | Partial CDI scope support in the WAR runtime. |
| `jakarta.enterprise.inject` | 11/29 | 9/52 | 0/7 | Bean discovery runs at compile time. CDI lifecycle support is partial. |
| `jakarta.enterprise.util` | 1/4 | 0/12 | 0/1 |  |
| `jakarta.inject` | 6/6 | 2/2 | — | The compiler resolves injection points across WAR classes and libraries. |
| `jakarta.json` | 23/23 | 192/192 | 22/22 | The Rust runtime uses `sonic-rs` and preserves JSON number text. |
| `jakarta.json.spi` | 1/1 | 35/35 | 1/1 | The built-in provider can be replaced through `ServiceLoader`. |
| `jakarta.json.stream` | 9/9 | 69/69 | 11/11 | The parser uses `sonic-rs` for JSON values. |
| `jakarta.servlet` | 45/45 | 378/378 | 36/36 | Embedded Servlet 6.1 container for core Wasm and WASI HTTP. JSP pages compile at build time. No scriptlets or tag libraries. |
| `jakarta.servlet.annotation` | 11/11 | 43/43 | 4/4 | Deployment annotations are scanned at compile time. |
| `jakarta.servlet.descriptor` | 3/3 | 17/17 | — |  |
| `jakarta.servlet.http` | 22/22 | 224/224 | 55/55 | The host manages sessions and HTTP transport. TLS uses OpenSSL. |
| `java.awt` | 18/54 | 177/586 | 99/385 | Headless only. `skia-rs` rasterizes transformed paths and glyphs. Image sampling uses the inverse transform. Rotated rectangle clips use per-row polygon coverage. |
| `java.awt.color` | 2/7 | 9/45 | 0/152 |  |
| `java.awt.font` | 4/20 | 42/216 | 5/199 | Physical fonts use `skrifa` outlines and `harfrust` shaping. Text runs use `unicode-bidi` and `icu_segmenter`. |
| `java.awt.geom` | 7/36 | 101/602 | 14/106 | WasmGC stores double-precision transforms. Coordinate arrays are processed in place. |
| `java.awt.image` | 13/54 | 122/774 | 22/86 | In-memory raster operations only. |
| `java.beans` | 20/41 | 128/274 | 3/8 |  |
| `java.io` | 81/86 | 784/833 | 39/89 | Host paths require WASI directory preopens. Object serialization is partial. |
| `java.lang` | 113/128 | 1,208/1,538 | 144/666 | WasmGC objects and cooperative threads. Class loading is partial. |
| `java.lang.annotation` | 11/12 | 14/20 | 15/15 |  |
| `java.lang.classfile` | 34/102 | 111/674 | 0/429 | The runtime uses JavaWC's Rust classfile implementation. |
| `java.lang.classfile.attribute` | 38/55 | 17/246 | 0/16 |  |
| `java.lang.classfile.constantpool` | 5/26 | 5/111 | 0/17 |  |
| `java.lang.constant` | 5/12 | 36/91 | 50/77 | WasmGC stores shared descriptor constants and caches parsed class descriptors. Bootstrap handle constants are missing. |
| `java.lang.foreign` | 22/25 | 228/244 | 17/17 | WasmGC shares seven primitive array types with heap segments and backs direct buffers and arenas. File-backed segments share NIO mappings up to `Integer.MAX_VALUE` bytes. Address loads use the storing scope. `reinterpret` can resolve live explicit and global arena allocations by guest address. Layout VarHandles use the same guest bounds and scope checks. Native calls and GC-triggered cleanup remain unsupported. |
| `java.lang.instrument` | 6/6 | 28/28 | — |  |
| `java.lang.invoke` | 21/25 | 255/279 | 49/52 | Method handles and dynamic linkage are partial. |
| `java.lang.management` | 16/20 | 135/159 | 9/13 | Compilation counters include Wasmtime compilation. |
| `java.lang.module` | 16/19 | 86/136 | 12/12 |  |
| `java.lang.ref` | 7/7 | 22/22 | — |  |
| `java.lang.reflect` | 33/34 | 234/273 | 73/73 | Reflection uses linked metadata and virtual classfiles. Dynamic lookup is partial. |
| `java.lang.runtime` | 1/3 | 21/24 | — |  |
| `java.math` | 4/4 | 121/147 | 28/28 | The Rust host uses OpenSSL BIGNUM for big-number arithmetic. |
| `java.net` | 47/66 | 421/667 | 25/98 | Host sockets and WASI HTTP. |
| `java.net.http` | 22/22 | 162/162 | 7/7 | WASI HTTP 0.2 with a native HTTP/2 transport and OpenSSL for TLS. |
| `java.net.spi` | 5/5 | 10/10 | 4/4 | Service providers are loaded from the application archive. |
| `java.nio` | 14/14 | 359/362 | 2/2 | `ByteBuffer.allocateDirect` uses a WasmGC array. |
| `java.nio.channels` | 49/56 | 207/269 | 3/7 |  |
| `java.nio.channels.spi` | 4/6 | 14/47 | — |  |
| `java.nio.charset` | 12/12 | 84/92 | 14/14 | Selected codecs use `encoding_rs`. |
| `java.nio.charset.spi` | 1/1 | 3/3 | — |  |
| `java.nio.file` | 44/47 | 216/226 | 26/26 | Paths and file store enumeration are scoped to WASI preopens. File monitoring uses Linux inotify. No built-in ZipFS provider. |
| `java.nio.file.attribute` | 19/25 | 61/86 | 9/34 | Native attributes depend on the host filesystem. |
| `java.nio.file.spi` | 2/2 | 33/33 | — |  |
| `java.rmi.server` | 2/27 | 2/114 | 0/12 | Socket factory interfaces only. |
| `java.security` | 65/94 | 326/615 | 8/27 | Platform OpenSSL via the Rust `openssl` crate. The host also handles JKS and PKCS#12. |
| `java.security.cert` | 44/54 | 242/390 | 26/30 | OpenSSL handles X.509 certificate operations. |
| `java.security.interfaces` | 19/19 | 44/44 | 8/8 | OpenSSL-backed keys expose algorithm-specific interfaces and components. Multi-prime RSA generation is pending. |
| `java.security.spec` | 19/35 | 57/146 | 18/26 |  |
| `java.sql` | 45/55 | 1,004/1,055 | 93/189 | JDBC drivers must be supplied separately. Database access is partial. |
| `java.text` | 22/35 | 284/471 | 49/88 |  |
| `java.text.spi` | 6/6 | 21/21 | — | Providers are loaded from the archive. Locale matching ignores extensions. |
| `java.time` | 19/19 | 719/748 | 37/43 |  |
| `java.time.chrono` | 9/21 | 160/375 | 3/17 |  |
| `java.time.format` | 6/8 | 49/107 | 24/34 |  |
| `java.time.temporal` | 15/16 | 111/115 | 51/58 |  |
| `java.time.zone` | 3/6 | 28/62 | 0/3 | The Rust host uses `jiff` with bundled time zone data. |
| `java.util` | 118/134 | 1,806/2,108 | 103/126 | Rust handles Base64 and UUID text. UUID generation uses OpenSSL. XML properties use `fastxml`. |
| `java.util.concurrent` | 68/73 | 905/1,157 | 12/12 | Tasks share the cooperative Java scheduler. |
| `java.util.concurrent.atomic` | 16/16 | 319/319 | — |  |
| `java.util.concurrent.locks` | 11/14 | 114/201 | — |  |
| `java.util.function` | 43/43 | 79/79 | — |  |
| `java.util.jar` | 7/8 | 71/73 | 19/20 | Archive resources are embedded in Wasm. Class resources expose virtual classfiles. |
| `java.util.logging` | 10/17 | 122/184 | 10/18 |  |
| `java.util.prefs` | 8/9 | 54/104 | 3/5 | Per-application memory trees. Listener callbacks are synchronous. No persistent store or XML import/export. |
| `java.util.random` | 7/7 | 86/90 | — | All 13 OpenJDK generators, including Xoroshiro and Xoshiro. Defaults to `L32X64MixRandom`. |
| `java.util.regex` | 4/4 | 72/73 | 9/9 | The Rust host uses `regex` with Java-specific handling. Pattern syntax is partial. |
| `java.util.spi` | 4/10 | 9/33 | — |  |
| `java.util.stream` | 16/21 | 269/297 | 3/3 | Parallel execution is partial. |
| `java.util.zip` | 20/21 | 203/210 | 25/30 | DEFLATE uses `zlib-rs`. |
| `javax.annotation.processing` | 2/13 | 4/54 | 0/1 |  |
| `javax.crypto` | 9/35 | 58/253 | 8/9 | Platform OpenSSL via the Rust `openssl` crate. |
| `javax.crypto.interfaces` | 4/4 | 8/8 | 3/3 | Runtime DH keys use OpenSSL key handles. PBKDF2 uses the platform OpenSSL implementation. |
| `javax.crypto.spec` | 9/22 | 41/97 | 0/4 |  |
| `javax.imageio` | 7/11 | 81/273 | 4/61 | `skia-rs-codec` provides PNG, JPEG, BMP and WBMP read/write and GIF decoding. A Rust adapter handles classic TIFF on Java 11 and later profiles. Explicit cache directories must be preopened. |
| `javax.imageio.plugins.bmp` | 1/1 | 4/4 | — | BMP write parameters are stored in WasmGC. The default writer uses the 24-bit skia-rs-codec path. |
| `javax.imageio.plugins.jpeg` | 4/4 | 28/28 | 8/8 | JPEG tables and parameters live in WasmGC. The default skia-rs-codec encoder does not consume custom tables. |
| `javax.imageio.plugins.tiff` | 12/12 | 80/84 | 392/392 | Rust handles classic TIFF strips on Skia raster images. The metadata API is separate from pixel decoding. |
| `javax.lang.model` | 3/3 | 15/15 | 26/26 |  |
| `javax.lang.model.element` | 29/29 | 143/143 | 44/44 |  |
| `javax.lang.model.type` | 18/18 | 48/48 | 22/22 |  |
| `javax.lang.model.util` | 50/50 | 262/262 | 9/9 | Visitors dispatch to archive-defined methods through the runtime language model. |
| `javax.management` | 44/73 | 197/477 | 5/31 |  |
| `javax.naming` | 13/41 | 105/273 | 24/36 | Provider lookup is partial. |
| `javax.naming.spi` | 1/12 | 1/32 | 0/3 |  |
| `javax.net` | 2/2 | 6/13 | — |  |
| `javax.net.ssl` | 30/43 | 218/313 | 0/12 | TLS uses platform OpenSSL through `openssl` and `tokio-openssl`. |
| `javax.rmi.ssl` | 2/2 | 13/13 | — | Uses OpenSSL-backed TLS sockets. The listener is an SSLServerSocket. |
| `javax.security.auth` | 2/8 | 4/41 | — |  |
| `javax.security.auth.x500` | 1/2 | 8/18 | 3/3 |  |
| `javax.sql` | 12/19 | 55/198 | — |  |
| `javax.tools` | 17/24 | 95/150 | 26/32 | The built-in compiler is a partial Rust implementation. No linked javac. |
| `javax.transaction.xa` | 2/3 | 13/16 | 13/39 |  |
| `javax.xml` | 1/1 | — | 16/16 |  |
| `javax.xml.catalog` | 8/8 | 26/26 | 7/7 | Uses `fastxml` for OASIS catalogs. File access follows the guest directory grants. Catalog chains are limited to 64 levels. |
| `javax.xml.crypto` | 10/15 | 24/65 | 4/4 |  |
| `javax.xml.crypto.dom` | 2/3 | 8/22 | — |  |
| `javax.xml.crypto.dsig` | 12/18 | 44/98 | 55/58 | The Rust host uses OpenSSL for XML signatures. |
| `javax.xml.crypto.dsig.dom` | 2/2 | 12/12 | — |  |
| `javax.xml.crypto.dsig.keyinfo` | 6/8 | 18/35 | 5/6 |  |
| `javax.xml.crypto.dsig.spec` | 4/12 | 0/21 | 0/4 |  |
| `javax.xml.datatype` | 6/6 | 98/98 | 38/38 | Rust calendar and duration arithmetic uses checked, fixed-width integers. Custom provider discovery and arbitrary-precision arithmetic are incomplete. |
| `javax.xml.namespace` | 2/2 | 13/13 | — |  |
| `javax.xml.parsers` | 6/6 | 48/90 | — | The Rust host builds DOM trees and drives SAX callbacks from `fastxml` events. |
| `javax.xml.stream` | 9/15 | 121/197 | 0/27 | The input cursor and event reader use `fastxml`. |
| `javax.xml.stream.events` | 14/14 | 59/59 | — | Snapshots from the `fastxml` cursor. |
| `javax.xml.stream.util` | 1/4 | 1/66 | — |  |
| `javax.xml.transform` | 12/12 | 67/73 | 12/12 | XSLT stylesheets are unsupported. |
| `javax.xml.transform.dom` | 3/3 | 20/20 | 2/2 |  |
| `javax.xml.transform.sax` | 5/5 | 33/33 | 4/4 |  |
| `javax.xml.transform.stax` | 2/2 | 13/13 | 2/2 |  |
| `javax.xml.transform.stream` | 2/2 | 29/29 | 2/2 |  |
| `javax.xml.validation` | 3/7 | 16/56 | — | Validators share a local XSD compiled by `fastxml`. Inputs are buffered. No external schema retrieval. |
| `javax.xml.xpath` | 14/14 | 60/60 | 14/14 | Uses `fastxml` to compile expressions and evaluate current DOM snapshots. Node results reuse Java DOM wrappers. Custom variables and extension functions are pending. Operator limits approximate JDK counting. |
| `org.ietf.jgss` | 8/8 | 115/115 | 35/35 | DER OIDs and Kerberos principal name tokens use Rust. Credential acquisition and authenticated message protection are pending. |
| `org.w3c.dom` | 18/29 | 122/177 | 36/48 | The runtime stores a mutable tree in a Rust arena populated by `fastxml`. |
| `org.w3c.dom.bootstrap` | 1/1 | 4/4 | 1/1 | Built-in feature lookup and explicitly registered sources. |
| `org.w3c.dom.events` | 8/8 | 36/36 | 8/8 | Explicit event dispatch with capture, target and bubble phases. Automatic mutation notifications are pending. |
| `org.w3c.dom.ls` | 11/11 | 46/56 | 14/14 | Synchronous parsing and serialization through strings, readers, writers and byte streams. |
| `org.w3c.dom.ranges` | 3/3 | 20/26 | 7/7 | Selection, boundaries, cloning and text. Live updates during edits are incomplete. |
| `org.w3c.dom.traversal` | 4/4 | 23/23 | 16/16 | Iterators and tree walkers support Java filters. Cursor repair after removal is incomplete. |
| `org.w3c.dom.views` | 2/2 | 2/2 | — | Applications can implement both view interfaces. |
| `org.xml.sax` | 13/17 | 82/122 | — | The runtime streams `fastxml` events to Java handlers. |
| `org.xml.sax.ext` | 4/8 | 28/55 | — |  |
| `org.xml.sax.helpers` | 1/10 | 18/160 | 0/2 |  |

<details>
<summary>Packages with no matching declarations (52)</summary>

| Package | Types | Methods + constructors | Fields | Runtime notes |
|---|---:|---:|---:|---|
| `jakarta.enterprise.context.control` | 0/2 | 0/2 | — |  |
| `jakarta.enterprise.context.spi` | 0/4 | 0/9 | — |  |
| `jakarta.enterprise.event` | 0/10 | 0/27 | 0/7 |  |
| `jakarta.enterprise.inject.build.compatible.spi` | 0/36 | 0/270 | — |  |
| `jakarta.enterprise.inject.literal` | 0/4 | 0/5 | 0/4 |  |
| `jakarta.enterprise.inject.se` | 0/2 | 0/22 | — |  |
| `jakarta.enterprise.inject.spi` | 0/54 | 0/213 | 0/14 |  |
| `jakarta.enterprise.inject.spi.configurator` | 0/11 | 0/106 | — |  |
| `jakarta.enterprise.invoke` | 0/2 | 0/4 | — |  |
| `java.awt.image.renderable` | 0/7 | 0/98 | 0/3 |  |
| `java.awt.print` | 0/10 | 0/68 | 0/6 |  |
| `java.beans.beancontext` | 0/23 | 0/168 | 0/20 |  |
| `java.lang.classfile.instruction` | 0/37 | 0/125 | 0/9 |  |
| `java.rmi` | 0/20 | 0/42 | 0/1 |  |
| `java.rmi.dgc` | 0/3 | 0/10 | — |  |
| `java.rmi.registry` | 0/3 | 0/14 | 0/1 |  |
| `javax.accessibility` | 0/28 | 0/186 | 0/163 |  |
| `javax.imageio.event` | 0/5 | 0/24 | — |  |
| `javax.imageio.metadata` | 0/6 | 0/165 | 0/31 |  |
| `javax.imageio.spi` | 0/11 | 0/81 | 0/24 |  |
| `javax.imageio.stream` | 0/11 | 0/205 | 0/4 |  |
| `javax.management.loading` | 0/3 | 0/6 | — |  |
| `javax.management.modelmbean` | 0/12 | 0/125 | — |  |
| `javax.management.monitor` | 0/10 | 0/129 | 0/21 |  |
| `javax.management.openmbean` | 0/25 | 0/212 | 0/16 |  |
| `javax.management.relation` | 0/27 | 0/223 | 0/14 |  |
| `javax.management.remote` | 0/18 | 0/75 | 0/13 |  |
| `javax.management.remote.rmi` | 0/9 | 0/137 | 0/5 |  |
| `javax.management.timer` | 0/3 | 0/54 | 0/5 |  |
| `javax.naming.directory` | 0/18 | 0/165 | 0/10 |  |
| `javax.naming.event` | 0/7 | 0/24 | 0/11 |  |
| `javax.naming.ldap` | 0/22 | 0/118 | 0/13 |  |
| `javax.naming.ldap.spi` | 0/2 | 0/5 | — |  |
| `javax.print` | 0/25 | 0/90 | 0/78 |  |
| `javax.print.attribute` | 0/26 | 0/139 | 0/4 |  |
| `javax.print.attribute.standard` | 0/77 | 0/338 | 0/339 |  |
| `javax.print.event` | 0/8 | 0/26 | 0/6 |  |
| `javax.script` | 0/12 | 0/119 | 0/15 |  |
| `javax.security.auth.callback` | 0/10 | 0/47 | 0/14 |  |
| `javax.security.auth.kerberos` | 0/8 | 0/91 | 0/7 |  |
| `javax.security.auth.login` | 0/15 | 0/45 | 0/4 |  |
| `javax.security.auth.spi` | 0/1 | 0/5 | — |  |
| `javax.security.cert` | 0/7 | 0/32 | — |  |
| `javax.security.sasl` | 0/10 | 0/43 | 0/14 |  |
| `javax.sound` | 0/1 | 0/6 | — |  |
| `javax.sound.midi` | 0/28 | 0/223 | 0/48 |  |
| `javax.sound.midi.spi` | 0/4 | 0/22 | — |  |
| `javax.sound.sampled` | 0/34 | 0/219 | 0/45 |  |
| `javax.sound.sampled.spi` | 0/4 | 0/29 | — |  |
| `javax.sql.rowset` | 0/12 | 0/270 | 0/15 |  |
| `javax.sql.rowset.serial` | 0/10 | 0/135 | — |  |
| `javax.sql.rowset.spi` | 0/8 | 0/38 | 0/18 |  |

</details>

<!-- api-support:end -->

## Testing

Run the Rust tests from the repository root. The Java comparison scripts
also require a JDK. Use JDK 25 for the declaration inventory.

```sh
cargo test --locked
cargo build --locked --bin javawc-cli
bash tests/compare-runtime.sh --checksums
bash tests/compare-java-se.sh
```

To refresh both the package counts above and `docs/JAVA_SE_25.md`, run
`python3 tests/update-api-support.py` with JDK 25 and the reference API JARs
in the [local Maven repository](tests/compare-jakarta-api.sh). Set `CDI_API_JAR`
to use a separate CDI 4.1.0 JAR. The script preserves runtime notes by package.

## Documentation

- [Compatibility notes and comparison tests](docs/COMPATIBILITY.md)
- [Java SE 25 coverage by module and package](docs/JAVA_SE_25.md)
- [Implementation plan and optimization notes (Japanese)](docs/PLAN.md)

## License

JavaWC is licensed under the **GNU General Public License, version 2 only,
with the Classpath Exception**. See [LICENSE](LICENSE) for the full license
and exception text.

**SPDX license identifier**
`GPL-2.0-only WITH Classpath-exception-2.0`
