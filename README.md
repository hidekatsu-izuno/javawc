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

### Serve a WAR

```sh
javawc-cli compile --java-version 17 app.war -o web.wasm
javawc-cli serve --addr 127.0.0.1:8080 web.wasm
```

Open <http://127.0.0.1:8080/>. JavaWC serves the application at the root
context. To package a [WASI HTTP component](docs/COMPATIBILITY.md#wasi-http),
add `--wasi-http-component` to `compile`. The component still imports the
JavaWC Servlet runtime.

### Configure the runtime

Use `--dir HOST::GUEST` to expose a host directory at a guest path.
Pass `-D` for Java system properties and `--env` for environment variables.
These options work with both `run` and `serve`.

```sh
javawc-cli compile --java-version 17 app.jar -o app.wasm
mkdir -p data
javawc-cli run --dir "$PWD/data::/data" -Dapp.home=/data --env APP_MODE=local app.wasm
```

## API support

| Area | Implemented features | Current limits |
|---|---|---|
| Java core | Strings, collections, streams, math, regular expressions, dates and locales | Partial reflection, method handles and dynamic class loading |
| Threads and I/O | Cooperative threads, monitors, file I/O, NIO buffers and ZIP/JAR archives | Partial object serialization. Host files require directory access. |
| Networking and security | HTTP clients, WebSocket, TLS, digests, signatures and AES | HTTPS and cryptography depend on OpenSSL. |
| Desktop | Headless AWT, `BufferedImage`, raster access and drawing | No window system or graphical desktop |
| Data and tools | XML parsing, writing and signatures, JDBC interfaces and parts of `javax.tools.JavaCompiler` | Database access and Java source compilation are incomplete. |
| Web applications | Servlet 6.1 routing, filters, listeners, sessions, async I/O and a JSP subset | JSP scriptlets and tag libraries are unsupported. |
| Jakarta APIs | JSON-P, annotations, dependency injection and parts of CDI Lite | CDI lifecycle and scope support is incomplete. |

Every registered `jakarta.*` runtime type also accepts its `javax.*` name
by default. Both names resolve to the same class. For additional Jakarta
types in the archive, javawc infers aliases unless a legacy class or Java SE
package takes precedence. See [namespace compatibility](docs/COMPATIBILITY.md#jakarta-namespace-compatibility).
Use `--no-javax-to-jakarta` to disable this mapping when compiling or running
an archive. Java SE packages such as `javax.crypto` retain their original names.

### API declaration coverage

The [Java SE 25 inventory](docs/JAVA_SE_25.md) compares the runtime's virtual
classfiles with public and protected declarations in OpenJDK 25. The totals
include desktop UI APIs outside JavaWC's headless scope.

| Declaration | Matched | OpenJDK 25 |
|---|---:|---:|
| Types | 1,407 | 4,293 |
| Methods and constructors | 12,502 | 40,500 |
| Fields | 1,244 | 7,819 |

All checked declarations match for Jakarta Servlet 6.1, Annotations 3.0,
Dependency Injection 2.0 and JSON Processing 2.1. Declaration counts alone
do not establish runtime behavior or specification compliance.

## Testing

Run the Rust tests from the repository root. The Java comparison scripts
also require a JDK. Use JDK 25 for the declaration inventory.

```sh
cargo test --locked
cargo build --locked --bin javawc-cli
bash tests/compare-runtime.sh --checksums
bash tests/compare-java-se.sh
```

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
