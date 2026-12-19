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

For JAR input, `javawc-cli compile`, `native` and `run` normally require a non-empty
`Main-Class` in `META-INF/MANIFEST.MF`, including when using `--entry`.
The [explicit AWT and Applet entry options](#serve-an-awt-application-or-applet)
on `compile` also accept plain JARs without that attribute.
The Rust compiler API applies the same rule to archives identified as JARs.
Spring Boot JARs need the launcher in `Main-Class` and select the application
using `Start-Class` or the configured `loader.main`. You can still inspect
library JARs without a main class. Choose the Java version when compiling
or running the archive. The compiled Wasm artifact retains that choice.

Use `-Djdk.util.jar.version=N` with `inspect`, `compile` or `run` on an archive
to limit multi-release JAR entries while keeping the selected Java target.
For example, the following command uses Java 25 and selects entries up to
version 17. The chosen classes and resources are fixed in the Wasm output.

```sh
javawc-cli compile --java-version 25 -Djdk.util.jar.version=17 app.jar -o app.wasm
```

For the standard JAR loader, `-Djdk.util.jar.enableMultiRelease=false`
selects the base entries. Java 8 always uses the base entries.

For Spring Boot `PropertiesLauncher`, `compile` accepts `-Dloader.home`,
`-Dloader.config.name`, `-Dloader.config.location`, `-Dloader.path` and
`-Dloader.main` to select the settings, class path and entry point.
Use `-Dloader.args` and `-Dloader.system` to set startup defaults.
For example, to load settings from a local JAR, use an absolute file URL.

```sh
javawc-cli compile '-Dloader.config.location=jar:file:///opt/app/settings.jar!/prod.properties' app.jar -o app.wasm
javawc-cli run app.wasm
```

The Wasm artifact includes the selected properties and these explicit
`loader.*` values, including any paths they contain. Keep secrets out of
these inputs and supply runtime values through placeholders. Runtime
`-D` options override the property defaults. Changing the linked entry
point, configuration file or class path requires recompilation.

To select a custom system class loader, pass its binary name when compiling
or running the archive. The loader needs a public constructor taking a
`ClassLoader`. The Wasm command retains this selection.

```sh
javawc-cli compile -Djava.system.class.loader=example.AppLoader app.jar -o app.wasm
javawc-cli run app.wasm
```

### Build a single native executable

`native` compiles a JAR or WAR ahead of time for the build host and links
the application with a release build of the JavaWC runtime. Build from a
trusted JavaWC checkout with the Rust toolchain, linker and cached Cargo
dependencies available. The CLI uses the source directory it was built from
and runs Cargo offline. The first build compiles the runtime library.
Subsequent builds reuse it while the sources and build settings stay the same.

```sh
javawc-cli native --java-version 17 app.jar -o app \
  --keep-class 'com.example.plugins.**' --keep-class 'com.example.Factory'
./app first "two words"

javawc-cli native --java-version 17 app.war -o web
./web --listen 127.0.0.1:8080 --context-path /demo
```

Without `-o`, the output uses the archive name with the platform's executable
extension. A command passes all arguments to Java and returns its exit status.
An ordinary Servlet WAR starts an HTTP server (default `0.0.0.0:8080`).
As with `compile`, a WAR with a main class uses the command entry point unless
you select a Servlet with `--servlet CLASS`.

Use repeatable `--keep-class` options for classes looked up by name at run
time. Patterns match the entire Java binary name, including `$` for nested
classes. A single `*` stays within one name segment. A whole `**` segment
can span subpackages. Quote patterns to prevent shell expansion. An invalid
pattern or a pattern matching no class fails the build. A trusted
`--config` file can supply defaults in its `"native"` array.

The executable embeds the AOT code and resources. It runs without JavaWC,
a JVM, the original archive, external Wasm files or an AOT cache. Use a
compatible OS, CPU and system libraries. JavaWC links the archive services
needed by the application's imports as groups, along with shared host code.
The build reports the selected host. An `archive` command initializes just
the Java archive runtime. It can use arguments, standard output and exit
codes without setting up WASI. Commands importing system functions, reading
standard input or accessing an inherited socket use the `system` host.
HTTP deployments use the `servlet` host.
There is no runtime Wasm compiler. New class definitions at run time,
split modules, standalone method exports and WASI HTTP component output
are unsupported in this mode.

### Java 8 installed extensions

Pass `-Djava.ext.dirs=PATHS` to `compile` or to `run` with a Java 8 archive.
Use the host path separator between directories. JavaWC searches the listed
directories in order, sorting archive filenames within each directory. The
extension loader precedes the application loader. Only extension providers
are visible to `ServiceLoader.loadInstalled`.

```sh
javawc-cli compile --java-version 8 -Djava.ext.dirs=./extensions app.jar -o app.wasm
javawc-cli run app.wasm
```

The compiler includes the selected archives in the deployment. Running the
compiled Wasm does not rescan these directories. JavaWC does not import
extensions from the build host's JDK automatically.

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

### OpenTelemetry API selection

JavaWC uses the application's OpenTelemetry classes by default. To give the
[bundled API](docs/COMPATIBILITY.md#local-jmx-and-opentelemetry) priority
for matching class names, enable it when converting a JAR or WAR.

```sh
javawc-cli compile --enable-opentelemetry app.war -o app.wasm
javawc-cli run --enable-opentelemetry app.jar
```

The same switches work in the `compile` and `run` arrays of `jwc.config.json`.
Use `--disable-opentelemetry` to override an enabled default. Recompile an
existing Wasm artifact to change providers. The bundled API does not export
telemetry.

### Inspect allocation decisions

Use `javawc-cli compile --lifetime-report allocations.json app.jar -o app.wasm`
to record how the compiler handles temporary objects and arrays. The optional
[JSON report](docs/COMPATIBILITY.md#allocation-decisions) contains bytecode
offsets and source lines where available. In `jwc.config.json`, add
`"--lifetime-report", "allocations.json"` to the `compile` array.

### Serve a WAR

```sh
javawc-cli compile --java-version 17 app.war -o web.wasm
javawc-cli serve --listen 127.0.0.1:8080 web.wasm
```

Open <http://127.0.0.1:8080/>. JavaWC serves the application at the root
context. Both `serve` and native servers accept `--listen HOST:PORT` and
`--listen=HOST:PORT`. Update older scripts and the `serve` array in
`jwc.config.json` to use `--listen` in place of `--addr`.

To package a [WASI HTTP component](docs/COMPATIBILITY.md#wasi-http),
add `--wasi-http-component` to `compile`. The component still imports the
JavaWC Servlet runtime.

For a WAR, `serve --max-locales 5 web.wasm` sets the request locale limit
to five. The default is ten. Use `-1` to remove the limit. Both core Wasm
and WASI HTTP component deployments support this setting.

### Serve an AWT application or Applet

The experimental browser display takes a plain JAR. To build the fifteen
examples from this checkout, use a JDK that supports `--release 8`.

```sh
mkdir -p target/browser-example
javac --release 8 -d target/browser-example tests/fixtures/Browser*.java
jar cf sample.jar -C target/browser-example .
```

Choose one class at compile time using its Java binary name. Both options
accept a space or an equals sign before the name.

```sh
javawc-cli compile --main-class=demo.BrowserMain sample.jar -o main.wasm
javawc-cli serve --listen 127.0.0.1:8080 main.wasm
```

Use `--main-class=demo.BrowserControls` to try a GridLayout with radio
buttons, single and multiple selection, a text area and a scrollbar.
For menus and dialogs, compile the following example. Open **File** to
toggle **Options → Preview** or choose **Apply**. The confirmation dialog
also opens with Ctrl+S or Command+S. **Inspect** opens a modeless dialog.

```sh
javawc-cli compile --main-class=demo.BrowserMenus sample.jar -o menus.wasm
javawc-cli serve menus.wasm
```

Use `--main-class=demo.BrowserFrames` to open **Editor** and **Tools** on
the same page. Right-click **Options** to open a popup. Close **Tools**
and select **Show tools** in **Editor** to reopen it.

For a CardLayout with a scrollable document, compile
`--main-class=demo.BrowserCards`. Select **Next** and **Back** to change
cards. **Jump** selects the document by name and sets its scroll position.

Try the GridBagLayout form with `--main-class=demo.BrowserGridBag`.
Enter a name and select **Resize**. The second column receives twice as
much of the extra width as the first, and the button moves to the left.

In `--main-class=demo.BrowserDirection`, select **Switch** to alternate
between a narrow left-to-right form and a wider right-to-left form.
The **Start** label follows the writing direction. **West** stays on the left.
After each switch, the frame title shows the previous grid’s first cell
size, origin and leftmost column index, followed by the position and size
of **Alpha**. The Java listener reads these values before resizing the frame.

In `--main-class=demo.BrowserComponentEvents`, the first layout produces
**size move**. Select **Change** repeatedly to resize and move the text
field, hide it, show it and finally remove its component listener.

In `--main-class=demo.BrowserFocus`, press Tab to move from **First**
to **Last**. The **Skip** field has `setFocusable(false)`. Select **Move**
to move **First** into another panel and return focus to it. The log
shows additions (+) and removals (-) for the left (L) and right (R) panels.
After the move, a Java focus traversal policy keeps Tab moving from
**First** to **Last** to **Move**. Shift+Tab reverses this order.
Select **Move** again to restore browser navigation.

In `--main-class=demo.BrowserStyles`, hover over **JavaWC** to see its
hand cursor. Select **Measure** to read the label’s text width and font
height in CSS pixels. Select it again to clear the overrides and restore
the cursor inherited from the frame.

In `--main-class=demo.BrowserActions`, toggle **Notify** to see accessible
state changes. Select **Preset** to select **Three**, raise **Level** to
90 and activate **Apply** through the Java Accessibility API.

In `--main-class=demo.BrowserText`, edit **Title** and press Enter to see
the selected text and caret position. Select part of the read-only
**Notes** field and click **Inspect notes** to report that selection
and select the entire title from Java.

In `--main-class=demo.BrowserMenuAccess`, click **Trigger** to invoke
**File > Save** through `MenuItem`'s `AccessibleAction` and verify the
accessible roles, states, and hierarchy of frames, dialogs, scroll panes,
choices, and menus.

In `--main-class=demo.BrowserPaintWheel`, use **Toggle**, **Clear**, and
**Noop** to exercise dirty-rectangle canvas patch updates, and scroll over
the **Board** canvas to send `MouseWheelEvent` callbacks.

For an Applet, use its class in place of a main method.

```sh
javawc-cli compile --applet-class=demo.BrowserApplet sample.jar -o applet.wasm
javawc-cli serve applet.wasm
```

The sample sets the applet’s accessible name to **Counter**. The browser
exposes it as a named region containing the **Count** button and result.

Open <http://127.0.0.1:8080/>. One browser tab at a time can connect.
Each connection starts a fresh Java instance. Standard controls use HTML
and custom painting uses Canvas. The browser display defaults to loopback
and has no authentication or TLS. See [browser support and limitations](docs/COMPATIBILITY.md#browser-display).

`javawc-cli run main.wasm -- argument` invokes the same main method in
headless mode. Creating a frame or applet in this mode raises
`HeadlessException`. No native desktop window opens.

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

### Run Wasm from Java

The built-in `javax.script` engine accepts WAT through `eval` and `compile`
with a `String` or `Reader`. Look it up by name or extension `wasm`, or by
MIME type `application/wasm`. Explicit registrations and archive providers
take precedence.

```java
ScriptEngine engine = new ScriptEngineManager().getEngineByName("wasm");
Invocable calls = (Invocable) engine;
engine.eval("(module (func (export \"answer\") (result i32) i32.const 42))");
System.out.println(calls.invokeFunction("answer")); // 42

try (InputStream in = Main.class.getResourceAsStream("/counter.wasm")) {
    CompiledScript counter = (CompiledScript) calls.invokeMethod(in, "compile");
    engine.put("step", 3);
    counter.eval();
    System.out.println(calls.invokeFunction("next"));
}
((AutoCloseable) engine).close();
```

For binary input, pass a `byte[]` or `InputStream` to the engine-specific
`invokeMethod(source, "compile")` or `invokeMethod(source, "eval")` operation.
The caller owns the stream. Each successful evaluation returns `null` and
installs a fresh instance on that engine. A failed evaluation leaves the
previous instance in place. Calls share state until the next evaluation or
`close()`. Closing releases the active instance reference. Compiled scripts
remain reusable and the GC reclaims unreachable handles.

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

### Headless printing and sound

Set the host environment variable `JAVAWC_IPP_URI` to expose one printer to
the application. Printing is disabled by default. The following example
allows the application to submit jobs to the specified printer.

```sh
JAVAWC_IPP_URI=ipps://printer.example.org/ipp/print javawc-cli run app.wasm
```

The audio runtime models a machine with no mixers. File and MIDI data
processing works without a sound card. See [printing and sound](docs/COMPATIBILITY.md#headless-printing-and-sound)
for limits and comparison tests.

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

**Current exclusions from the Java SE inventory** include `javax.swing`,
`java.awt.datatransfer`, `java.awt.desktop`, `java.awt.dnd`, `java.awt.event`,
`java.awt.im` and all their subpackages. The Java SE counts exclude these
packages, desktop controls, windowing types and desktop operations on
`Toolkit`, `GraphicsDevice` and `GraphicsConfiguration`.

The inventory includes [RMI](docs/COMPATIBILITY.md#rmi). JavaWC supports local
RMI identifiers, leases, exceptions, explicit and dynamic stubs,
`MarshalledObject`, `javax.rmi.ssl` socket factories, local JMX server management, and
[OpenTelemetry context, W3C propagation, no-op metrics and logs](docs/COMPATIBILITY.md#local-jmx-and-opentelemetry).
JRMP clients can manage registry references and call external services through
remote interfaces packaged with the client. Clients can pass existing service
proxies as arguments and receive them in return values. Wasmtime builds multi-interface
proxies on demand. Remote JMX and telemetry export remain pending.

Browser-mode AWT and Applet display is outside these headless counts.
Headless rendering, image processing, fonts, print output and JavaBeans
remain in scope. See [Headless AWT](docs/COMPATIBILITY.md#headless-awt)
for the boundaries and [the inventory](docs/JAVA_SE_25.md) for counting rules.

The references are [OpenJDK 25](docs/JAVA_SE_25.md) and Jakarta Servlet 6.1, Annotations 3.0,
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
package takes precedence. See [namespace compatibility](docs/COMPATIBILITY.md#jakarta-namespace-compatibility).
Use `--no-javax-to-jakarta` to disable this mapping when compiling or running
an archive. Java SE packages such as `javax.crypto` retain their original names.

### Java SE and Jakarta packages

<!-- api-support:start -->

| Package | Types | Methods + constructors | Fields | Runtime notes |
|---|---:|---:|---:|---|
| **Java SE 25 total** | 2,835/3,120 | 23,846/27,569 | 4,518/5,429 | 158/158 packages have at least one matching type. |
| **Jakarta total** | 862/905 | 4,311/4,797 | 449/543 | 63/63 packages have at least one matching type. |
| `jakarta.annotation` | 9/9 | 14/14 | 2/2 | Lifecycle callbacks run in the embedded container. |
| `jakarta.annotation.security` | 5/5 | 3/3 | — | Role checks use the deployment's configured realm. |
| `jakarta.annotation.sql` | 2/2 | 19/19 | — |  |
| `jakarta.decorator` | 2/2 | — | — | Concrete decorators on CDI interface injection sites. Injection and `BeanManager.resolveDecorators` share priority and `beans.xml` ordering. |
| `jakarta.el` | 35/36 | 216/227 | — | `ELManager`, `StandardELContext`, imports, bean names and properties, static fields, listeners, lambda expressions, type converters, method metadata, exceptions, and array, list, map, Optional, record, resource bundle and composite resolvers. JSP compilation folds constant expressions. The runtime factory supports type coercion and object literals. Dynamic parsing and standalone ELProcessor evaluation remain pending. |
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
| `jakarta.servlet` | 45/45 | 378/378 | 36/36 | Embedded Servlet 6.1 container for core Wasm and WASI HTTP. Static files and context lookups share 1,021 default MIME mappings. JSP pages compile at build time with EL collection literals, assignments, immediate and stored lambdas, JSTL `c:out`, nested `c:if` and `c:choose`, and 16 JSTL functions, including array joins and collection lengths. Scriptlets and custom tags have partial support. |
| `jakarta.servlet.annotation` | 11/11 | 43/43 | 4/4 | Deployment annotations are scanned at compile time. |
| `jakarta.servlet.descriptor` | 3/3 | 17/17 | — |  |
| `jakarta.servlet.http` | 22/22 | 224/224 | 55/55 | The host manages sessions and HTTP transport. TLS uses OpenSSL. WARs support [Tomcat context settings](docs/COMPATIBILITY.md#tomcat-context-settings) for redirects and session cookies. |
| `jakarta.servlet.jsp` | 12/12 | 94/94 | 18/18 | JSP pages compile at build time. The runtime provides a per-deployment factory, scoped page contexts and UTF-16 output buffers. [JSP runtime limits](docs/COMPATIBILITY.md#jsp-runtime-factory) |
| `jakarta.servlet.jsp.el` | 4/4 | 24/24 | — | Generated pages share live implicit maps with custom tags. [Resolver limits](docs/COMPATIBILITY.md#jsp-runtime-factory) |
| `jakarta.servlet.jsp.jstl.core` | 8/8 | 70/70 | 21/21 | Deferred loop values delegate indexed access to EL and retain cursors for iteration. |
| `jakarta.servlet.jsp.jstl.fmt` | 2/2 | 10/10 | — | LocaleSupport uses resource bundles from the deployment. |
| `jakarta.servlet.jsp.jstl.sql` | 3/3 | 9/9 | — |  |
| `jakarta.servlet.jsp.jstl.tlv` | 2/2 | 6/6 | — | Both validators read PageData through StAX. [Translation limits](docs/COMPATIBILITY.md#jsp-runtime-factory) |
| `jakarta.servlet.jsp.tagext` | 26/26 | 160/160 | 28/28 | Generated pages supply per-site JSP IDs. Tag metadata supports application validation callbacks. [Coverage and limits](docs/COMPATIBILITY.md#jsp-runtime-factory) |
| `jakarta.transaction` | 19/19 | 56/56 | 17/17 | JNDI and CDI access, timeouts, synchronization and one-phase commit for one XA resource. No distributed recovery or CDI transaction interceptor. |
| `jakarta.validation` | 52/52 | 185/185 | 11/11 | [Built-in bean validation](docs/COMPATIBILITY.md#jakarta-validation) for classes, fields, getters, groups, nested beans, container elements and composed or custom constraints. Supports CDI injection, automatic REST checks, XML bootstrap settings and configuration of clocks, message interpolators, value extractors, parameter names and factories for custom constraint validators. Partial coverage. |
| `jakarta.validation.bootstrap` | 2/2 | 4/4 | — | Application resolvers and archive providers take precedence over the built-in provider. |
| `jakarta.validation.constraints` | 45/45 | 105/105 | 7/7 | Standard annotations and repeatable containers. |
| `jakarta.validation.constraintvalidation` | 2/2 | 3/3 | 2/2 |  |
| `jakarta.validation.executable` | 3/3 | 7/7 | 6/6 | [Explicit method and constructor validation](docs/COMPATIBILITY.md#jakarta-validation). REST routes invoke validation automatically. Ordinary CDI method interception remains unsupported. |
| `jakarta.validation.groups` | 3/3 | 3/3 | — | Group conversion metadata. |
| `jakarta.validation.metadata` | 18/18 | 53/53 | 7/7 | [Constraint searches and executable metadata](docs/COMPATIBILITY.md#jakarta-validation). Partial behavior. |
| `jakarta.validation.spi` | 3/3 | 14/14 | — | [Provider selection](docs/COMPATIBILITY.md#jakarta-validation) uses the deployment service loader. |
| `jakarta.validation.valueextraction` | 9/9 | 14/14 | — | Built-in extractors, unwrapping and custom extractors registered via services, `Configuration` or `ValidatorContext`. Partial coverage. |
| `jakarta.websocket` | 42/42 | 144/144 | 16/16 | Client configuration, close codes, send results and provider lookup. Connections require an application provider. |
| `jakarta.websocket.server` | 8/8 | 37/37 | 4/4 | Endpoint configuration, negotiation and instantiation. HTTP upgrade and frame dispatch are pending. |
| `jakarta.ws.rs` | 30/45 | 44/179 | 20/25 | SeBootstrap forwards to an explicitly installed RuntimeDelegate. [WAR dispatch](docs/COMPATIBILITY.md#rest-resource-dispatch) selects methods by `@Consumes` and `@Produces` for the same path and verb. Supports multiple path variables, embedded captures and a subset of regular expressions. Discovers inherited and default methods. Resolves REST annotations across overrides, including generic and covariant bridges. Binds path, query, header, cookie and URL-encoded form values to strings, primitives, boxed types, enums and classes with string factories or constructors. Injects resource and nested `@BeanParam` values through public constructors, fields and setters. Handles string, byte array and JSON-P bodies. Validates constrained resources, arguments and return values. |
| `jakarta.ws.rs.container` | 13/13 | 83/83 | 1/1 | Application filters and callbacks can be invoked directly. Automatic WAR filter registration remains open. |
| `jakarta.ws.rs.core` | 19/42 | 157/452 | 40/127 | Includes application defaults, HTTP header matching and multipart builder overloads. Response factories and UriBuilder remain open. |
| `jakarta.ws.rs.ext` | 16/16 | 54/54 | 1/1 | RuntimeDelegate supports explicit installation. Automatic provider discovery remains open. |
| `jakarta.xml.bind` | 30/30 | 252/252 | 14/14 | [StAX binding](docs/COMPATIBILITY.md#jakarta-xml-binding), DOM root associations and schema generation for supported models. Legacy `javax.xml.bind` uses the same runtime. |
| `jakarta.xml.bind.annotation` | 40/40 | 67/67 | 10/10 | The compiler reads package defaults from `package-info.class` for namespaces, access and ordering. Typed choices and `xsi:type` use context-specific mappings. |
| `jakarta.xml.bind.annotation.adapters` | 7/7 | 17/17 | — | The compiler resolves field, package and type annotations and follows generic adapter superclasses. |
| `jakarta.xml.bind.attachment` | 2/2 | 9/9 | — | Application callbacks provide attachments. The runtime includes a minimal object-backed DataHandler for JAXB. |
| `jakarta.xml.bind.helpers` | 8/8 | 99/99 | — | The abstract helpers dispatch to application overrides and reset null event handlers to the default handler. |
| `jakarta.xml.bind.util` | 3/3 | 10/10 | — | JAXBSource and JAXBResult bridge JAXB and SAX using in-memory XML buffers. |
| `java.applet` | 4/5 | 45/48 | — | Applet construction throws HeadlessException in headless mode. AudioClip playback is silent. Browser display mode supports Applet and AccessibleApplet. |
| `java.awt` | 19/54 | 180/586 | 99/385 | Counts cover the headless runtime. `skia-rs` rasterizes transformed paths and glyphs. Image sampling uses the inverse transform. Clipping supports multiple contours and Bézier curves. |
| `java.awt.color` | 2/7 | 9/45 | 0/152 |  |
| `java.awt.font` | 5/20 | 43/216 | 64/199 | Physical fonts use `skrifa` outlines and `harfrust` shaping. Text runs use `unicode-bidi` and `icu_segmenter`. |
| `java.awt.geom` | 10/36 | 129/602 | 14/106 | WasmGC stores double-precision transforms. Shape snapshots retain fractional bounds and support path iteration. |
| `java.awt.image` | 15/54 | 141/774 | 31/86 | In-memory raster operations only. |
| `java.awt.image.renderable` | 7/7 | 98/98 | 3/3 | Headless rendering through application factories. |
| `java.awt.print` | 10/10 | 68/68 | 6/6 | Headless rasterization at 72 dpi. Each page is an IPP Print-Job. |
| `java.beans` | 41/41 | 274/274 | 8/8 | Introspection and expressions use guest reflection. EventHandler uses guest proxies. BeanInfo and editor search paths are per runtime. XMLDecoder uses fastxml SAX. Custom persistence delegates and indexed properties are partial. Headless Applet construction fails before AppletInitializer callbacks. |
| `java.beans.beancontext` | 23/23 | 168/168 | 20/20 | Headless child membership and service lookup. Persistence is incomplete. |
| `java.io` | 86/86 | 833/833 | 89/89 | Host paths require WASI directory preopens. Standard file descriptors and their NIO channels share guest command streams. Java 17 and later support composable input filters and a per-guest deserialization filter factory selected by `jdk.serialFilterFactory` or application code. Stream subclasses can customize class descriptors. Validation callbacks run after graph restoration. A headless process has no console. Object serialization is partial. |
| `java.lang` | 128/128 | 1,538/1,538 | 666/666 | WasmGC objects and cooperative threads. StackWalker uses Wasmtime frames. ProcessHandle sees the runtime and its direct children. Child layers support inherited modules. Linux redirects use guest mounts. Pipelines connect child processes with OS pipes. Math and StrictMath use Rust libm for selected operations. Unicode blocks and scripts share versioned regex tables. Character names use compressed OpenJDK 25 data. Class loading is partial. |
| `java.lang.annotation` | 12/12 | 20/20 | 15/15 | Missing required annotation elements throw IncompleteAnnotationException on access. |
| `java.lang.classfile` | 54/102 | 165/674 | 351/429 | The runtime uses JavaWC's Rust classfile implementation. |
| `java.lang.classfile.attribute` | 38/55 | 50/246 | 0/16 | ConstantValue attributes retain the typed pool entry. |
| `java.lang.classfile.constantpool` | 20/26 | 48/111 | 17/17 | Typed constant-pool entries share the Rust classfile reader with bytecode lowering. |
| `java.lang.classfile.instruction` | 37/37 | 125/125 | 9/9 | WasmGC objects share the opcode model used by the Rust bytecode decoder. |
| `java.lang.constant` | 10/12 | 78/91 | 77/77 | All 64 Java 25 ConstantDescs fields, both bootstrap factories, DynamicCallSiteDesc resolution and MethodHandleDesc.asType are available. |
| `java.lang.foreign` | 25/25 | 244/244 | 17/17 | WasmGC shares seven primitive array types with heap segments and backs direct buffers and arenas. File-backed segments share NIO mappings up to `Integer.MAX_VALUE` bytes. Address loads use the storing scope. `reinterpret` can resolve live explicit and global arena allocations by guest address. Layout VarHandles use the same guest bounds and scope checks. The linker models a 64-bit guest ABI and composes guest symbol lookups. Native calls and GC-triggered cleanup remain unsupported. |
| `java.lang.instrument` | 6/6 | 28/28 | — | Packaged agent startup, guest class enumeration and transformer registration. No bytecode rewriting. |
| `java.lang.invoke` | 22/25 | 259/279 | 49/52 | Method handles and dynamic linkage are partial. `findSpecial` supports named and hidden runtime-defined callers with separate Wasm entry points for non-virtual calls. |
| `java.lang.management` | 20/20 | 159/159 | 13/13 | Compilation counters include Wasmtime compilation. BufferPoolMXBean estimates accumulate direct and mapped allocations because WasmGC does not report reclamation. |
| `java.lang.module` | 19/19 | 136/136 | 12/12 | Child configurations bind service providers and check package conflicts and service visibility. Child layers isolate controller grants. Class loading from custom ModuleReader instances remains pending. |
| `java.lang.ref` | 7/7 | 22/22 | — |  |
| `java.lang.reflect` | 34/34 | 273/273 | 73/73 | Reflection uses linked metadata and virtual classfiles. Dynamic lookup is partial. |
| `java.lang.runtime` | 2/3 | 23/24 | — | Record ObjectMethods bootstrap sites are lowered during compilation. Direct ObjectMethods calls remain unsupported. |
| `java.math` | 4/4 | 147/147 | 28/28 | Rust uses OpenSSL BIGNUM for integer and decimal arithmetic and primality checks. Random generation calls the supplied Java `Random`. `parallelMultiply` uses the same multiplication path as `multiply`. |
| `java.net` | 66/66 | 667/667 | 98/98 | Address literals are parsed without DNS. Reachability uses host ICMP with a TCP echo fallback. IPv6 scopes retain interface names and explicit numeric zero. DatagramSocket uses the WASI UDP provider and native Linux sockets for multicast. Custom SocketImpl and DatagramSocketImpl callbacks run in Wasm. TLS layering requires a native TCP socket. Socket.bind reserves a host TCP socket before connect. Socket(Proxy) supports direct, SOCKS and HTTP CONNECT routes. A null bind address uses the IPv4 wildcard. IDN uses ICU4X and Punycode. JAR connections expose entry certificates after verification. HTTP connections capture the redirect default when opened. URL connections support explicit HTTP and SOCKS5 proxies with SOCKS4 fallback for IPv4. The guest account defaults to `javawc` and can be set with `-Duser.name`. Basic proxy authentication is disabled by default for CONNECT. ResponseCache registration is available, automatic URLConnection caching is pending. UnixDomainSocketAddress retains a guest Path. Unix socket channels are pending. |
| `java.net.http` | 22/22 | 162/162 | 7/7 | WASI HTTP 0.2 with a native HTTP/2 transport and OpenSSL for TLS. Header lookups use binary search over cached, case-insensitively sorted names. New HTTPS connections apply Java algorithm constraints, including EC, finite-field DH and RSA-PSS parameters, before session lookup. |
| `java.net.spi` | 5/5 | 10/10 | 4/4 | Service providers are loaded from the application archive. |
| `java.nio` | 14/14 | 362/362 | 2/2 | `ByteBuffer.allocateDirect` uses a WasmGC array. |
| `java.nio.channels` | 49/56 | 207/269 | 3/7 |  |
| `java.nio.channels.spi` | 4/6 | 14/47 | — |  |
| `java.nio.charset` | 12/12 | 92/92 | 14/14 | Selected codecs use `encoding_rs`. Containment uses release-specific OpenJDK tables. Java 8 lacks X11 `x-COMPOUND_TEXT`. |
| `java.nio.charset.spi` | 1/1 | 3/3 | — |  |
| `java.nio.file` | 47/47 | 226/226 | 26/26 | Paths and file stores are scoped to WASI preopens. Linux uses inotify and copies accessible `user.*` attributes with COPY_ATTRIBUTES. The built-in provider returns ordinary directory streams. No built-in ZipFS provider. |
| `java.nio.file.attribute` | 25/25 | 86/86 | 34/34 | Native attributes depend on the host filesystem. The Linux provider does not expose an ACL view. |
| `java.nio.file.spi` | 2/2 | 33/33 | — |  |
| `java.rmi` | 20/20 | 42/42 | 1/1 | Naming.lookup resolves external registry references and dynamic service proxies over JRMP. |
| `java.rmi.dgc` | 3/3 | 10/10 | — | JRMP clients acquire, renew and release leases over TCP and OpenSSL with the standard TLS client factory. Registry lookups and service replies acknowledge registered references with `DGCAck`. Application-defined factories reuse the JRMP stream for renewal and release. After a failed renewal, the next stub call attempts to reconnect. |
| `java.rmi.registry` | 3/3 | 14/14 | 1/1 | External registries support all five operations over TCP, including binding registry handles, dynamic service proxies and generated `_Stub` classes from the client JAR. Hosted registries support all five operations over IPv4 loopback for standard registry handles. |
| `java.rmi.server` | 27/27 | 114/114 | 12/12 | JRMP clients exchange values, external service proxies and server exceptions through Java object streams. Dynamic proxies, static stubs and registry handles can carry serializable client socket factories from the archive. Local calls support dynamic proxies and archive `_Stub` and `_Skel` classes. Input filters also check nested callbacks. `getClientHost()` reports loopback during dispatch. |
| `java.security` | 67/94 | 336/615 | 18/27 | Platform OpenSSL via the Rust `openssl` crate. The host also handles JKS and PKCS#12. |
| `java.security.cert` | 44/54 | 242/390 | 26/30 | OpenSSL handles X.509 certificate operations. |
| `java.security.interfaces` | 19/19 | 44/44 | 8/8 | OpenSSL-backed keys expose algorithm-specific interfaces and components. Multi-prime RSA generation is pending. |
| `java.security.spec` | 19/35 | 57/146 | 18/26 |  |
| `java.sql` | 48/55 | 1,012/1,055 | 176/189 | JDBC drivers must be supplied separately. Database access is partial. |
| `java.text` | 35/35 | 399/471 | 87/88 | ICU4X normalization preserves isolated UTF-16 surrogates and characters unassigned in the selected Java release. Bidi uses unicode-bidi on UTF-16. ListFormat and MessageFormat share JDK 25 locale patterns. |
| `java.text.spi` | 6/6 | 21/21 | — | Providers are loaded from the archive. Locale matching ignores extensions. |
| `java.time` | 19/19 | 748/748 | 43/43 | Region IDs and generic zone names follow the reference JDK profile. Names cover 25 locale tags per release. Jiff resolves time-zone rules. |
| `java.time.chrono` | 21/21 | 375/375 | 17/17 |  |
| `java.time.format` | 8/8 | 73/107 | 34/34 | Numeric fields use Rust parsers and per-release numbering tables. formatTo buffers the output before calling the guest Appendable. |
| `java.time.temporal` | 16/16 | 115/115 | 58/58 | ChronoField and ISO week labels use per-release locale tables. |
| `java.time.zone` | 6/6 | 61/62 | 3/3 | Bundled Jiff data and OpenJDK recurrence rules. Applications can register providers explicitly. |
| `java.util` | 134/134 | 2,108/2,108 | 126/126 | Rust handles Base64 and UUID text. UUID generation uses OpenSSL. XML properties use `fastxml`. Calendar and Locale display names and Scanner diagnostic symbols use per-release OpenJDK data with lazy loading for Unicode time-zone qualifiers. TimeZone IDs, raw offsets and standard and daylight names use per-release JDK snapshots covering 25 locale tags. Date and JDBC timestamps share the Rust calendar and time zone calculations. With URLClassLoader, ServiceLoader searches visible boot-layer module providers before classpath resources, including mounted JARs. |
| `java.util.concurrent` | 71/73 | 922/1,157 | 12/12 | Tasks share the cooperative Java scheduler. |
| `java.util.concurrent.atomic` | 16/16 | 319/319 | — |  |
| `java.util.concurrent.locks` | 14/14 | 201/201 | — | Conditions use the cooperative scheduler for write locks and both 32-bit and 64-bit synchronizers. |
| `java.util.function` | 43/43 | 79/79 | — |  |
| `java.util.jar` | 8/8 | 73/73 | 20/20 | Archive resources are embedded in Wasm. Class resources expose virtual classfiles. |
| `java.util.logging` | 17/17 | 184/184 | 18/18 | File handlers use WASI preopened directories. Custom log managers and some configuration properties remain unsupported. |
| `java.util.prefs` | 9/9 | 104/104 | 5/5 | [Preferences](docs/COMPATIBILITY.md#preferences) support XML import/export, custom stores and Linux OpenJDK stores on WASI mounts. Listener callbacks are synchronous. |
| `java.util.random` | 7/7 | 90/90 | — | All 13 OpenJDK generators, including Xoroshiro and Xoshiro. Defaults to `L32X64MixRandom`. |
| `java.util.regex` | 4/4 | 73/73 | 9/9 | The Rust host uses `regex` with Java-specific handling. Pattern syntax is partial. |
| `java.util.spi` | 10/10 | 33/33 | — | ToolProvider discovers application services from archive resources. |
| `java.util.stream` | 21/21 | 297/297 | 3/3 | Java 25 gatherers buffer outputs in WasmGC. `mapConcurrent` uses cooperative Java virtual threads. Parallel stream partitioning is partial. |
| `java.util.zip` | 21/21 | 210/210 | 30/30 | DEFLATE uses `zlib-rs`. |
| `javax.accessibility` | 28/28 | 186/186 | 163/163 | Headless contexts, relations and localized state names. Swing remains excluded. |
| `javax.annotation.processing` | 13/13 | 54/54 | 1/1 | Processor contracts and defaults are available to application code. Archive conversion does not run processors. |
| `javax.crypto` | 26/35 | 165/253 | 8/9 | Platform OpenSSL via the Rust `openssl` crate. SunJCE lookup covers supported ciphers, MACs and secret key factories. KeyAgreement requires an application provider. |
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
| `javax.print` | 25/25 | 90/90 | 78/78 | The WASI HTTP host submits to the printer selected by JAVAWC_IPP_URI. |
| `javax.print.attribute` | 26/26 | 139/139 | 4/4 | WasmGC attribute sets indexed by category. |
| `javax.print.attribute.standard` | 77/77 | 338/338 | 339/339 | Printer state reasons expose severity-filtered views. IPP submission currently uses job names and copy counts. |
| `javax.print.event` | 8/8 | 26/26 | 6/6 | Local job listeners. No remote job monitoring. |
| `javax.rmi.ssl` | 2/2 | 13/13 | — | OpenSSL sockets support mutual TLS 1.2 and 1.3 for JRMP registry operations and service calls. Service proxies and registry handles retain the TLS factory when rebound. |
| `javax.script` | 12/12 | 119/119 | 15/15 | Archive providers and a built-in [Wasmtime engine](#run-wasm-from-java). |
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
| `javax.tools` | 17/24 | 95/150 | 26/32 | The built-in compiler is a partial Rust implementation. No linked javac. |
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

<details>
<summary>Packages with no matching declarations (2)</summary>

| Package | Types | Methods + constructors | Fields | Runtime notes |
|---|---:|---:|---:|---|
| `jakarta.ws.rs.client` | 14/17 | 221/261 | 0/1 | Application implementations provide transport. The runtime supplies reactive invocation bridges. |
| `jakarta.ws.rs.sse` | 8/9 | 44/49 | 1/2 | Event creation and close defaults delegate to application implementations. SseEventSource.target remains open. |

</details>

<!-- api-support:end -->

### JDK compatibility extensions

The following counts cover public declarations in the three packages exported
by OpenJDK 25's `jdk.unsupported` module. They are separate from the Java SE
inventory. See [JDK compatibility limits](docs/COMPATIBILITY.md#jdkunsupported).

| Package | Types | Methods + constructors | Fields | Runtime notes |
| --- | ---: | ---: | ---: | --- |
| `com.sun.nio.file` | 4/4 | 9/9 | 9/9 | Linux watch registration accepts sensitivity hints. File providers can still reject individual options. |
| `sun.misc` | 3/3 | 96/96 | 22/22 | Signal handlers run asynchronously on guest daemon threads. `Unsafe` uses checked guest addresses, shared arena storage on Java 25 and the same park permits as `LockSupport`. |
| `sun.reflect` | 1/1 | 14/14 | — | Serialization constructors invoke the selected superclass constructor. Java 25 default serialization handles use guest stream callbacks for linked application classes. |

## Testing

Run the Rust tests from the repository root. The Java comparison scripts
also require a JDK. Use JDK 25 for the declaration inventory.

```sh
cargo test --locked
cargo build --locked --bin javawc-cli
bash tests/compare-runtime.sh --checksums
bash tests/compare-java-se.sh
```

Cargo defaults to one build job and one Rust test thread in this checkout.
The VS Code workspace limits rust-analyzer workers and disables cache
priming and automatic checks on save. Run checks manually when needed.
On shared Linux or WSL machines, prefix each heavy command with
`tools/low-load`. It queues commands across sessions in the same checkout,
uses one logical CPU at reduced CPU and idle I/O priority, and sets one
Cargo job, one Rust test thread and one Rayon worker. Development and test
builds omit debug information and incremental compilation in this mode.
The wrapper checks free space before starting a command. It checks for 8 GiB
on the build volume and checks for 16 GiB on the Windows volume hosting WSL
(default `/mnt/c`, set `JAVAWC_WSL_HOST_DRIVE` for another mount). A failed
check exits with status 75. Commands run outside the wrapper
do not participate in the queue. The wrapper requires Python 3 and Linux
util-linux tools. It appends start, five-second and exit samples to
`target/low-load.log`, including guest CPU activity, disk space, available memory and
pressure metrics. The log omits command arguments except shell script names.

```sh
tools/low-load cargo build --locked --bin javawc-cli
tools/low-load bash tests/compare-runtime.sh --checksums
```

To refresh both the package counts above and `docs/JAVA_SE_25.md`, run
`tools/low-load python3 tests/update-api-support.py` with JDK 25 and the reference API JARs
in the [local Maven repository](tests/compare-jakarta-api.sh).
The [additional reference JARs](tests/jakarta-extension-jars.sh) can also
be placed directly in a directory named by `JAVAWC_JAKARTA_API_DIR`. Set `CDI_API_JAR`
and `CDI_MODEL_JAR` to use local copies of the CDI 4.1.0 API and language model JARs. The script preserves runtime notes by package.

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
