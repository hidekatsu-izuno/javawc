# javawc

JavaWC compiles Java applications packaged as JARs and WARs to WebAssembly
with garbage collection (WasmGC). The `javawc-cli` command runs the resulting
modules using embedded Wasmtime and a Java runtime implemented in Rust.

You can keep your existing Maven or Gradle build and use its output as input
to JavaWC. The deployment host needs the JavaWC runtime but no JVM or JDK.

**Wasm compatibility.** Use the same JavaWC build to compile and run your
application. After upgrading, regenerate Wasm from the original JAR or WAR.
The runtime does not support older JavaWC binary formats.

## Features

- Target Java **8, 11, 17, 21 or 25** when reading an archive.
- Run executable JARs directly or compile them once for repeated use.
- Resolve manifest dependencies, nested libraries and multi-release JARs. JavaWC
  recognizes Spring Boot executable JAR and WAR layouts.
- Deploy Servlet applications and static resources from WARs. JavaWC compiles
  supported JSP pages when it builds the Wasm artifact.
- [Export a public static Java method](docs/COMPATIBILITY.md#compile-a-static-method-from-a-binary-archive)
  and invoke it from the CLI.

**Java and Jakarta API support is partial.** An application
can fail to compile or run if it uses an unsupported API. See
[API support](docs/COMPATIBILITY.md#api-support) for the current scope and known limitations.

## Installation

Build from source with the latest stable Rust toolchain, Cargo, a linker
and OpenSSL development files. `openssl-sys` uses a C compiler to preprocess
the OpenSSL headers. On Linux, install `pkg-config` to locate OpenSSL.
The bundled Wasmtime and fiber crates use Rust's built-in assembly support
and require no separate assembler or C compiler.

HTTPS and JSSE use Windows certificate stores, macOS Keychain trust settings,
or the system OpenSSL CA paths on Linux. JavaWC ships no root certificates.
See [TLS configuration and compatibility](docs/COMPATIBILITY.md#tls-trust)
for overrides.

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
javawc-cli wasm --java-version 17 hello.jar -o hello.wasm
javawc-cli run hello.wasm -- JavaWC
```

The application prints the following greeting.

```text
Hello, JavaWC!
```

## javawc-cli arguments

```text
javawc-cli init [--package-name NAME] [--type jar|war]
javawc-cli tree [--config FILE] [--offline] [--locked]
javawc-cli install [--offline] [--locked]
javawc-cli install [--offline] [--dev | --peer] groupId:artifactId[:version]
javawc-cli uninstall [--offline] [--dev | --peer] groupId:artifactId
javawc-cli outdated [--latest] [--offline] [--dev | --peer] [groupId:artifactId]
javawc-cli update [--latest] [--offline] [--dev | --peer] [groupId:artifactId]
javawc-cli build [--target compile|jar|wasm|aot|native]... [--locked] [--offline]
javawc-cli compile [javac options] [source.java ...]
javawc-cli jar [--with-javadoc] [--with-sources]
javawc-cli wasm [options] [app.jar|app.war] [-o FILE]
javawc-cli aot [--aot-cache-dir PATH] [app.wasm]
javawc-cli test [run options] <app.jar|app.war|app.wasm> [-- args...]
javawc-cli native [options] [app.wasm] [-o FILE]
javawc-cli run [options] <app.jar|app.war|app.wasm> [-- args...]
```

With no input, the individual build stages use the current project.
Options can precede or follow the file. Pass values as separate arguments
unless an option shows an inline value. Use `-h` or `--help` for usage.
Supply [`--config FILE`](#save-command-options-in-jwcconfigjson) or
`--config=FILE` once, before or after the command, to load defaults.

For `run`, put all application arguments after `--`, including any that
start with a dash. For example, `javawc-cli run app.jar -- --help` passes
`--help` to Java. Web deployments take no application arguments. For `wasm`
and `native`, `--` ends option parsing so a filename can start
with a dash.

### Archive options

| Option | Commands | Effect |
| --- | --- | --- |
| `--java-version N` | wasm, run | Select Java 8, 11, 17, 21 or 25 (default 25). |
| `--enable-preview` | wasm, run | Accept preview class files for the selected release. |
| `--keep-assertions` | wasm, run | Preserve [assertion checks](#java-assertions) during conversion. |
| `--enable-opentelemetry`, `--disable-opentelemetry` | wasm, run | Prefer the bundled API or the application's classes (default). |
| `--disable-javax-to-jakarta` | wasm, run | Disable the default [Jakarta namespace mapping](docs/COMPATIBILITY.md#jakarta-namespace-compatibility). |
| `--module-path PATHS` | wasm, run | Search a platform-separated path list for a modular command. The root module’s `ModuleMainClass` takes precedence over the required manifest `Main-Class` when present. |

These options apply when reading a JAR or WAR. For archive selection via
`-D`, see [JAR properties](#run-a-jar) and
[Java 8 extensions](#java-8-installed-extensions).

For module launch settings, `wasm` and archive `run` accept
`--add-modules MODULES`, `--add-reads MODULE=TARGETS`,
`--add-exports MODULE/PACKAGE=TARGETS`, `--add-opens MODULE/PACKAGE=TARGETS`
and `--enable-native-access MODULES`. Use commas between module names or
targets. These five options also accept `--option=value`.

### Build options

Choose the deployment type when building. `javawc-cli run app.wasm`
uses the type stored in the artifact. There is no headless switch.

| Build command | Behavior at launch |
| --- | --- |
| `javawc-cli wasm app.jar` | CLI with headless AWT |
| `javawc-cli wasm app.war` | Web server for the Servlet application |
| `javawc-cli wasm --command app.war` | Run the WAR's main method with headless AWT |
| `javawc-cli wasm --web --main-class=example.Main app.jar` | Web AWT window |
| `javawc-cli wasm --web --applet-class=example.CounterApplet app.jar` | Web AWT Applet |
| `javawc-cli wasm --desktop --main-class=example.Main app.jar` | Desktop window entry for native packaging |
| `javawc-cli wasm --desktop --applet-class=example.CounterApplet app.jar` | Desktop Applet entry for native packaging |

Both `--web` and `--desktop` default to the manifest's `Main-Class`.
Desktop rendering is pending. `run` reports this limitation for desktop
artifacts. See [Windows packaging](#build-a-single-native-executable).

On Linux, `javawc-cli wasm --with-aot app.jar` writes `app.wasm` and
precompiles it into the private AOT cache. Use `--aot-cache-dir PATH`
on both `wasm` and `run` for a custom location. The default guest file
permissions prevent cache reuse. For an application that needs no host
files, use `javawc-cli run --allow-dir "" app.wasm` to enable reuse.

| Option | Commands | Effect |
| --- | --- | --- |
| `-o FILE`, `--output FILE` | wasm, native | Replace the default output path. By default the input extension becomes `.wasm` or the platform executable extension. |
| `--servlet CLASS` | wasm | Select a Servlet by its Java class name. |
| `--cdi-xml-alternatives` | wasm | Enable CDI alternative selections in Servlet archives via `beans.xml`. |
| `--keep-class PATTERN` | wasm | Retain classes matched by a [binary name pattern](#build-a-single-native-executable). Repeat for more patterns. |
| `--command` | wasm, run | Launch an archive through its main method. This is the default for JARs. |
| `--entry 'Class.method(I)I'` | wasm | Export a public static method selected by its JVM descriptor. |
| `--web [--main-class=CLASS \| --applet-class=CLASS]` | wasm | Select a [server-side main class or Applet](#serve-a-browser-session) in a plain JAR. |
| `--wasi-http-component` | wasm | Package a Servlet deployment as a WASI HTTP component. |
| `--split-jar [NAME=]PATTERN` | wasm | Repeat to [split dependencies](#split-dependency-jars-into-separate-wasm-files) into separate core modules. |
| `--split-report FILE` | wasm | Write a JSON dependency report. Requires `--split-jar`. |
| `--lifetime-report FILE` | wasm | Write a JSON [allocation report](#inspect-allocation-decisions). |

Choose at most one of `--command`, `--entry`, `--servlet`, `--web` and `--desktop`. Only command launches support `--module-path`.

### Runtime options

`run` accepts the following options. Review the
[default host access](#configure-the-runtime) before running an application.

| Option | Effect |
| --- | --- |
| `-Dkey=value` | Set a Java system property. |
| `-ea[:SELECTOR]`, `-da[:SELECTOR]`, `-esa`, `-dsa` | Enable or disable application or system assertions. |
| `--allow-env NAME[=VALUE]` | Copy or set a guest environment variable. |
| `--allow-dir HOST[::GUEST]` | Mount a host directory. The guest path defaults to HOST. |
| `--allow-net HOST[:PORT]`, `--allow-net CIDR` | Allow a host, endpoint or address range. |
| `--module NAME=PATH` | Locate a split Wasm module. Repeat with a unique name for each module. |
| `--ipp-uri URI` | Select one [IPP printer](#headless-printing-and-sound). Printing is disabled by default. |
| `--aot-cache-dir PATH`, `--no-aot-cache` | Change the private Linux AOT cache directory or disable caching. |

Use CLI options for network access, IPP printing and the AOT cache.
JavaWC no longer reads the corresponding `JAVAWC_*` environment variables.

Only `run` accepts `--allow-process NAME=ABSOLUTE_PATH` to authorize a host
executable for an embedded Java command. Repeat with distinct names.
Use `run --invoke EXPORT` to call an exported Wasm function. For example,
given an executable JAR with a public static `int twice(int)` method in
`demo.Math`, run the following commands.

```sh
javawc-cli wasm --entry 'demo.Math.twice(I)I' app.jar -o twice.wasm
javawc-cli run --invoke demo.Math.twice twice.wasm -- 21
```

### Server options

| Web option for `run` | Effect |
| --- | --- |
| `--listen HOST:PORT` | Bind the server to an address. Defaults to `0.0.0.0:8080` for Servlet deployments and `127.0.0.1:8080` for browser displays. |
| `--handler EXPORT` | Select an HTTP component export. |
| `--context-path PATH` | Mount a Servlet application at `/` (default) or a decoded absolute path such as `/demo` without a trailing slash. |
| `--max-locales COUNT` | Limit request locales to a nonnegative count (default 10). Use `-1` for no limit. |
| `--realm FILE` | Load Servlet users and roles from a JSON file. |
| `--https-redirect-origin https://HOST[:PORT]` | Set the HTTPS origin for Servlet transport redirects. |
| `--tls-cert PEM_CHAIN --tls-key PEM_KEY` | Supply both files to enable TLS for a Servlet deployment. |

## Usage

### Run a JAR

`run` converts the archive to Wasm before executing it. Arguments after
`--` go to the Java application.

```sh
javawc-cli run --java-version 17 app.jar -- first "two words"
```

For JAR input, `javawc-cli wasm` and `run` normally require a non-empty
`Main-Class` in `META-INF/MANIFEST.MF`, including when using `--entry`.
The [explicit browser entry option](#serve-a-browser-session)
on `wasm` also accepts plain JARs without that attribute.
The Rust compiler API applies the same rule to archives identified as JARs.
Executable JARs produced by **Maven Shade** and **Gradle Shadow** use the
regular JAR path. Pass the final shaded JAR to `javawc-cli wasm`. JavaWC uses
the final class names and resource paths, including relocated packages.
Set `Main-Class` to the application entry point. If multiple dependencies
provide the same service, merge their descriptors during packaging with
`ServicesResourceTransformer` (Shade) or `mergeServiceFiles()` (Shadow).
The [example builds](tests/fixtures/uber-jar) include both configurations.

Spring Boot JARs need the launcher in `Main-Class` and select the application
using `Start-Class` or the configured `loader.main`. Choose the Java version when compiling
or running the archive. The compiled Wasm artifact retains that choice.

`run` uses the embedded Wasmtime engine for core Wasm
modules and components. No separate Wasmtime executable is required.

JavaWC stores embedded JAR entries as individual resources. For example,
`WEB-INF/lib/example.jar!/messages.properties` identifies a resource in a
specific library. The runtime shares identical data blocks, uses LZ4 via `lz4_flex`
when it saves at least 5% per block, and skips formats it recognizes as
already compressed, including bzip2 and Zstandard. It generates
virtual `.class` files on demand. Reading an embedded JAR as a stream can
therefore return different ZIP metadata and bytes from the input archive.

Spring Boot uses the same resource storage as WAR deployments. During
conversion JavaWC indexes `BOOT-INF/classes` and nested libraries in
`BOOT-INF/lib` and compiles reachable code to Wasm. The loader uses these
indexes at runtime without extracting the input JAR. Public class resources
omit method bodies. For dynamic class definition and linking, the Wasm can
also contain private records that reconstruct bytecode and exception tables.
Signature verification can require the original class content as well.

Supported standard JSTL tags use JavaWC's built-in implementation. You can
omit the JSTL API and implementation JARs from a WAR that uses only those
tags. Keep dependencies that your application accesses directly.

Use `-Djdk.util.jar.version=N` with `wasm` or `run` on an archive
to limit multi-release JAR entries while keeping the selected Java target.
For example, the following command uses Java 25 and selects entries up to
version 17. The chosen classes and resources are fixed in the Wasm output.

```sh
javawc-cli wasm --java-version 25 -Djdk.util.jar.version=17 app.jar -o app.wasm
```

For the standard JAR loader, `-Djdk.util.jar.enableMultiRelease=false`
selects the base entries. Java 8 always uses the base entries.

For Spring Boot `PropertiesLauncher`, `wasm` accepts `-Dloader.home`,
`-Dloader.config.name`, `-Dloader.config.location`, `-Dloader.path` and
`-Dloader.main` to select the settings, class path and entry point.
Use `-Dloader.args` and `-Dloader.system` to set startup defaults.
To wrap the Boot application loader, specify
`-Dloader.classLoader=com.example.AppLoader` when compiling the archive.
The wrapper can delegate to the Boot loader or define its own copy of the entry class.
For example, to load settings from a local JAR, use an absolute file URL.

```sh
javawc-cli wasm '-Dloader.config.location=jar:file:///opt/app/settings.jar!/prod.properties' app.jar -o app.wasm
javawc-cli run app.wasm
```

The Wasm artifact includes the selected properties and these explicit
`loader.*` values, including any paths they contain. Keep secrets out of
these inputs and supply runtime values through placeholders. Runtime
`-D` options override the property defaults. Changing the linked entry
point, configuration file, wrapper class or class path requires recompilation.

To select a custom system class loader, pass its binary name when compiling
or running the archive. The loader needs a public constructor taking a
`ClassLoader`. The Wasm command retains this selection.
For a class-path JAR, the system loader can define the main class from an
embedded resource at startup. A Spring Boot `PropertiesLauncher` wrapper can
do the same for the start class. The runtime resolves `main` on the returned
class before initialization, even when the archive has no matching class file.
The JAR manifest must still declare `Main-Class`.
On Java 11 and later, a custom system loader can also supply the executable
JAR's `Launcher-Agent-Class` at startup. The runtime looks up `agentmain`
on that class before loading the application entry point.

```sh
javawc-cli wasm -Djava.system.class.loader=example.AppLoader app.jar -o app.wasm
javawc-cli run app.wasm
```

### Build a single native executable

`native` takes a single JavaWC core Wasm file, compiles it ahead of time
for the build host and links
the application with a release build of the JavaWC runtime. Build from a
trusted JavaWC checkout with the Rust toolchain, linker and cached Cargo
dependencies available. The CLI uses the source directory it was built from
and runs Cargo offline. The first build compiles the runtime library.
Subsequent builds reuse it while the sources and build settings stay the same.

```sh
javawc-cli wasm --java-version 17 app.jar -o app.wasm \
  --keep-class 'com.example.plugins.**' --keep-class 'com.example.Factory'
javawc-cli native app.wasm -o app
./app first "two words"

javawc-cli wasm --java-version 17 app.war -o web.wasm
javawc-cli native web.wasm -o web
./web --listen 127.0.0.1:8080 --context-path /demo
```

Without `-o`, the output uses the Wasm name with the platform's executable
extension. A command passes all arguments to Java and returns its exit status.
A Servlet deployment starts an HTTP server (default `0.0.0.0:8080`).

On Windows, `native` uses the Windows GUI subsystem for a Wasm file built
with `--desktop`. The resulting EXE starts without opening a console.
CLI and Servlet executables keep the console subsystem. Native window
rendering and Applet interaction are still pending.

```sh
javawc-cli wasm --desktop --main-class=example.Main app.jar -o desktop.wasm
javawc-cli native desktop.wasm -o desktop.exe
```

Pass repeatable `--keep-class` options to `wasm` for classes looked up by name at run
time. Patterns match the entire Java binary name, including `$` for nested
classes. A single `*` stays within one name segment. A whole `**` segment
can span subpackages. Quote patterns to prevent shell expansion. An invalid
pattern or a pattern matching no class fails the build. A trusted
`--config` file can supply class patterns in its `"wasm"` array. The `"native"` array accepts only the output path option.

The executable embeds the AOT code and resources. It runs without JavaWC,
a JVM, the original archive, external Wasm files or an AOT cache. Use a
compatible OS, CPU and system libraries. JavaWC selects groups of archive
and system functions from the application's imports, including indirect
dependencies. The build reports the selected host and group counts. An `archive` command initializes just
the Java archive runtime. It can use arguments, standard output and exit
codes without setting up WASI. Commands importing system functions, reading
standard input or accessing an inherited socket use the `system` host.
HTTP deployments use the `servlet` host.
There is no runtime Wasm compiler. New class definitions at run time,
Web AWT deployments, split modules, standalone method exports and WASI HTTP component output
are unsupported in this mode.

### Java 8 installed extensions

Pass `-Djava.ext.dirs=PATHS` to `wasm` or to `run` with a Java 8 archive.
Use the host path separator between directories. JavaWC searches the listed
directories in order, sorting archive filenames within each directory. The
extension loader precedes the application loader. Only extension providers
are visible to `ServiceLoader.loadInstalled`.

```sh
javawc-cli wasm --java-version 8 -Djava.ext.dirs=./extensions app.jar -o app.wasm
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
javawc-cli wasm --keep-assertions app.jar -o app.wasm
javawc-cli run -ea app.wasm
javawc-cli run -ea app.jar
```

Use `-ea:demo.Main` for one class or `-ea:demo...` for a package and its
subpackages. The long forms are `-enableassertions`, `-disableassertions`,
`-enablesystemassertions` and `-disablesystemassertions`.

When running an archive directly, an enabling switch such as `-ea` also
preserves assertions. A Wasm file marked as stripped must be recompiled
before assertions can be enabled. In `jwc.config.json`, add
`"--keep-assertions"` to the `wasm` or `run` argument array.

### Optional Java libraries

The standard RMI registry stays inside the Wasm instance. It opens no
listening socket, even on loopback. For an application that needs an
external JMX endpoint, Swing models or Swing look and feels, see [Optional Java libraries](java/README.md).
Build and link only the JARs you need. The optional JRMP endpoint currently
supports a subset of management calls over plaintext TCP or mutual TLS.

### OpenTelemetry API selection

JavaWC uses the application's OpenTelemetry classes by default. To give the
[bundled API](docs/COMPATIBILITY.md#local-jmx-and-opentelemetry) priority
for matching class names, enable it when converting a JAR or WAR.

```sh
javawc-cli wasm --enable-opentelemetry app.war -o app.wasm
javawc-cli run --enable-opentelemetry app.jar
```

The same switches work in the `wasm` and `run` arrays of `jwc.config.json`.
Use `--disable-opentelemetry` to override an enabled default. To change
providers, regenerate the Wasm from the original JAR or WAR. Running an
existing Wasm rejects either switch, including one supplied by the `run`
array. The bundled API does not export telemetry.

### Inspect allocation decisions

Use `javawc-cli wasm --lifetime-report allocations.json app.jar -o app.wasm`
to record how the compiler handles temporary objects and arrays. The optional
[JSON report](docs/COMPATIBILITY.md#allocation-decisions) contains bytecode
offsets and source lines where available. In `jwc.config.json`, add
`"--lifetime-report", "allocations.json"` to the `wasm` array.

### Run a WAR as a command

Use `--command` when converting a WAR or running it directly. A Spring Boot
WAR launches its `Start-Class` using the Boot class path. A plain WAR needs
a manifest `Main-Class` on its application class path. The resulting Wasm
retains the selected launch mode.

```sh
javawc-cli run --command app.war -- arg1 arg2
javawc-cli wasm --command app.war -o command.wasm
javawc-cli run command.wasm -- arg1 arg2
```

### Serve a WAR

```sh
javawc-cli wasm --java-version 17 app.war -o web.wasm
javawc-cli run --listen 127.0.0.1:8080 web.wasm
```

Open <http://127.0.0.1:8080/>. JavaWC serves the application at the root
context. Both `run` and native servers accept `--listen HOST:PORT` and
`--listen=HOST:PORT`. Put server defaults in the `run` array in
`jwc.config.json`.

To package a [WASI HTTP component](docs/COMPATIBILITY.md#wasi-http),
add `--wasi-http-component` to `wasm`. The component still imports the
JavaWC Servlet runtime.

For a WAR, `run --max-locales 5 web.wasm` sets the request locale limit
to five. The default is ten. Use `-1` to remove the limit. Both core Wasm
and WASI HTTP component deployments support this setting.

### Serve a browser session

Choose a public static `main(String[])` or a concrete Applet with a public
no-argument constructor in a plain JAR. The server runs the linked Wasm
once per WebSocket connection. The browser displays HTML controls and
sends input to the server. Standard output stays on the server.

```sh
javawc-cli wasm --web app.jar -o app.wasm
javawc-cli run --listen=127.0.0.1:8080 app.wasm
```

`--web` uses the manifest's `Main-Class` by default. Supply
`--main-class=example.Main` to choose a different main class or
`--applet-class=example.CounterApplet` to launch an Applet. Either
explicit choice works without a manifest entry.

Open <http://127.0.0.1:8080/>. One browser tab at
a time can connect. The Applet fills the viewport. A Frame uses its own
size and position in CSS pixels relative to the white desktop's top left.
Both builds support font metrics, image tracking and offscreen painting.
In CLI builds, screen queries throw `HeadlessException`. In Web AWT builds,
`Toolkit.getScreenSize()` reports the browser viewport in CSS pixels,
up to 4096 per axis. Resizing the viewport leaves explicit Frame bounds intact.
`GraphicsEnvironment.getLocalGraphicsEnvironment()` exposes one browser
screen. Its `GraphicsDevice` reports the current viewport as its display mode.
Calling `setFullScreenWindow(frame)` expands the frame to the viewport.
Passing `null` restores the previous bounds. Exclusive mode is unavailable.
The [browser comparison](tests/compare-browser.sh) exercises both modes
with the same [AWT entry](tests/fixtures/BrowserPaintWheel.java).
It draws linear and radial gradients with `Graphics2D.setPaint()` and a
two-pixel line with `Graphics2D.setStroke()`. It uses `Graphics2D.setComposite()`
to blend red over blue and clear part of the image. It checks the polygon
interior and stroke with `Graphics2D.hit()`, then draws the polygon beside
a raised rectangle. The test checks pixels in headless mode and again on
the browser canvas.

The [buffer example](tests/fixtures/BrowserBuffers.java) draws on a
`Canvas` and a `Frame` with `createBufferStrategy()`. The server copies
the buffers on `show()` and sends the visible pixels at the next display
update. Buttons and labels remain HTML controls over the frame background.
The browser supports software buffers only.

The [pointer example](tests/fixtures/BrowserPointer.java) compares
`MouseInfo.getPointerInfo().getLocation()` in viewport coordinates with
`Component.getMousePosition()` in local coordinates. Check for a null
`PointerInfo` before reading its location. The browser reports positions
inside the page and clears the last sample when the pointer leaves.

The [focus example](tests/fixtures/BrowserFocus.java) moves a text field
between panels. Tab and Shift+Tab follow the Java traversal policy even
when it differs from HTML order. In headless mode, applications can
configure traversal policies and listeners, and `requestFocusInWindow()`
returns `false`. The [keyboard example](tests/fixtures/BrowserKeys.java)
uses Enter to advance and Shift+F2 on release to go back. **Reset** restores
Tab and Shift+Tab.

The [style example](tests/fixtures/BrowserStyles.java) changes a label's
font, colors and cursor through `AccessibleComponent`. **Measure** reads
the rendered text width in CSS pixels. Click it again to restore inherited
styles. **Transform** applies a condensed superscript font with letter
spacing, a dashed underline and a solid strikethrough to the label, button
and checkbox. Click **Features** to compare kerning and standard ligatures
in “AVAV ffi ffi”, first separately, then together with normal, wider and
tighter spacing. The sixth click restores the default font settings.
The example reports the width Java receives. Click **Underline** to cycle
through dotted, gray and dashed lines, then clear the underline.
**Colors** shows text and background colors, swaps them, and demonstrates
automatic contrast and translucent text. Keep clicking to see a gradient
across the letters, a reflected background, a diagonal background and
a gradient with coincident endpoints. The next four clicks show an image
tile, a translucent update, horizontal reflection and a textured caption.
The fourteenth click clears the colors.
**Shades** compares a three-color linear gradient, a scaled reflection
in linear RGB, a repeating gradient, a radial gradient and a gradient
clipped to the letters. Click again to restore the plain caption.
Headless components use the software font backend. In both modes,
`GlyphVector` and `TextLayout` account for horizontal and vertical LCD
filter margins when measuring pixel bounds.

The [accessible text example](tests/fixtures/BrowserText.java) reports edits
and selections in Java UTF-16 offsets. The [accessible actions example](tests/fixtures/BrowserActions.java)
uses **Preset** to select a list entry, adjust a scrollbar and queue a button
click. The button uses `AWTEventMulticaster` to run two listeners in order.
One increments the click count and the other displays it.
[Menu items](tests/fixtures/BrowserMenuAccess.java) expose names and
descriptions through HTML and can also be activated from Java.

The [input method example](tests/fixtures/BrowserInput.java) displays
composition updates and counts committed UTF-16 units separately from
text edits. **Disable** stops composition notifications to the application.
The browser still handles typing.

The [transfer example](tests/fixtures/BrowserTransfer.java) accepts text
dragged onto **Drop here**. Click **Drag text** to copy the current field
value and **Paste local** to restore it. This clipboard belongs to the
application. Neither operation reads or writes the system clipboard.

The [counter](tests/fixtures/BrowserCounter.java) and
[Applet](tests/fixtures/BrowserCounterApplet.java) share a Panel and a
button listener. Select **Increment** to turn the panel's red corner blue.
The Applet also paints a green square that follows the lower-right corner
of the viewport. The button and label remain native HTML elements above
the painted backgrounds.

The [greeting form](tests/fixtures/BrowserMain.java)
uses a text field and a checkbox. The [layout example](tests/fixtures/BrowserLayouts.java)
nests a grid and a flow panel inside a border layout. Select **Two columns**
to change the grid while the application is running.
The [CardLayout example](tests/fixtures/BrowserCardLayout.java) switches
pages by name or in sequence. The [GridBagLayout form](tests/fixtures/BrowserGridBag.java)
uses weighted columns and changes the button alignment when you select **Resize**.

The [two-window example](tests/fixtures/BrowserFrames.java) places **Editor**
at (40, 35) and **Tools** at (280, 75), measured from the top left of the
browser viewport. Click either window to raise it. Select **Pin tools** to keep
**Tools** visible above **Editor** while working in the editor. Select it again
to send **Tools** to the back. Close **Tools** and
select **Show tools** to reopen it. Both windows share a WebSocket session.

In the [window state example](tests/fixtures/BrowserWindowState.java), drag
the title bar to move a Frame or drag an edge to resize it. **Full width**
maximizes it horizontally. **Restore** brings back its previous bounds.
**Center** calls `setLocationRelativeTo(null)`. **Palettes** opens a
borderless Frame, a plain Window and a modeless Dialog with different
opacity settings. Each keeps its accessible name when the title bar is hidden.
The [component event example](tests/fixtures/BrowserComponentEvents.java)
shows the resize, move, hide and show notifications delivered to Java.
Click **Live resize** and drag a window edge to see the frame dimensions
update during the drag. Click it again to update only on release.

The [synchronous layout example](tests/fixtures/BrowserSyncLayout.java)
resizes a visible frame twice in one callback. **Measure** reads the
updated button width and grid dimensions after each layout pass. It also
checks the button’s screen position through both `Component` and
`AccessibleComponent`.

The [controls example](tests/fixtures/BrowserControls.java) includes a
drop-down, a multi-select list, radio buttons, a multiline editor and a
slider. Focus **Volume** and use the arrow keys to change the value by 3
or Page Up and Page Down to change it by 17.

In the [scrolling example](tests/fixtures/BrowserCards.java), **Next** checks
the button under a point before changing pages. **Jump** opens the document
at a specific offset. Scrolling the document updates the position label
through an AWT adjustment listener. **Position** shows the document’s
upper-left corner in viewport coordinates, including the scroll offset.

In the [direction example](tests/fixtures/BrowserDirection.java),
**Switch** displays the measured cell and component bounds in the title
and reverses the grid direction.

The [Canvas example](tests/fixtures/BrowserPaintWheel.java) paints on the
server. Select **Toggle** to change the badge color, **Clear** to erase
it, or scroll over the board to see wheel coordinates and rotation.
Select **Timer** to see two squares appear in sequence as the server
handles timed repaint requests without further input.
Only the changed pixels travel to the browser. The surrounding buttons
and status label remain HTML controls.

Build the same JAR without `--web` for headless execution. Before opening a window the
example checks font selection and string bounds, rectangle coordinates,
HSB colors, XOR drawing, overlapping drawing operations and image regions.
See [AWT compatibility](docs/COMPATIBILITY.md#headless-awt) for the software
font catalog, text layout limits and links to the OpenJDK comparisons.

The [menu example](tests/fixtures/BrowserMenuBar.java) opens **File** →
**Options** → **Preview**. Ctrl+Shift+F2 toggles **Preview** even when the
menu is closed. Select **Save** or press Ctrl+S (Command+S on
macOS) to send an action to the server. **Detach** keeps the File menu
open in a floating panel. Drag its title to move it and select **Reattach**
to return it to the bar. Click or right-click **More** to open a popup.
Its **Choose** action removes the **Preview** shortcut and assigns
Ctrl+Enter to **Save again**.

In the [dialog example](tests/fixtures/BrowserMenus.java), **File** →
**Apply** opens a modal confirmation. Choose **OK** to approve or press
Escape to cancel. **Inspect** opens a modeless dialog, so the **Reset**
button stays available in the main window. See [browser support and limitations](docs/COMPATIBILITY.md#browser-display).

### Split dependency JARs into separate Wasm files

By default, `wasm` writes one Wasm file. Repeat `--split-jar [NAME=]PATTERN`
to place selected dependencies in separate core Wasm modules. Use a JAR
filename or a dependency path. Quote patterns containing `*` to prevent
shell expansion.

```sh
javawc-cli wasm app.jar --split-jar codec.jar -o app.wasm
javawc-cli run app.wasm

javawc-cli wasm app.war --split-jar 'vendor=WEB-INF/lib/vendor-*.jar' \
  --split-report deps.json -o web.wasm
javawc-cli run web.wasm
```

The first command writes `app.wasm` and `app.libs/codec.wasm`. The WAR example
groups all matching JARs in `web.libs/vendor.wasm`. Without a group name,
each match uses its filename without `.jar`. Unmatched patterns, ambiguous
exact names and overlapping selections fail the build. The optional JSON
report lists source paths, SHA-256 digests, function counts and resource
block counts.

Deploy the main file and its sibling `.libs` directory together. Both
`run` loads the modules automatically. To relocate one, use
`javawc-cli run --module codec=/opt/libs/codec.wasm app.wasm`. JavaWC
checks each module's SHA-256 digest before startup.

JavaWC partitions the linked program's compiled methods and packed resources.
The modules share Java state, type information and classpath resolution.
Build and update them together. The main file retains linkage metadata,
and constants already copied into callers by `javac` stay there. Splitting
does not determine whether a distribution meets a license's terms.
This option is incompatible with `--wasi-http-component`.

### Configure the runtime

**By default, `javawc-cli run` gives the deployment access to the
host environment, filesystem and network.** Only run trusted applications
with these defaults. Each option restricts its own resource independently
for the entire deployment, including its dependencies and Rust-backed APIs.

| Resource | Omitted | Repeat to allow specific entries | Deny all |
| --- | --- | --- | --- |
| Environment | Inherit UTF-8 host variables except reserved JavaWC launch metadata | `--allow-env NAME` copies a host value and `--allow-env NAME=VALUE` sets it | `--allow-env ""` |
| Files | Mount the host filesystem root read/write with the host working directory as `user.dir` | `--allow-dir HOST::GUEST` exposes one directory read/write | `--allow-dir ""` |
| Network | Unrestricted guest networking | `--allow-net HOST[:PORT]` or `--allow-net CIDR` | `--allow-net ""` |

An empty argument clears earlier entries for that resource, including
configuration defaults. Later entries build a new list. An empty value in
`--allow-env NAME=` sets the variable to the empty string. Use `-D` for Java properties.

```sh
javawc-cli run --allow-env "" --allow-dir "" --allow-net "" app.wasm
javawc-cli run --allow-env LANG --allow-env APP_MODE=local \
  --allow-dir "$PWD/data::/data" --allow-dir "$PWD/output::/output" \
  --allow-net 127.0.0.1:8080 --allow-net '[::1]:8080' app.wasm
```

Network rules apply to socket destinations and explicit binds. A host without
a port or a CIDR such as `192.0.2.0/24` permits all ports. Host names are
resolved at startup and grant access to the resulting IP addresses. This
also permits other services on those IPs at the allowed ports. A restricted
guest cannot perform arbitrary DNS lookups or use inherited or Unix domain
sockets. For HTTP through a proxy, allow both the proxy and the requested
destination. Each redirect is checked before sending the next request.
Choose trusted endpoints, as an allowed proxy can relay traffic.

The host's HTTP listener is separate from guest networking. Standard
streams, bundled resources and the private Servlet temporary directory
remain available. The host still uses runtime data such as fonts, time
zones and trusted certificates. Programs authorized via `--allow-process`
run with host privileges outside these restrictions. The private Linux
AOT cache is skipped when the guest can write to its directory, including
when `--allow-dir` is omitted. Use `--allow-dir ""` or mount only application directories
to keep the cache isolated and reusable.

### Per-user Java settings

On Linux and WSL, place optional overrides in `$XDG_CONFIG_HOME/javawc` or
`$HOME/.config/javawc` when XDG_CONFIG_HOME is unset or relative. On macOS
use `~/Library/Application Support/javawc`. On Windows use `%APPDATA%\javawc`.
Use the `lib/` subdirectory for
Java 8 and `conf/` for later versions. The runtime reads `logging.properties`,
`net.properties` and `jaxp.properties` for logging, proxy selection and JAXP
external access. Only the supported settings take effect.

These files supply API defaults even with `--allow-dir ""`. This adds no
filesystem mount. Applications can query effective values, so keep secrets
out of these files. Use regular files without symbolic or hard links.
To skip the host profile, pass `-Djava.home=/jdk` at launch and optionally
mount a directory at `/jdk`. A dedicated mount at the default guest home
`/home/javawc/.config/javawc` also takes precedence over the host profile.

Security settings use guest files only. Mount a directory at `/jdk` and
set `-Djava.home=/jdk` to read `conf/security/java.security` (`lib/security/java.security`
on Java 8). Use `-Djava.security.properties=/path` to append settings or
`-Djava.security.properties==/path` to replace them when
`security.overridePropertiesFile=true`. Only local guest paths and local
`file:` URLs are supported. HTTP and HTTPS settings URLs are ignored even
when networking is allowed. On Java 25, a remote `include` fails as a
missing file. Path placeholders such as `${profile}` resolve against guest
system properties before the runtime checks the URL and file permissions.
A missing placeholder skips the extra file. Java 25 substitutes an empty
string for a missing placeholder in an `include` path.

File settings cover the default key and trust manager algorithms, keystore
type and compatibility, disabled SASL mechanisms and deserialization filters.
`security.provider.N` sets the initial order of the five built-in compatibility
providers (SUN, SunRsaSign, SunEC, SunJSSE and SunJCE). KeyStore and the JSSE
factories consult this list. **Some cryptographic APIs still bypass the list.
Algorithm restrictions such as `jdk.tls.disabledAlgorithms` are not enforced
from these files.** See [supported keys](docs/PLAN.md#scope-java-home).

### Run Wasm from Java

The built-in `javax.script` engine accepts WAT through `eval` and `wasm`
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

See [Wasm script bindings and limits](docs/COMPATIBILITY.md#wasm-scripts) for
argument types, return values and resource limits.

### Headless printing and sound

Use `--ipp-uri` with `run` to expose one printer to the application. Printing is disabled by default. The following example
allows the application to submit jobs to the specified printer.

```sh
javawc-cli run --ipp-uri ipps://printer.example.org/ipp/print app.wasm
```

Use `ipp://` or `ipps://` without credentials or a fragment. The default
port is 631. A native servlet server accepts the same option at launch.
To save the destination for `javawc-cli run`, use the following configuration.

```json
{
  "run": ["--ipp-uri", "ipps://printer.example.org/ipp/print"]
}
```

See [printing and sound](docs/COMPATIBILITY.md#headless-printing-and-sound)
for device and file format support.

### Build a Java project

Build both commands with `cargo build --locked --bin javawc-cli --bin jwc-cli`.
Keep the small `jwc-cli` launcher beside `javawc-cli`. Either name accepts
the same commands. Use a JDK on PATH with `java`, `javax.tools.JavaCompiler` and a `jar`
tool supporting `--date` (JDK 25 recommended).

```sh
jwc-cli init
# Edit jwc.config.json and put sources under src/main/java.
jwc-cli build
jwc-cli build --locked --offline
```

`javawc-cli init` creates `jwc.config.json` and the standard Maven source
directories. It preserves existing files and does not generate a `pom.xml`.

```text
src/
├── main/
│   ├── java/
│   └── resources/
└── test/
    ├── java/
    └── resources/
```

`init` appends missing Maven, Gradle and JavaWC build rules to `.gitignore`,
preserving existing entries. Keep the project configuration and dependency
locks in version control.

```sh
javawc-cli init --package-name com.example.app --type war
```

`--package-name` creates `com/example/app` under both Java source roots
and sets `project.mainClass` to `com.example.app.Main` in this example.
`--type war` adds `src/main/webapp/WEB-INF` for web resources. This option
only selects the initial directory layout. The default is `--type jar`.

Set `project.mainClass` to the fully qualified name of your entry point.
For example, a project with `src/main/java/example/Main.java` can use

```json
{
  "project": { "name": "hello", "mainClass": "example.Main" },
  "dependencies": {
    "org.slf4j:slf4j-api": "2.0.17",
    "org.slf4j:slf4j-simple": { "version": "2.0.17", "scope": "runtime" }
  },
  "compile": ["--release", "17", "-encoding", "UTF-8", "-parameters"],
  "wasm": [],
  "build": { "targets": ["aot"] }
}
```

Set `build.targets` to the last stage needed. Repeated `--target` arguments
replace that list for one invocation. Prerequisites run once per invocation.

| Target | Result |
| --- | --- |
| `compile` | Java classes under `build/classes` |
| `jar` | Application JAR and runtime libraries |
| `wasm` | JAR converted to WebAssembly |
| `aot` (default) | Wasm and a private Linux AOT cache entry |
| `native` | Standalone executable using the native build toolchain |

```sh
jwc-cli build --target jar
jwc-cli build --target aot --target native
jwc-cli compile --release 17 -d classes Hello.java
jwc-cli wasm hello.jar -o hello.wasm
jwc-cli aot hello.wasm
```

`compile` passes Java compiler options to the host JDK's
`javax.tools.JavaCompiler`. Use `wasm` for archive conversion options.
For migration, `compile app.jar` and `compile app.war` still select Wasm
conversion. Move legacy conversion flags such as `--java-version` into
the `wasm` array. A project `compile` setting of `--release 17` also sets
the Wasm target to Java 17 unless overridden.

`build` reads `jwc.config.json` in the current directory or the file given
by `--config`. Maven Central is the default repository. Set `build.repositories`
to an ordered array of HTTPS repository URLs or local directories to replace
that default. Fixed releases, Maven version ranges such as `[1.5,2)` and
`-SNAPSHOT` versions are supported. The lock records the resolved versions
and timestamped filenames. The resolver does not run Maven plugins.

Use `dependencyManagement` to import a BOM or set a version for transitive
dependencies. Declare a dependency as `{}` to use its managed version.

```json
{
  "dependencyManagement": {
    "org.junit:junit-bom": { "type": "pom", "version": "5.11.4" },
    "org.opentest4j:opentest4j": "1.3.0"
  },
  "devDependencies": { "org.junit.jupiter:junit-jupiter-api": {} }
}
```

Management alone adds no JAR to the classpath. An explicit direct dependency
version takes precedence over management. Explicit managed versions take
precedence over imported versions, and the first imported BOM wins ties.

Keep `jwc.lock` under version control. `--locked` requires an unchanged lock
and `--offline` disables downloads. The build packages `src/main/resources`,
writes `build/hello.jar` with dependencies in `build/lib/`, creates
`build/hello.wasm` and primes the private Linux AOT cache without running
the application. Set `build.targets` to `["jar"]` for a JAR-only build.
Numbered subdirectories in `build/lib/` preserve dependency filenames for
`--split-jar`. Deploy the JAR with its `lib/` directory.

JAR and later stages can reuse compiled classes in `build/.javawc-compile/`.
The build verifies sources, classpath, compiler settings, JDK properties and
cached outputs. Builds with annotation processors always recompile.

### Inspect the Maven dependency tree

```sh
javawc-cli tree
javawc-cli tree --offline --locked
javawc-cli tree --config path/to/jwc.config.json
```

`tree` shows the selected versions and effective scopes in classpath order.
For example, the indentation below shows that `demo:api` brings in
`demo:common` transitively.

```text
sample
Application
├── demo:api:1.0 (compile)
│   └── demo:common:2.0 (compile)
└── demo:impl:1.0 (runtime)
```

The output includes separate trees for tests and annotation processors
when applicable. Each tree shows only the winning path after Maven conflict
resolution and exclusions. Peer dependencies appear as `provided` in the
application tree and `runtime` in the test tree.

The command reads existing version pins and leaves configuration and lock
files unchanged. It can fetch missing POMs and metadata without downloading
JARs. Use `--offline` to restrict lookups to local repositories and the cache.
`--locked` also verifies the resolved artifacts against existing locks.

### Install and remove Maven dependencies

Run `javawc-cli install` in a project to fetch the dependencies declared in
`jwc.config.json`, including transitive dependencies, test libraries and
annotation processors. This step does not compile sources or run processors.
Use `--config FILE` to select another project. Relative repositories and
lock files are resolved beside that file.

```sh
javawc-cli install
javawc-cli install org.slf4j:slf4j-api:2.0.17
javawc-cli install --dev org.junit.jupiter:junit-jupiter-api:5.11.4
javawc-cli install --peer jakarta.servlet:jakarta.servlet-api:6.1.0
javawc-cli install --locked --offline
javawc-cli uninstall --peer jakarta.servlet:jakarta.servlet-api
javawc-cli uninstall --dev org.junit.jupiter:junit-jupiter-api
javawc-cli uninstall org.slf4j:slf4j-api
```

A named install adds a direct dependency to `dependencies` by default.
Use `--dev` for `devDependencies` or `--peer` for `peerDependencies`.
An explicit version updates an existing
declaration while preserving its scope and exclusions. Quote version ranges
such as `'org.example:lib:[1,2)'`. When the version is omitted, JavaWC keeps
an existing declaration, uses a managed version if available, or saves the
release from Maven repository metadata. If the repository has no release
tag, JavaWC selects the highest listed non-SNAPSHOT version.

`uninstall` removes the direct declaration and resolves the remaining graph.
A package required transitively stays on the classpath. Removing a coordinate
removes all its configured variants from the selected section. To change a
single classifier in a list of variants, edit the JSON and run `install`.

JavaWC updates `jwc.lock` and, when applicable, `jwc.test.lock` and
`jwc.processors.lock` after all dependency sets resolve successfully.
`--locked` checks the existing locks without updating them and applies to
`install` without a package. `--offline` uses local repositories and cached
downloads only. HTTPS downloads are shared under
`$XDG_CACHE_HOME/javawc/maven` (default `~/.cache/javawc/maven`).
Removing a dependency leaves the shared cache and repositories intact.

### Track releases or exclude a module

Use the lowercase version strings `latest` and `exclude` in the configuration
or as the final part of a Maven coordinate.

```sh
javawc-cli install org.slf4j:slf4j-api:latest
javawc-cli install commons-logging:commons-logging:exclude
```

```json
{
  "dependencies": {
    "org.slf4j:slf4j-api": "latest",
    "commons-logging:commons-logging": "exclude"
  }
}
```

- `latest` selects the Maven release on first resolution and pins its concrete
  version in the lock. Subsequent installs reuse that version. `outdated`
  checks for a newer release and `update` advances the pin across major
  versions. Both `update` and `update --latest` keep the string `latest` in
  the configuration.
- `exclude` removes the matching group and artifact from every dependency
  path, including direct declarations, transitive dependencies, classifiers,
  tests and annotation processors. It takes precedence across configuration
  sections. Remove the rule with `javawc-cli uninstall commons-logging:commons-logging`
  to allow the module again. Use an individual dependency's `exclusions`
  list to restrict the exclusion to one path.

These strings also work in the `version` field of a detailed declaration,
including `peerDependencies`, `devDependencies` and `dependencyManagement`.

### Dependencies provided by the runtime

Declare APIs supplied by the host or container in `peerDependencies`.

```json
{
  "peerDependencies": {
    "jakarta.servlet:jakarta.servlet-api": "6.1.0"
  }
}
```

Each entry has Maven `provided` scope. JavaWC includes it on the compiler
and test classpaths and excludes it from the application's runtime libraries.
The host must supply the API when the application runs. The same rules apply
to `"scope": "provided"` in `dependencies`. A dependency with the same group,
artifact, type and classifier can appear in only one of these two sections.
Peer dependencies support managed versions, classifiers and exclusions.

### Check and update Maven dependencies

```sh
javawc-cli outdated
javawc-cli update org.slf4j:slf4j-api
javawc-cli outdated --dev
javawc-cli update --dev
javawc-cli update
javawc-cli outdated --latest
javawc-cli update --latest
```

`outdated` lists the package, current version, candidate version and source
of each change. It reads Maven metadata and may refresh the metadata cache.
It does not download candidate JARs or change project files. A successful
check exits with status zero even when updates are available.

`update` writes updated versions back to the project JSON and refreshes
the locks after dependency verification. JavaWC uses `jwc.config.json`
when present and otherwise looks for `javawc.config.json`. To select a
specific file, use `--config FILE`.

By default fixed versions advance within the same major version. JavaWC
uses the first component before a dot, dash or underscore as the major
version. For ranges and timestamped snapshots, JavaWC refreshes existing
locks and keeps the original range or `-SNAPSHOT` declaration. Run
`install` first to create the initial locks.

Use `outdated --latest` to preview and `update --latest` to save the latest
Maven releases, including major upgrades. This replaces ranges with fixed
versions and can move snapshots to newer releases. A missing release is
reported and skipped. Neither command runs the build.

By default both commands check `dependencies`, `devDependencies`, `peerDependencies` and
`dependencyManagement`, including imported BOMs. Versionless declarations
remain managed. To update a version supplied by a BOM, specify the BOM's
coordinate. Use `--dev` or `--peer` to select one of those sections, or
pass one `groupId:artifactId` to select a package. Both commands accept
`--config FILE` and `--offline`.

### Publish sources and Javadoc

```sh
jwc-cli jar --with-javadoc --with-sources
```

For a project named `hello`, this produces `build/hello.jar`,
`build/hello-javadoc.jar` and `build/hello-sources.jar`. Both flags are
optional and independent. Set `"jar": ["--with-javadoc", "--with-sources"]`
in the project file to keep them enabled. Library projects can omit
`project.mainClass` when building JARs.

The sources JAR preserves package paths for Java sources, including sources
generated by annotation processors. Javadoc uses the JDK's `javadoc` tool.
Neither additional JAR is placed on the application class path or compiled
into Wasm.

### Build-time annotation processors

Declare the processor classes explicitly in `devDependencies`. For example,
a library that supplies both annotations and a processor can use

```json
{
  "devDependencies": {
    "example:tool": {
      "version": "1",
      "scope": "provided",
      "processors": ["example.Tool"]
    }
  }
}
```

`processors` selects classes on a separate processor path, locked in
`jwc.processors.lock`. Add `scope: "provided"` when Java sources also need
the annotations during compilation. Only use trusted processors, which run
on the build host. Without an explicit processor list the build disables
annotation processing. The generated classes and resources are packaged.
The processor libraries stay off the runtime and test paths unless separately
declared as runtime dependencies.

### Run tests with development dependencies

`jwc-cli test` uses the same launcher, guest arguments and exit status as
`run`. Choose any test runner with a Java main method. JavaWC does not
discover tests or require a particular framework. Add these fields to
`jwc.config.json` to provide a development-only dependency and test defaults.

```json
{
  "devDependencies": { "org.assertj:assertj-core": "3.27.3" },
  "test": ["--allow-dir", "", "-Dstage=test"]
}
```

```sh
jwc-cli test checks.jar -- smoke
jwc-cli test -Dstage=integration build/hello.wasm -- integration
```

The `test` array takes the same options as `run` and is independent of its
defaults. Command-line values take precedence. Use `--config FILE` to select
a different project. Run `test` only in a trusted project, since these options
can grant the guest access to host resources.

For JAR and WAR inputs, `test` resolves `dependencies`, `peerDependencies`
and `devDependencies` together, recording the result in `jwc.test.lock`. Regular builds exclude
development dependencies. When tests need extra runtime libraries, testing
`build/hello.wasm` recompiles `build/hello.jar` with the project's `wasm`
options in a temporary directory. The original Wasm and its split libraries
stay untouched. A missing matching JAR is an error.

### Save command options in jwc.config.json

Pass `--config FILE` before or after the command to load a trusted file.
`build`, `install`, `uninstall`, `update`, `outdated`, `tree` and `test` load a project file automatically. Each command section in the
[example configuration](docs/jwc.config.json) holds an array of CLI arguments,
one string per argument. For example, `"run": ["--allow-env", "APP_MODE=local"]`
sets a default environment variable for `run`.

```sh
javawc-cli --config jwc.config.json compile app.jar -o app.wasm
javawc-cli run --config jwc.config.json --allow-env APP_MODE=test app.wasm -- input.txt
```

CLI values override single-value defaults and matching names for `-D`,
`--allow-env`, `--module`, `--allow-process` and guest paths for `--allow-dir`.
Repeatable options such as `--split-jar` accumulate in file order followed by
CLI order. Relative paths use the working directory. Strings receive no shell
expansion. Keep the input file, `--` and application arguments on the CLI.

## Testing

For a native smoke test, run `tools/low-load bash tests/check-native.sh hello`.
Native size measurement is a separate, optional operation. Run
`tools/measure-native-size hello` only when investigating binary size.
It links each selected launcher twice and uses the shared low-load queue.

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
uses up to four permitted logical CPUs at reduced CPU and idle I/O priority,
and sets the Rayon worker count to match. Cargo runs one build job at a time
and Rust tests use one test thread. Development and test builds omit debug
information and incremental compilation in this mode.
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

To refresh the [Java SE packages](docs/COMPATIBILITY.md#java-se-packages)
and [Jakarta packages](docs/COMPATIBILITY.md#jakarta-packages), run
`tools/low-load python3 tests/update-api-support.py` with JDK 25 and the reference API JARs
in the [local Maven repository](tests/compare-jakarta-api.sh).
The [additional reference JARs](tests/jakarta-extension-jars.sh) can also
be placed directly in a directory named by `JAVAWC_JAKARTA_API_DIR`. Set `CDI_API_JAR`
and `CDI_MODEL_JAR` to use local copies of the CDI 4.1.0 API and language model JARs. The script preserves runtime notes by package.

## Documentation

- [API coverage and compatibility notes](docs/COMPATIBILITY.md)
- [Implementation plan and optimization notes (Japanese)](docs/PLAN.md)

## License

JavaWC is licensed under the **GNU General Public License, version 2 only,
with the Classpath Exception**. See [LICENSE](LICENSE) for the full license
and exception text.

**SPDX license identifier**
`GPL-2.0-only WITH Classpath-exception-2.0`
