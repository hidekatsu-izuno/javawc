# javawc

`javawc` aims to compile Java source files (`.java`) directly into WebAssembly
modules (`.wasm`) that use WebAssembly Garbage Collection (WasmGC).

## Java parser

The parser in `src/java/` uses rust-peg to parse UTF-8 Java source files. It
defaults to Java 25 and also accepts Java 8, 11, 17, and 21 source.
[rust-peg](https://github.com/kevinmehall/rust-peg) ·
[Java Language Specification](https://docs.oracle.com/javase/specs/jls/se25/html/jls-19.html)

```sh
cargo run -- Example.java
cargo run -- --java-version 21 Example.java
cargo run -- --java-version 25 --enable-preview Example.java
cargo test
```

The CLI exits successfully after parsing the file and reports syntax errors with
the original line and column. `--enable-preview` enables Java 25's primitive
pattern and `instanceof` syntax.

```rust
use javawc::java::{JavaVersion, ParseOptions, parse};

let tree = parse(
    "class Example {}",
    ParseOptions {
        version: JavaVersion::Java21,
        ..ParseOptions::default()
    },
)
.expect("valid Java source");
```

The library returns a syntax tree and tokens with byte ranges in the original
source. Name resolution, type checking, and WasmGC code generation are future
compiler stages.

## License

Licensed under the [Apache License 2.0](LICENSE).
