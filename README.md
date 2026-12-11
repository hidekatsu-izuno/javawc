# javawc

`javawc` targets WebAssembly Garbage Collection (WasmGC) from compiled
Java application archives. Compile Java sources with your Java build tools
and pass the resulting JAR or WAR to `javawc-cli compile`. JavaWC recognizes
Spring Boot executable archives. The `compile` command and Rust archive
compilation APIs read JVM classfiles from those archives. JavaWC links
applications to a bundled Rust-backed headless Java runtime. The compatibility
target covers the Java SE modules aggregated by `java.se`, including headless
`java.desktop`. Coverage is in progress. JavaWC builds its own Rust runtime
implementations and uses Unicode and locale data from `src/runtime_data`.
`third_party/openjdk` and `third_party/tomcat` hold local reference material
for the Rust implementations and are excluded from the Cargo package. The
Rust build produces the `javawc-cli` binary used for both archive conversion
and execution.
[Java SE modules](https://docs.oracle.com/en/java/javase/25/docs/api/java.se/module-summary.html)

Headless AWT applications can query the graphics environment and its
headless status. Display-dependent screen and window bounds queries raise
`HeadlessException` with the selected Java release's message. Headless
`BufferedImage` supports pixel and rectangular RGB reads and writes in the
13 predefined image formats, including packed, grayscale, and indexed images.
The image's writable raster exposes the stored band samples and is also
available as its single writable tile. Subimages and translated raster views
share the pixel array and retain their own bounds and raster parent.
The images expose their color-model metadata, component sizes, packed masks,
and default palettes. Scalar raster transfers use Java's byte, short, or int
arrays with the format's packed layout or component order.
The predefined models convert between those transfer arrays and ARGB values
and expose the appropriate built-in color-space metadata.
`java.awt.Color` supports predefined colors, sRGB constructors, component
access, transparency, and brighter or darker variants.
Image graphics contexts support rectangular fill and clear operations,
one-pixel lines and rectangle outlines, source-over composition, translation,
independent context copies, and indexed-surface dithering. Rectangle clips
limit drawing and remain in device coordinates when the context is translated.
[Headless AWT comparison](tests/fixtures/HeadlessEnvironmentProbe.java)
· [BufferedImage comparison](tests/fixtures/HeadlessImageProbe.java)
· [Writable raster comparison](tests/fixtures/HeadlessRasterProbe.java)
· [Subimage comparison](tests/fixtures/HeadlessSubimageProbe.java)
· [Translated raster comparison](tests/fixtures/HeadlessTranslatedRasterProbe.java)
· [Writable tile comparison](tests/fixtures/HeadlessWritableTileProbe.java)
· [Color model comparison](tests/fixtures/HeadlessColorModelProbe.java)
· [Raster data elements comparison](tests/fixtures/HeadlessRasterDataProbe.java)
· [Color-model pixel comparison](tests/fixtures/HeadlessColorPixelProbe.java)
· [Color-model transfer comparison](tests/fixtures/HeadlessColorTransferProbe.java)
· [Color-space comparison](tests/fixtures/HeadlessColorSpaceProbe.java)
· [AWT color comparison](tests/fixtures/HeadlessColorProbe.java)
· [Headless graphics comparison](tests/fixtures/HeadlessGraphicsProbe.java)
· [Graphics clip comparison](tests/fixtures/HeadlessClipProbe.java)
· [Graphics stroke comparison](tests/fixtures/HeadlessStrokeProbe.java)

## Inspect a JAR or WAR

```sh
javawc-cli inspect --java-version 25 application.jar
javawc-cli inspect --java-version 17 application.war
```

Inspection identifies the archive layout, manifest entry points, application
classes, nested libraries, and their resource files. It reports classfile
versions and applies the selected Java release to multi-release JARs. For
Spring Boot, it reads the classpath index and retains each nested JAR as a
separate classpath entry within the deployment.
[Implementation plan](docs/PLAN.md)

## Run an application from a binary archive

```sh
javawc-cli compile app.jar -o app.wasm
javawc-cli run app.wasm -- first "two words"
javawc-cli run app.jar -- first "two words"
```

The binary command compiler uses `Main-Class` for an ordinary JAR and
`Start-Class` for a Spring Boot executable JAR or WAR. The result is a core Wasm command
that `javawc-cli` runs with embedded Wasmtime. Use `--java-version` on the
archive input to select Java 8, 11, 17, 21, or 25. Java 25 launch can also
select a no-argument or instance `main`.
For an ordinary JAR, `compile` and `run` follow local archive and directory
references in manifest `Class-Path` entries, including references in dependency
manifests. Directory entries end with a slash and contribute regular files.
Directory scanning skips symbolic links inside the class path directory.
Classes and resources follow the application class loader's search order.
The selected Java release also applies to multi-release dependencies.
[JAR manifest](https://docs.oracle.com/en/java/javase/25/docs/specs/jar/jar.html#main-attributes)
· [Java startup rules](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.1.4)
· [Manifest class path comparison](tests/fixtures/ManifestClassPathProbe.java)
· [Manifest directory comparison](tests/fixtures/ManifestDirectoryClassPathProbe.java)

On Linux, the embedded Wasmtime runtime caches native code for `run` and
`serve` in `$XDG_CACHE_HOME/javawc/aot` or `~/.cache/javawc/aot`, with a
per-user temporary directory as a fallback. The cache key covers the Wasm
bytes and Wasmtime's compilation settings. Subsequent processes map the same
`.cwasm` file and can share its executable pages. The application heap and
other mutable state remain per process. Running an archive directly still
converts the archive to Wasm before looking up the native code.
Set `JAVAWC_AOT_CACHE_DIR` to a private, host-only directory to override the
location. Use `run --no-aot-cache` or `serve --no-aot-cache` to disable
the cache for that launch.

Non-array reference types in descriptors retain their nominal identity when
the corresponding optional class is absent. When a compiled class's verified
use needs such a dependency, initialization can raise the Java linkage error
while load-only lookup remains available. A missing required superclass
still produces a link error during archive compilation.
[Optional descriptor comparison](tests/fixtures/OptionalReferenceLinkageProbe.java)
· [Optional verification comparison](tests/fixtures/OptionalVerificationProbe.java)

Linking a class defined at run time resolves its typed exception handlers
through its defining class loader. Missing handler classes raise
`NoClassDefFoundError` with the loader's `ClassNotFoundException` as the
cause. Handler classes must extend `Throwable`, and verification does not
initialize them. [Handler verification comparison](tests/fixtures/handler-verification/build.sh)

For classfiles at version 51 or later, the linker checks stack map frames,
operand kinds, reference and array assignability, and uninitialized objects
before method use. References that require a hierarchy check are resolved
through the defining loader without initializing the referenced classes.
Classes that fail verification can still be loaded without linking.
Reflective member lookup and class initialization then throw `VerifyError`.
[Bytecode verification comparison](tests/fixtures/bytecode-verification/build.sh)

Classfiles up to version 50 can use `jsr`, `jsr_w`, and `ret` for shared
`finally` code. The compiler tracks return addresses and local values for
each call site and emits ordinary Wasm branches for nested calls, returns,
and exception handlers. Version 50 methods without stack map frames also
use frame inference. [Legacy subroutine comparison](tests/fixtures/legacy-subroutines/build.sh)

Application arguments and string literals retain their UTF-16 code units.
The binary path implements `String.length`, `isEmpty`, `charAt`, `equals`,
`hashCode`, and `toString`, plus `System.exit`, `System.out`, and `System.err`.
It supports empty, copy, and UTF-16 character array `String` constructors.
The standard streams support `print` and `println` for strings, character
arrays, characters, booleans, `int`, and `long`, along with `println()`.
`System.in` uses a `BufferedInputStream` backed by WASI standard input in the
CLI. `System.setIn` replaces the Java stream. Buffered input supports mark,
reset, and bulk reads. The standard input availability estimate counts bytes
already buffered. Servlet deployments without a standard input see EOF.
`DataInputStream` reads big-endian primitive values, bulk byte ranges, and
modified UTF-8 through the underlying Java stream. `PushbackInputStream`
preserves bytes returned with `unread` and supports the lookahead used by
`DataInputStream.readLine()`.
[Data input comparison](tests/fixtures/DataInputStreamProbe.java)
· [Pushback comparison](tests/fixtures/PushbackInputStreamProbe.java)

`SequenceInputStream` reads a pair or enumeration of streams in order and
closes exhausted streams. It preserves partial reads and close failures.
Java 9 and later also support `transferTo`.
[Sequence input comparison](tests/fixtures/SequenceInputStreamProbe.java)

`DataOutputStream` writes Java binary values and modified UTF-8 through the
underlying output stream and tracks the number of bytes written.
[Data output comparison](tests/fixtures/DataOutputStreamProbe.java)

`ObjectInputStream` reads stream headers, block data, ordinary
`Serializable` objects, primitive and reference arrays, long strings,
enum constants, and class mirrors. It restores fields across the class
hierarchy, preserves sharing and cycles, and runs the first non-serializable
superclass constructor. Application-defined serialization hooks are in
progress.
[Object serialization input](https://docs.oracle.com/en/java/javase/25/docs/specs/serialization/input.html)

`ObjectOutputStream` writes primitive blocks, strings, and ordinary linked
`Serializable` objects. It writes fields in superclass order and uses stream
handles to preserve object identity and cycles across writes. It also supports
unshared writes and explicit handle resets.
[Object serialization output](https://docs.oracle.com/en/java/javase/25/docs/specs/serialization/output.html)

`ZipInputStream` reads stored and deflated entries from an application
stream, including signed and unsigned data descriptors. Deflate decoding is
incremental, and the runtime validates entry sizes and CRCs at the entry
boundary. ZIP64 local sizes and Java 25's explicit ZIP64 data descriptors
are supported.
[ZipInputStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/zip/ZipInputStream.html)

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
[JAR stream implementation](src/wasm/bytecode/zip_reader/jar_input.rs)

`ZipOutputStream` writes stored and deflated entries incrementally to a Java
output stream. It validates entry sizes and CRCs, writes data descriptors when
needed, and streams the central directory at completion.
[ZIP output comparison](tests/fixtures/ZipOutputStreamProbe.java)

`InflaterInputStream` uses the supplied Java inflater or creates and owns its
own. `GZIPInputStream` validates headers, checksums, and member lengths and
reads concatenated GZIP members with the selected Java release's behavior.
[GZIP input comparison](tests/fixtures/GzipInputStreamProbe.java)

`Inflater` and `Deflater` share the Rust compression backend. Both support
incremental input and output, raw and wrapped streams, preset dictionaries,
reset, and explicit release. Java 11 and later also provide the
`ByteBuffer` overloads, which update the buffer's position as bytes move.
[Inflater](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/zip/Inflater.html)
· [Deflater](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/zip/Deflater.html)

`CharsetDecoder.decode(ByteBuffer)` supports the six standard charsets and
Windows-1252, including error actions and buffer positions. `InputStreamReader`
retains partial input across stream reads and respects a supplied decoder's
error actions. Public incremental decoder operations and custom charset
providers are in progress.
[Charset decoder comparison](tests/fixtures/CharsetDecoderProbe.java)
· [Input reader comparison](tests/fixtures/InputStreamReaderProbe.java)

`CharsetEncoder` writes the six standard charsets and Windows-1252 into Java
byte buffers. Its incremental operations preserve partial surrogate pairs,
advance the input and output positions by the units consumed and written,
and apply the configured malformed-input and unmappable-character actions.
[Charset encoder comparison](tests/fixtures/CharsetEncoderProbe.java)

`Charset.aliases()` exposes an immutable set of the aliases supplied by the
selected Java release for supported built-in charsets. It also supports aliases
provided by application `Charset` subclasses.
[Charset alias comparison](tests/fixtures/CharsetAliasesProbe.java)

`BufferedReader` buffers UTF-16 characters from any Java `Reader`. It handles
line endings across buffer boundaries, mark/reset, skipping, bulk reads, and
lazy line streams that preserve `IOException` as the cause of
`UncheckedIOException`. The default skipping operation uses the protected
`Reader.lock` monitor and reuses its character buffer. `Reader` also provides
`CharBuffer` reads. Java 11 and later support `nullReader()` and
`transferTo(Writer)`. Java 25 adds `Reader.of(CharSequence)`,
`readAllAsString()`, and `readAllLines()`.
[BufferedReader comparison](tests/fixtures/BufferedReaderProbe.java)
· [Reader monitor comparison](tests/fixtures/ReaderLockProbe.java)

`URLEncoder` and `URLDecoder` encode and decode form fields using the supplied
charset or the selected Java release's default charset.
[Form encoding comparison](tests/fixtures/UrlEncoderProbe.java)
· [Form decoding comparison](tests/fixtures/UrlDecoderProbe.java)

`PipedReader` and `PipedWriter` transfer characters through a bounded buffer.
Reads and writes can wait for the peer, report interruption, and distinguish
an orderly end of input from a broken pipe.
[Character pipe comparison](tests/fixtures/PipedCharacterStreamsProbe.java)

`StreamTokenizer` keeps its position in the supplied Java input stream or
reader and exposes the configured syntax, line number, and token fields.
[Tokenizer comparison](tests/fixtures/StreamTokenizerProbe.java)

Framework startup, dynamic class definition, and the rest of the Java
standard library on the binary path are in progress.

The binary compiler lowers Java 9+ `StringConcatFactory` call sites using
both `makeConcat` and `makeConcatWithConstants`. It copies literal and operand
text into one UTF-16 result array. Java 8 bytecode uses the runtime's
`StringBuilder` implementation and supports the append overloads emitted by
`javac`. Reference conversion calls compiled `toString()` overrides and
supported runtime implementations. Default object identity strings remain in
progress.
[StringConcatFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/StringConcatFactory.html)

Decimal output from `Float` and `Double`, `Formatter`, string concatenation,
and the Jakarta JSON builders follows the selected Java release. The source
compiler uses the same release-specific conversion when folding
floating-point concatenations.
[Decimal conversion](src/wasm/strings.rs)

`String.toCharArray()` returns a copy of the UTF-16 contents. In archives that
use `String.intern()`, literals and application-created strings participate in
the same weak intern table within each compatible WasmGC string type.
`String.getChars()` copies a UTF-16 range into the caller's array and uses the
selected Java release's bounds checks. `StringBuilder.setLength()` and
`StringBuffer.setLength()` preserve the retained prefix and fill newly exposed
positions with zero characters. `String.isBlank()` uses Java whitespace
classification and is available from Java 11 onward in the supported profiles.
[String copy and resize comparison](tests/fixtures/StringCopyAndResizeProbe.java)

`String.contentEquals` compares UTF-16 contents directly and holds the
`StringBuffer` monitor for the duration of the comparison. It uses
`length()` and `charAt()` for custom `CharSequence` implementations.
[String.contentEquals](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html#contentEquals(java.lang.CharSequence))

`LambdaMetafactory` call sites compile to WasmGC objects that hold the
captured values. Lambdas and static, bound, unbound, and constructor method
references share the regular interface dispatch and method bodies.
`altMetafactory` supports additional marker interfaces and bridge
signatures. The runtime supplies the abstract method declarations for
`java.util.function`, `Runnable`, `Callable`, and `Comparator`. Lambda
serialization, standard functional-interface default methods, and general
`invokedynamic` bootstrap execution remain in progress.
[LambdaMetafactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/LambdaMetafactory.html)

The archive compiler lowers Java 21 and 25 type and enum pattern switches,
including record deconstruction and dispatch that resumes after a failed
guard. With `--enable-preview`, it also supports the Java 17 preview
encoding and Java 25 primitive pattern switches and `instanceof` testing
conversions. Java 25 patterns include numeric and boolean selectors and
primitive tests within record patterns.
[SwitchBootstraps](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/runtime/SwitchBootstraps.html)
· [Primitive pattern comparison](tests/fixtures/PrimitiveSwitchProbe.java)

The compiler resolves classfile dynamic constants loaded by `ldc`,
`ldc_w`, and `ldc2_w`. For `ConstantBootstraps`, it
supports null, primitive class, enum, static final, explicit casts, and static,
constructor, virtual, interface, and special method handles. Special handles
use the lookup class to resolve super calls and private methods. Field handles
read and write instance and static fields, applying access checks and initializing
the declaring class before static access. Variable-arity handles collect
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
different exception detail messages from OpenJDK. The cache retains the
signatures for the lifetime of the Wasm instance. Runtime member lookup through
`Lookup`, method handle arguments, and custom `invokedynamic` remain in progress.
[ConstantBootstraps](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/invoke/ConstantBootstraps.html)
· [Dynamic constant comparison](tests/fixtures/DynamicConstantProbe.java)
· [Cast and method handle comparison](tests/fixtures/DynamicConstantExtensionProbe.java)
· [Variable-arity handle comparison](tests/fixtures/DynamicConstantVarargsProbe.java)
· [Field handle comparison](tests/fixtures/DynamicConstantFieldProbe.java)
· [Special method handle comparison](tests/fixtures/DynamicConstantSpecialProbe.java)
· [Application bootstrap comparison](tests/fixtures/ApplicationBootstrapProbe.java)
· [MethodType constant comparison](tests/fixtures/MethodTypeConstantProbe.java)
· [MethodType factory comparison](tests/fixtures/MethodTypeFactoryProbe.java)
· [MethodType transformation comparison](tests/fixtures/MethodTypeTransformProbe.java)
· [MethodType descriptor comparison](tests/fixtures/MethodTypeDescriptorProbe.java)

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
· [ArrayList sublist comparison](tests/fixtures/ArrayListSubListProbe.java)
· [ArrayList bulk operation comparison](tests/fixtures/ArrayListBulkProbe.java)
· [Predicate removal comparison](tests/fixtures/ArrayListRemoveIfProbe.java)
· [Membership removal comparison](tests/fixtures/ArrayListMembershipProbe.java)

On Java 21 and later, `List.reversed()` exposes a live view with reverse
indexing and traversal. The view writes through to the backing list, preserves
its random-access marker, and returns the original list when reversed again.
It supports reversed list iterators, typed array conversion, sorting, and
subranges when the backing list supports `subList()`. The covariant
`LinkedList.reversed()` overload returns a view usable as a `LinkedList`,
`List`, `Deque`, or `SequencedCollection`.
[Reverse list comparison](tests/fixtures/ReversedListProbe.java)
· [Reverse linked list comparison](tests/fixtures/ReversedLinkedListProbe.java)

`List.of` supports the fixed-arity and varargs factories. `List.copyOf`
copies mutable input and can reuse a list from these factories. Both reject
null elements, and an array passed to `List.of` is copied. The factories
share their empty list. `Stream.toList()` retains null elements and shares
its own empty list.
[Immutable list factory comparison](tests/fixtures/ImmutableListFactoriesProbe.java)
· [Stream list comparison](tests/fixtures/ImmutableStreamListProbe.java)

`ArrayList.spliterator()` splits the backing array into index ranges in
constant time. It sees changes before binding and detects structural changes
at the same traversal points as OpenJDK. Sublist spliterators bind eagerly
in Java 8 and bind to their view on first use in Java 11 and later.
[ArrayList spliterator comparison](tests/fixtures/ArrayListSpliteratorProbe.java)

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
· [AbstractList sublist comparison](tests/fixtures/AbstractListSubListProbe.java)
· [AbstractCollection array comparison](tests/fixtures/AbstractCollectionArrayProbe.java)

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
· [Priority queue comparison](tests/fixtures/PriorityQueueProbe.java)
· [Traversal and bulk operations on Java 8, 11, 17, 21, and 25](tests/fixtures/PriorityQueueTraversalProbe.java)

Application implementations of `SortedSet` and `NavigableSet` support
the read-only `Collections` wrappers, which share their backing sets and
preserve ordered traversal and range queries. `SortedSet.spliterator()`
exposes the source comparator. On Java 21 and later, `NavigableSet.reversed()`
delegates to `descendingSet()` through the sequenced interfaces as well.
The default reversal for non-navigable sorted sets remains in progress.
[Java SortedSet](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/SortedSet.html)
· [Sorted collection comparison](tests/fixtures/SortedSetProbe.java)
· [Sequenced navigation comparison](tests/fixtures/NavigableSetSequencedProbe.java)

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
· [Tree set comparison](tests/fixtures/TreeSetProbe.java)
· [Range view comparison](tests/fixtures/TreeSetRangeProbe.java)

`TreeMap` shares the AVL tree operations used by `TreeSet`. It supports
comparator-based ordering, navigation snapshots, and backed key, value, and
entry views. Entry iteration supports `setValue()` and fail-fast removal.
Object streams support trees and standard comparators. The stream preserves
tree ordering, comparator identity, and references shared with other objects.
[TreeMap comparison](tests/fixtures/TreeMapProbe.java)
· [Spliterator comparison](tests/fixtures/TreeSetSpliteratorProbe.java)
· [Tree serialization comparison](tests/fixtures/SerializedTreesProbe.java)

`LinkedList` uses doubly linked WasmGC nodes and implements indexed access,
bulk insertion, deque operations, typed array copies, and fail-fast list
and descending iterators. Cloning keeps the concrete subclass and copies the
nodes. Sublist and reversed views share the original list. The spliterator
binds on first use, follows the live nodes, and copies split prefixes to
independent arrays in growing batches. Object streams preserve node contents
in list order and support shared references and cycles.
[LinkedList](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/LinkedList.html)
· [LinkedList spliterator comparison](tests/fixtures/LinkedListSpliteratorProbe.java)
· [List serialization comparison](tests/fixtures/SerializedListsProbe.java)

`ArrayDeque` uses a circular WasmGC reference array. It supports operations
at both ends, removal by occurrence, forward and descending iteration,
bulk operations, typed array copies, cloning, and a late-binding
spliterator. Java 21 and 25 also support a live `Deque.reversed()` view.
Object streams preserve queue order, subclasses, and shared references.
Spliterators for reversed views remain in progress.
[ArrayDeque](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/ArrayDeque.html)
· [Deque serialization comparison](tests/fixtures/SerializedArrayDequeProbe.java)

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
with arrays and `ByteBuffer`. `LongBuffer`, streams, and serialization
remain in progress.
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
guard, and recursive updates raise `IllegalStateException`. Parallel Java
threads, parallel bulk operations, and serialization remain in progress.
[ConcurrentHashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/concurrent/ConcurrentHashMap.html)

`StreamSupport.stream(Spliterator, boolean)` creates a lazy reference stream
from the supplied spliterator. `Collection.stream()` and `parallelStream()`
use the collection's actual `spliterator()`, including subclass overrides.
On Java 11 and later, `count()` can use an exact size supplied by a sized
spliterator. The runtime preserves the requested parallel mode for
`isParallel()`. Parallel execution remains in progress.
[StreamSupport](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/stream/StreamSupport.html)
· [Collection stream comparison](tests/fixtures/CollectionStreamSpliteratorProbe.java)

`Stream.concat()` claims both inputs and traverses them in encounter order.
Its spliterator propagates the common characteristics and accounts for size
overflow. Closing the result closes both inputs in order and preserves the
second failure as a suppressed exception.
[Reference stream concatenation comparison](tests/fixtures/ReferenceStreamConcatProbe.java)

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
traversal or a spliterator query needs the source. `LongStream.concat` keeps
input order and closes the two inputs in that order. Parallel execution,
splitting intermediate pipelines, and the remaining primitive-stream
operations are in progress.

`LongStream.builder()` preserves insertion order and seals the builder after
`build()`. On Java 17 and newer targets, `mapMulti()` expands elements without
boxing. A directly attached traversal, search, or match terminal consumes
emissions from the mapper as they arrive. Other pipelines buffer one mapper
invocation at a time, which can change when downstream callbacks run.
[LongStream](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/stream/LongStream.html)

`Stream.mapToDouble` supplies a lazy primitive pipeline. `DoubleStream`
supports filtering, mapping, traversal, short-circuit matching, extrema,
array collection, reduction, and compensated statistics. When a terminal
preserves an input value, its signed zero or NaN payload survives the
pipeline. Parallel execution remains in progress.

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
· [Spliterator comparison](tests/fixtures/WeakHashMapSpliteratorProbe.java)

The archive command schedules platform threads cooperatively using Wasm
stack switching. Threads share WasmGC objects and class state. The runtime
supports daemon lifetimes, joining, sleeping, interruption, and reentrant
object, array, and class monitors. `Object.wait` releases the monitor and
restores its ownership and depth before returning or throwing
`InterruptedException`. Concurrent requests to initialize a class wait for
its initializer, then use the initialized class or raise
`NoClassDefFoundError` if the initializer failed. A recursive request from
the initializing thread can access the class while initialization is in
progress. Thread scheduling during Servlet invocations and concurrent host
I/O remain in progress.
[JVM monitor instructions](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-6.html#jvms-6.5.monitorenter)
· [Class initialization](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.4.2)

`Runtime.getRuntime()` exposes shutdown hook registration and removal.
The command scheduler runs registered hooks as Java threads at normal
termination or when Java requests orderly exit. `Runtime.halt()` terminates
immediately. The command returns the requested exit status.
[Shutdown comparison](tests/fixtures/RuntimeShutdownProbe.java)

`Runtime.freeMemory()`, `totalMemory()`, and `maxMemory()` report the current
WasmGC allocation space, heap capacity, and backing memory limit. `Runtime.gc()`
requests collection from Wasmtime.
[Runtime](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Runtime.html)

`Runtime.runFinalization()` and `System.runFinalization()` run finalizers
pending in the copying collector. Archive objects become eligible after
their `Object` constructor completes, and an object resurrected by its
finalizer is finalized only once. The command scheduler also runs pending
finalizers on a daemon thread.
[Finalization comparison](tests/fixtures/FinalizationProbe.java)

`PhantomReference` joins its queue after the referent becomes phantom
reachable. This also accounts for objects that are resurrected during
finalization. `ReferenceQueue.remove()` suspends the Java thread until a
reference is available, the timeout expires, or the thread is interrupted.
[Reference queue comparison](tests/fixtures/ReferenceQueueWaitProbe.java)

`Cleaner` runs registered actions explicitly through `Cleanable.clean()`
or after collection through a daemon thread. It accepts a custom thread
factory and invokes each action at most once.
[Cleaner comparison](tests/fixtures/CleanerProbe.java)

`ManagementFactory.getOperatingSystemMXBean()` provides host identity,
processor count, system load, and the `java.lang:type=OperatingSystem` JMX name.
On Linux, the extended bean also exposes memory and swap sizes, process CPU
time, and sampled CPU loads. Additional management beans and JMX server
operations are in progress.
[OperatingSystemMXBean](https://docs.oracle.com/en/java/javase/25/docs/api/java.management/java/lang/management/OperatingSystemMXBean.html)

`ManagementFactory.getThreadMXBean()` snapshots live platform threads.
Thread information includes stack traces, the monitor a blocked thread is
waiting to acquire, its owner, the acquisition frames of held monitors, and
held exclusive synchronizers. Deadlock detection follows both Java monitor
and ownable synchronizer dependencies.
[Thread information comparison](tests/fixtures/ThreadInfoProbe.java)
· [Deadlock and synchronizer comparison](tests/fixtures/DeadlockProbe.java)

Java 21 and later support virtual and platform thread builders, reusable
thread factories, and `Thread.startVirtualThread`. Virtual threads can
inherit thread-local values and use duration-based sleep and join. Both
kinds of thread support per-thread and default uncaught exception handlers.
[Thread builder comparison](tests/fixtures/ThreadBuilderProbe.java)

`ManagementFactory.getGarbageCollectorMXBeans()` exposes the Wasmtime copying
collector and its heap. The bean reports completed collections and time spent
doing GC work, including collections triggered by guest allocations.
[Garbage collector comparison](tests/fixtures/GarbageCollectorProbe.java)

`NotificationBroadcasterSupport` delivers JMX notifications over a snapshot
of its registrations. It supports filters, listener removal by identity, and
dispatch through a supplied executor.
[JMX notification comparison](tests/fixtures/JmxNotificationProbe.java)

`Timer` runs its tasks in order on one Java thread. It supports one-shot,
fixed-delay, and fixed-rate scheduling, daemon timers, task cancellation,
and purging cancelled tasks. When its owner is collected, the worker finishes
queued tasks and exits when the queue empties.
[Timer comparison](tests/fixtures/TimerProbe.java)
· [Timer cleanup comparison](tests/fixtures/TimerReaperProbe.java)

`TimeUnit` converts between all seven units with truncation toward zero
and saturation at the limits of `long`. Java 11 and later also convert from
`Duration`, including fractional seconds. Timed sleep, join, and monitor
wait use the same scheduler operations as their corresponding Java methods.
`ChronoUnit` interoperability remains in progress.
[Time unit comparison](tests/fixtures/TimeUnitProbe.java)

`Executors` supplies fixed, cached, single-threaded, and scheduled pools with
reusable platform workers. `FutureTask` exposes task results, failures, and
cancellation. Executor bulk operations use the supplied executor and wait for
their futures or a successful task. Scheduled pools support delayed and
periodic tasks, cancellation policies, and orderly or immediate shutdown.
Executor wrappers preserve the delegate's behavior while exposing only the
executor interfaces. An unreachable single-threaded wrapper shuts down its
pool through finalization on Java 8 through 17 and through a cleaner on
Java 21 and 25.
[Thread pool comparison](tests/fixtures/ThreadPoolProbe.java)
· [Bulk executor comparison](tests/fixtures/ExecutorBulkProbe.java)
· [Scheduled executor comparison](tests/fixtures/ScheduledPoolProbe.java)
· [Single-threaded scheduler comparison](tests/fixtures/SingleScheduledExecutorProbe.java)
· [Executor cleanup comparison](tests/fixtures/ExecutorCleanupProbe.java)

`CountDownLatch` releases all waiters when its count reaches zero. Its timed
and untimed waits support interruption, and monitor synchronization on the
latch object is independent of its wait queue.
[Countdown latch comparison](tests/fixtures/CountDownLatchProbe.java)

`ThreadLocal` and `InheritableThreadLocal` store values per Java thread
with weak identity keys. A thread keeps independent ordinary and inheritable
tables. Construction copies inherited values through `childValue()`, and
termination releases both tables. `withInitial()` runs its supplier lazily.
[`ThreadLocal` comparison](tests/fixtures/ThreadLocalProbe.java)

`ReentrantLock` tracks ownership and reentrant depth separately from Java
object monitors. It supports fair acquisition, timed and interruptible
acquisition, and queue inspection. Conditions release and restore the full
hold count and transfer signalled waiters to the acquisition queue.
[Lock and condition comparison](tests/fixtures/ReentrantLockProbe.java)

`AtomicBoolean` reads and updates its WasmGC field without a scheduling
point. It supports compare-and-set and exchange, including the Java 9
access-mode APIs, within the owning WasmGC store.
[`AtomicBoolean` comparison](tests/fixtures/AtomicBooleanProbe.java)

`AtomicInteger` and `AtomicLong` support arithmetic, exchange, and callback
updates within the owning WasmGC store. A callback update retries if its
original value differs from the value at commit.
[`AtomicInteger` and `AtomicLong` comparison](tests/fixtures/AtomicNumberProbe.java)
· [Java 9 access-mode comparison](tests/fixtures/AtomicNumberModesProbe.java)

`AtomicIntegerArray` and `AtomicLongArray` copy their constructor input and
keep the primitive values in WasmGC storage. They implement indexed exchange,
arithmetic, callback updates, and the Java 9 access modes within the owning store.
[AtomicLongArray comparison](tests/fixtures/AtomicLongArrayProbe.java)

`AtomicReferenceArray` supports indexed identity comparisons, atomic
updates, and reflective access to the backing array.
[AtomicReferenceArray comparison](tests/fixtures/AtomicReferenceArrayProbe.java)

`ConcurrentLinkedQueue` supports FIFO operations, weakly consistent
iteration, and live spliterators.
[Queue comparison](tests/fixtures/ConcurrentLinkedQueueProbe.java)
· [Spliterator comparison](tests/fixtures/ConcurrentLinkedQueueSpliteratorProbe.java)

`ConcurrentLinkedDeque` supports operations at both ends, weakly consistent
forward and reverse iterators, and a late-binding spliterator. Bulk insertion
validates the input before linking the new nodes into the deque.
[Concurrent deque comparison](tests/fixtures/ConcurrentLinkedDequeProbe.java)

`ThreadLocalRandom` keeps its seed with the current Java thread while sharing
the generator object. It supports scalar generation, including bounded `int`
and `long` ranges that span the signed overflow boundary.
[Thread-local random comparison](tests/fixtures/ThreadLocalRandomProbe.java)

`LongAdder` and `DoubleAdder` store the sum in the owning WasmGC store. They
support updates, reset and sum-then-reset, and numeric conversions. Operations
that delegate to an overridable Java method preserve virtual dispatch.
[Adder comparison](tests/fixtures/AdderProbe.java)

`AtomicReference` compares WasmGC reference identity for compare-and-set and
compare-and-exchange. Functional updates retry after a competing replacement.
Java 9 and later expose the access-mode methods.
[`AtomicReference` comparison](tests/fixtures/AtomicReferenceProbe.java)
· [Reference access-mode comparison](tests/fixtures/AtomicReferenceModesProbe.java)

`OptionalInt` stores primitive `int` values in WasmGC and supports callback
operations and the checked exception supplied to `orElseThrow(Supplier)`.
The `IntStream` pipeline remains in progress.
[OptionalInt comparison](tests/fixtures/OptionalIntProbe.java)
· [Java 11 OptionalInt comparison](tests/fixtures/OptionalIntModernProbe.java)

`StringTokenizer` tracks its position and delimiter set across calls. It can
return delimiters as tokens, recognizes supplementary characters and unpaired
UTF-16 surrogates, and supports traversal through `Enumeration`.
[StringTokenizer comparison](tests/fixtures/StringTokenizerProbe.java)

`Scanner` reads a string source with line iteration, regex delimiters, and
token lookahead. `CharArrayWriter` supports reusable character buffers, an
independent array snapshot, and transfer to another `Writer`.
[Scanner comparison](tests/fixtures/ScannerProbe.java)
· [CharArrayWriter comparison](tests/fixtures/CharArrayWriterProbe.java)

`UUID` stores both 64-bit words in WasmGC. It supports the selected release's
string parsing, time-based field access, comparison, and generation of name-
based and random UUIDs. Native Rust handles standard UUID text with fixed-width
hex conversion and applies Java's parsing rules to other forms. The generation
factories use the platform OpenSSL runtime. Object streams preserve both words
and repeated references and interoperate with OpenJDK byte for byte.
[UUID comparison](tests/fixtures/UuidProbe.java)
· [UUID object stream comparison](tests/fixtures/UuidSerializationProbe.java)

`Base64` implements the standard, URL-safe, and MIME encodings for byte arrays,
strings, and `ByteBuffer`. The native Rust codec converts complete groups in
bulk and transfers byte arrays in contiguous ranges. Decoding preserves the
source buffer's position on failure and applies Java's partial-write rules to a
supplied destination array.
Encoder and decoder wrappers process Java streams incrementally. The decoder
leaves the underlying bytes after terminal padding available to its caller.
[Base64 comparison](tests/fixtures/Base64Probe.java)
· [Base64 stream comparison](tests/fixtures/Base64StreamProbe.java)

`CopyOnWriteArrayList` publishes immutable snapshots for indexed and bulk
updates. Its iterators, spliterators, and streams traverse the snapshot they
captured. Cloning preserves the runtime subclass and gives the clone an
independent writer lock.
[Copy-on-write comparison](tests/fixtures/CopyOnWriteArrayListProbe.java)

`CopyOnWriteArraySet` uses the same snapshot storage for traversal and
publishes additions through conditional insertion. Its iterators preserve
the order and membership of the captured snapshot.
[Copy-on-write set comparison](tests/fixtures/CopyOnWriteArraySetProbe.java)

`ConcurrentMap` default updates use the implementation's conditional
`putIfAbsent`, `replace`, and `remove` methods. They retry after a competing
update when required. Default traversal skips invalidated entries, and
`replaceAll` delegates traversal through the implementation's `forEach`.
[`ConcurrentMap` defaults comparison](tests/fixtures/ConcurrentMapDefaultsProbe.java)

`ConcurrentSkipListMap` provides comparator-ordered navigation and atomic
conditional updates. Its backed collection views support weakly consistent
ordered traversal.
[Concurrent sorted map comparison](tests/fixtures/ConcurrentSortedMapProbe.java)

`PriorityBlockingQueue` uses a comparator-ordered heap in WasmGC. Waiting
consumers support timeouts and interruption, `drainTo` transfers in priority
order, and snapshot iterators remove by reference identity. Its spliterator
binds to a snapshot at first traversal or splitting.
[Priority blocking queue comparison](tests/fixtures/PriorityBlockingQueueProbe.java)
· [Traversal comparison](tests/fixtures/PriorityBlockingTraversalProbe.java)

`Collections.min` and `Collections.max` follow iterator order with natural or
comparator ordering. They preserve the first element in a tie.
[Collection extrema comparison](tests/fixtures/CollectionsExtremaProbe.java)

`AtomicIntegerFieldUpdater` and `AtomicLongFieldUpdater` operate on declared
volatile fields in the Java object. They check access against the factory
caller and retry function-based updates when another operation changes the
field.
[Integer field comparison](tests/fixtures/IntegerFieldUpdaterProbe.java)
· [Long field comparison](tests/fixtures/LongFieldUpdaterProbe.java)

`Externalizable`, `ObjectInput`, `ObjectOutput`, `DataInput`, and `DataOutput`
are available as Java interfaces with their declared checked exceptions.
Calls dispatch to application implementations. Java object-stream formats
remain in progress.
[Object I/O interface comparison](tests/fixtures/ObjectIoInterfacesProbe.java)

`ClassLoader.getResourceAsStream`, `getSystemResourceAsStream`, and
`Class.getResourceAsStream` read files embedded in the Wasm artifact.
Lookup uses the archive classpath and selected Java release. A Spring Boot
application loader checks its parent before the application and nested
libraries. Streams read their requested range directly from the embedded data.

`ClassLoader.getResource`, `ClassLoader.getResources`, their static system
variants, and `Class.getResource` expose the same embedded resources as
`URL` objects. Enumeration includes every visible matching entry in lookup
order. Each `URL.openStream()` call opens a fresh stream for that entry.
The artifact supplies `jar:javawc:` addresses for its embedded resources.
[ClassLoader resource lookup](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/ClassLoader.html#getResources(java.lang.String))

`URLClassLoader` resolves class and resource entries in embedded archives,
including the entry selected for a multi-release JAR. Its resource enumerations
retain a prefetched result when the loader closes. Closing the loader releases
cached JAR handles and their dependent streams.
[Embedded loader implementation](src/wasm/bytecode/resource/url_loader.rs)

`ClassFileTransformer` exposes both transform methods on Java 11 and later.
The module-aware default method forwards to the loader-based overload. Java 8
exposes the single abstract transform method.
[Transformer comparison](tests/fixtures/ClassFileTransformerProbe.java)
· [Module-aware transformer comparison](tests/fixtures/ModuleClassFileTransformerProbe.java)

HTTP and HTTPS URL connections expose response streams, indexed headers, and
connect and read timeouts. Opening an output stream with `setDoOutput(true)`
changes the default GET method to POST. Requests can buffer their body or
stream it with a fixed length or chunked encoding. A streaming request that
would need to replay its body after a redirect or authentication challenge
reports `HttpRetryException` and preserves the received status.
[Buffered uploads](tests/fixtures/UrlConnectionOutputProbe.java)
· [Streaming uploads](tests/fixtures/UrlConnectionStreamingProbe.java)
· [Streaming retries](tests/fixtures/UrlConnectionRetryProbe.java)

Legacy HTTP and HTTPS connections answer server Basic challenges through the
default `Authenticator` or the authenticator set on a connection (Java 9+).
The callback receives the responding host, peer address, port, URL, and realm.
Successful credentials can be reused within the server's protection space,
including on a streaming request before the body is sent.
[Default authenticator](tests/fixtures/UrlBasicAuthenticationProbe.java)
· [Connection authenticator](tests/fixtures/UrlAuthenticatorInstanceProbe.java)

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
[Module resource lookup](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/Module.html#getResourceAsStream(java.lang.String))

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

The default `ClassLoader.loadClass` holds the monitor returned by
`getClassLoadingLock` throughout delegation. Ordinary loaders lock the
loader instance. Registered parallel-capable loaders use a separate lock for
each binary class name. The runtime records successful `Class.forName`
lookups for the initiating loader and exposes them through `findLoadedClass`.

The byte-array and `ByteBuffer` overloads of `ClassLoader.defineClass` read the
supplied class file and create a class with its defining loader's identity.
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
· [Runtime-defined hierarchy comparison](tests/fixtures/DefinedHierarchyProbe.java)
· [Application and runtime-defined hierarchy comparison](tests/fixtures/LinkedHierarchyProbe.java)
· [Symbolic dependency comparison](tests/fixtures/LinkedDependencyProbe.java)
· [Same-name class loader comparison](tests/fixtures/LoaderCollisionProbe.java)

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
inaccessible produces `IllegalAccessError` at the Java operation. Dynamic
module layers, runtime changes to module access, and additional system
services and providers defined at run time remain in progress.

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

`Module.canRead`, `canUse`, `isExported`, and `isOpen` report the resolved
module relationships and launcher overrides. Package checks distinguish
unqualified declarations from access granted to a particular module or to
unnamed modules. Named-module package membership includes packages recorded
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
source. When nested JARs share a package, the first class the archive loader
materializes or initializes establishes its metadata, and a conflicting
sealing declaration raises `SecurityException` on class use. Named archive
modules use their module location for sealing.
[JAR package sealing](https://docs.oracle.com/en/java/javase/25/docs/specs/jar/jar.html#package-sealing)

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
release's classfile flag definitions. Descriptor builders are in progress.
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
[Class modifier comparison](tests/fixtures/ClassModifiersProbe.java)

`MethodHandles.lookup()` uses the caller's linked class for ordinary and
reflective invocation. `publicLookup()` shares the public lookup object and
reports the selected Java release's access modes.
[Lookup factory comparison](tests/fixtures/LookupFactoryProbe.java)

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
· [Runtime-defined reference comparison](tests/fixtures/DefinedReferenceMethodProbe.java)
· [Runtime-defined instance comparison](tests/fixtures/DefinedInstanceProbe.java)
· [Runtime-defined method comparison](tests/fixtures/DefinedMethodProbe.java)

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
are supported. Virtual calls resolve across the classes allocated by the
compiled code. The CLI entry exposes primitive parameters and results.
The binary entry path runs on one guest thread.

Interface calls select a class implementation or a maximally specific
default method. The compiler handles interface `super` calls, static and
private interface methods, and bridge methods generated by `javac` for
generics. Class initialization visits the superclass and applicable
superinterfaces in JVM order. Interface calls check the actual receiver at
runtime and throw Java exceptions when method selection fails.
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

`String.indexOf` and `lastIndexOf` search UTF-16 code units. Integer arguments
can match supplementary code points, and Java 21 and later support the
bounded `indexOf` overloads without allocating a substring.
[String search](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/String.html#indexOf(int,int,int))

`Pattern` and `Matcher` compile and run Java regular expressions in the Rust
runtime. Match regions and capture offsets use UTF-16 units, including
unpaired surrogates. The runtime supports lookahead, lookbehind,
backreferences, greedy and reluctant quantifiers, possessive quantifiers,
and atomic groups. `String` regex methods and NIO path matchers share the
engine. Canonical equivalence, parts of Java's Unicode property vocabulary,
regex streams, and function-based replacements remain in progress.
[Pattern](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Pattern.html)
· [Matcher](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/regex/Matcher.html)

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
private-use subtags, and legacy aliases. Language and country display names
use the data for the selected Java release.
[Locale tag comparison](tests/fixtures/LocaleParsingProbe.java)
· [Locale display-name comparison](tests/fixtures/LocaleDisplayNamesProbe.java)

`Currency` provides canonical ISO currency values with release-specific
numeric codes, minor units, locale symbols, and display names. `WeekFields`
returns the locale-specific first weekday and minimum days in the first
week, including the Unicode weekday and region overrides where supported.
Its temporal fields compute localized week values and ranges for ISO local
dates. Week-based-year and quarter-year arithmetic uses the same date rules.
[Currency comparison](tests/fixtures/CurrencyProbe.java)
· [Week definition comparison](tests/fixtures/WeekFieldsProbe.java)
· [Computed week comparison](tests/fixtures/ComputedWeekFieldsProbe.java)

Primitive and reference arrays use WasmGC array storage. The binary path
supports array loads and stores, rectangular and partially allocated
multidimensional arrays, covariant casts, `Cloneable`, `Serializable`,
and shallow array cloning. `System.arraycopy` handles overlapping ranges
and preserves the copied prefix if an element fails the destination type
check. [JVM array instructions](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-6.html)
· [System.arraycopy](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/System.html#arraycopy(java.lang.Object,int,java.lang.Object,int,int))

`Arrays.copyOf` and `Arrays.copyOfRange` preserve the original array class
unless the caller supplies a destination class. The runtime also supplies
whole-array and ranged `fill` and `equals`, and computes content hashes and
deep equality for nested arrays. Java 11 and later targets include the
ranged and comparator-based `equals` overloads. Whole-array and ranged
`sort` and `binarySearch` cover primitive and reference arrays, including
floating-point NaN ordering, signed zero, and reference comparators.
[Arrays](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Arrays.html)
· [Array ordering comparison](tests/fixtures/ArraysOrderProbe.java)

`Collections.binarySearch` supports natural and custom ordering. Large
sequential lists use one list iterator, while indexed lists use `get`.
[List search comparison](tests/fixtures/CollectionsBinarySearchProbe.java)

`Collections.fill`, `copy`, `replaceAll`, and `rotate` select indexed access
or list iterators using the selected Java release's thresholds. Changes
through a list view apply to its backing list.
[List mutation comparison](tests/fixtures/CollectionsEditProbe.java)

Seeded `java.util.Random` instances preserve Java's primitive sequences,
including byte filling, bounded integer rejection sampling, and the cached
Gaussian result. User subclasses can override the protected `next(int)`
and use the inherited sampling methods.
[Random sequence comparison](tests/fixtures/RandomProbe.java)

`String.chars()` and `String.codePoints()` read the guest's UTF-16 storage
through an `IntStream`. Code point traversal combines surrogate pairs and
preserves unpaired surrogates. Integer streams share the primitive pipeline
used by `LongStream`.
[Unicode stream comparison](tests/fixtures/IntStreamUnicodeProbe.java)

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
[Reflection lookup comparison](tests/fixtures/BoundedReflectionProbe.java)

Reflective methods and constructors with the same parameter list share the
lookup checks for that list. Invocation adapters share argument conversion,
receiver and arity checks, and the wrapper for exceptions thrown by the target.
[Reflection invocation comparison](tests/fixtures/ReflectionInvocationProbe.java)

`Field`, `Method`, and `Constructor` expose the `Member` interface, including
their declaring class, name, modifiers, and synthetic flag. On supported
releases, `accessFlags()` follows the Java rules for the member kind and
classfile version.
[Reflection member comparison](tests/fixtures/ReflectMemberProbe.java)

The linker caches each type's reflection access metadata and shares export
decisions across members in the same module and package. It also reuses parsed
generic signatures and type annotations during a scan. Queries with identical
default results share one Wasm fallback.
[Generic annotation comparison](tests/fixtures/AnnotatedProbe.java)

Reflection dispatch shares equivalent receiver checks and failing field
accessors. It checks access permissions for the specific member and runs the
declaring class initializer when the field operation requires it.
[Final field exception comparison](tests/fixtures/ReflectFinalFieldProbe.java)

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

`FeatureDescriptor` and `PropertyDescriptor` support metadata and validation
for named and explicit accessor methods, including `@java.beans.Transient`.
Java 8 uses the later accessor-selection and update behavior for covariant
setters and rejected or cleared accessors.
[JavaBeans comparison](tests/fixtures/BeanPropertyDescriptorProbe.java)
`Introspector.getBeanInfo(Class)` discovers ordinary inherited accessor
properties, with release-specific handling of interface defaults.
[BeanInfo comparison](tests/fixtures/BeanInfoProbe.java)

An archive can link a record whose component type is missing. Querying its
components throws `NoClassDefFoundError` with a `ClassNotFoundException`
cause. [Missing record component comparison](tests/fixtures/MissingRecordComponentProbe.java)

An archive can retain code that creates objects and arrays of optional types.
With a missing dependency, the instruction reports the linkage error when
Java executes it. The exception identifies the missing class or the
symbolic array type, with causes that follow the target release.
[Optional array resolution comparison](tests/fixtures/OptionalArrayResolutionProbe.java)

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
A failed class initializer propagates an `Error` or wraps another throwable
in `ExceptionInInitializerError`. Later uses throw `NoClassDefFoundError`.
For Java 17, 21, and 25, repeated failures for the same class share a cause
with the original exception's type, detail message, stack trace, and
initializing thread name. Java 8 and 11 leave the cause unset.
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

The archive runtime implements `getStackTrace()`, `fillInStackTrace()`, and
`setStackTrace()`. Wasmtime frames resolve to Java class names, methods,
source files, and line numbers from classfile attributes. A rethrow preserves
the original snapshot. Stack trace arrays are copied on read and write.
Snapshots cover compiled Java frames. `Throwable.printStackTrace()` writes to
standard error by default and accepts a `PrintStream` or a Servlet response
`PrintWriter`. It prints suppressed exceptions before the cause, abbreviates
shared frames, and detects cycles by Java object identity. An uncaught Java
exception in a command archive is reported to standard error and exits with
status 1. Frames in Rust runtime methods, dynamic class definition, and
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
javawc-cli serve --addr 127.0.0.1:8080 app.wasm
```

Use `--wasi-http-component` to package the same Servlet deployment as a
WASI HTTP 0.2 Component. The Component exports `wasi:http/incoming-handler`
and imports JavaWC's versioned Servlet runtime handler. `javawc-cli serve`
provides that runtime import and transfers the request and response resources,
including streaming bodies and trailers.

```sh
javawc-cli compile --wasi-http-component app.war -o app.component.wasm
javawc-cli serve --addr 127.0.0.1:8080 app.component.wasm
```

Use the core Wasm deployment for Servlets that take ownership of a raw
connection through `HttpServletRequest.upgrade()`.
[Servlet Component comparison](tests/fixtures/ServletComponentIngressProbe.java)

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
[Servlet response encoding comparison](tests/fixtures/ServletResponseEncodingProbe.java)

`HttpServletRequest.getCookies()` exposes the incoming cookies, including
multiple values with the same name. `HttpServletResponse.addCookie()` writes
individual `Set-Cookie` fields with expiry and Servlet cookie attributes
such as `SameSite` and `Partitioned`. `Cookie` supports cloning and equality.
Its read-only attribute map reflects subsequent changes and performs
case-insensitive key lookup. The `Cookie` value API also works in a normal JAR command.
[Servlet cookie comparison](tests/fixtures/ServletCookieProbe.java)
· [Standalone cookie comparison](tests/fixtures/ServletCookieStandaloneProbe.java)

`HttpServletRequest` can enumerate header names and repeated values.
`getIntHeader()` reads signed decimal integers and `getDateHeader()`
accepts the three HTTP date formats, including dates before the Unix epoch.
The Wasmtime server exposes header names in lowercase.
[Servlet request header comparison](tests/fixtures/ServletRequestHeaderProbe.java)

Binary Servlet requests expose the HTTP protocol, authority, request URL, and
local and remote socket addresses and ports. The request URL follows the
effective dispatch path. Legacy Servlet 2.2 and 2.3 deployment descriptors
set the effective Servlet version. The built-in server currently accepts
cleartext HTTP.
[Servlet request origin comparison](tests/fixtures/ServletOriginProbe.java)

`getContentLengthLong()` reports the declared request body length without
reading the body. It returns `-1` for unknown length. `getContentLength()`
also returns `-1` for sizes at or above `Integer.MAX_VALUE`, matching Tomcat.
Unauthenticated binary requests expose no authentication type, user,
or principal, and role checks return false.
[Servlet request metadata comparison](tests/fixtures/ServletRequestMetadataProbe.java)

`ServletContext.setInitParameter()` and `setSessionTimeout()` can be
used by authorized startup callbacks. Existing init parameters keep their
values. New sessions receive the final context timeout, and existing sessions
retain their own setting.
[Servlet context settings comparison](tests/fixtures/ServletContextSettingsProbe.java)

`ServletContext.getServletRegistration()`, `getServletRegistrations()`,
`getFilterRegistration()`, and `getFilterRegistrations()` expose registrations
from merged deployment descriptors and annotations. Applications can inspect names,
class names, init parameters, mappings, and the descriptor's Servlet run-as
role. Returned collections are detached from the deployment registry.
[Servlet registration comparison](tests/fixtures/ServletRegistrationProbe.java)

During startup, Servlet and Filter registrations accept `setInitParameter()`
and `setInitParameters()`. The corresponding config sees successful updates.
A bulk update with any conflict leaves the parameter map intact. Both setter
methods reject changes after context initialization.
[Registration initialization comparison](tests/fixtures/ServletRegistrationInitProbe.java)

`ServletRegistration.addMapping()` adds URL patterns to a registered Servlet
during startup. Routing and `getMappings()` share the updated mapping table.
A batch with a pattern owned by another Servlet leaves the routes intact.
[Dynamic mapping comparison](tests/fixtures/ServletDynamicMappingProbe.java)

`FilterRegistration` accepts startup mappings for servlet names and URL
patterns. Its dispatcher types and before or after setting control filter
selection and order. The registration getters return independent snapshots
of the current mappings.
[Filter mapping comparison](tests/fixtures/ServletFilterMappingProbe.java)

During startup, servlet and filter registrations accept `setAsyncSupported()`.
Servlet registrations also accept `setLoadOnStartup()`. The final startup
settings control eager initialization and asynchronous dispatch eligibility.
[Dynamic lifecycle comparison](tests/fixtures/ServletDynamicLifecycleProbe.java)

`ServletContext.createServlet()`, `createFilter()`, and `createListener()`
construct deployment classes through public no-argument constructors.
Registration and initialization remain separate operations. Listener
creation validates the Servlet listener interfaces.
[Servlet component factory comparison](tests/fixtures/ServletComponentFactoryProbe.java)

`HttpServlet` dispatches through the application override of
`getLastModified()`. A conditional GET can return 304 before `doGet()`.
HEAD still dispatches to `doHead()`. The runtime preserves an existing
`Last-Modified` response field and formats dates set by
`setDateHeader()` or `addDateHeader()` in GMT.
[Conditional Servlet comparison](tests/fixtures/ServletConditionalRequestProbe.java)

`HttpServlet` dispatches PATCH to `doPatch()` and OPTIONS to `doOptions()`.
Default OPTIONS reports the methods implemented or inherited by the servlet.
HTTP 405 responses provide `Allow` and preserve an application-supplied value.
[Servlet method comparison](tests/fixtures/ServletHttpMethodsProbe.java)

`HttpServletResponse` exposes named fields and snapshots of header names
and values. Lookup is case-insensitive. Name enumeration retains the
spelling set by the application and value snapshots preserve insertion
order. `setIntHeader()` and `addIntHeader()` write signed decimal values.
[Servlet response header comparison](tests/fixtures/ServletResponseHeaderProbe.java)

`ServletResponse.setLocale()` preserves the supplied locale and selects a
charset from the deployment's locale mappings when the response encoding
and Writer are still configurable. The response writes `Content-Language`
when it commits.
[Servlet response locale comparison](tests/fixtures/ServletResponseLocaleProbe.java)

The binary runtime implements `Buffer`, `ByteBuffer`, `CharBuffer`, `IntBuffer`,
`LongBuffer`, and `ByteOrder` with state and storage in WasmGC. `ByteBuffer` supports
array-backed and direct allocation, shared slices and duplicates, read-only
views, and primitive and bulk reads and writes. `CharBuffer` supports
array backing, live read-only `CharSequence` backing, shared views, and
character transfers. Native memory mapping, byte-backed character views,
and primitive stream APIs remain in progress.
[Java ByteBuffer](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/ByteBuffer.html)

`ByteBuffer.asIntBuffer()` and `asLongBuffer()` share the underlying bytes and
capture the byte order and starting offset. Both buffer types support element
access, bulk transfers, read-only views, slicing, and compaction. Transfers
across overlapping views preserve the original source elements.
[IntBuffer comparison](tests/fixtures/IntBufferProbe.java)
· [LongBuffer comparison](tests/fixtures/LongBufferProbe.java)

`MethodHandles.byteArrayViewVarHandle()` supports plain typed reads and writes
of `char`, `short`, `int`, `long`, `float`, and `double` over a byte array. The
view captures its byte order. The runtime checks alignment-independent bounds
and adapts typed call sites, including exact invocation on Java 17 and later.
[Byte-array VarHandle comparison](tests/fixtures/ByteArrayVarHandleProbe.java)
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
· [Servlet context encoding comparison](tests/fixtures/ServletContextEncodingProbe.java)

With `@MultipartConfig`, a deployment descriptor, or startup registration,
`getParts()` and `getPart()` expose multipart fields and file uploads.
`ServletRegistration.Dynamic.setMultipartConfig()` applies the supplied
element's settings at request time. Text fields also appear in the request
parameter APIs. The runtime enforces the configured size limits and spills
parts above the threshold. An explicit upload location resolves through
the WASI preopened filesystem. Each `Part.getInputStream()` has its own cursor.
`Part.write()` uses a WASI preopened directory and resolves relative filenames
against the configured location or the guest working directory. Temporary
part storage is released when a request ends. Multipart parsing claims the
request's byte stream. If `getReader()` already owns the body, multipart access
raises `IllegalStateException` and leaves query parameters and unread body data
available.
[Jakarta Servlet file uploads](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#file-upload)
· [Multipart registration comparison](tests/fixtures/ServletMultipartRegistrationProbe.java)
· [Multipart body comparison](tests/fixtures/ServletMultipartBodyProbe.java)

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
· [Dispatch attribute comparison](tests/fixtures/ServletDispatchAttributeProbe.java)
· [Async forward comparison](tests/fixtures/ServletForwardAsyncProbe.java)

Binary WARs use `web.xml` error pages for `sendError()`, unmapped paths, and
exceptions that escape the request's filter chain. The closest declared
exception type takes precedence, with a second lookup using a
`ServletException` root cause when needed. Status-specific and default pages
provide the fallback. The error servlet receives a GET request, the original
HTTP method and request information in `RequestDispatcher.ERROR_*`
attributes, and any filters mapped for `DispatcherType.ERROR`. Responses
without a matching servlet error page can use the runtime's escaped HTML
report. Error dispatch after the response has been committed is in progress.
[Jakarta Servlet error handling](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1.html#error-handling)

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
WAR classfiles contain virtual declarations. Archive URLs open independent
streams and expose content length and type through `URLConnection`.
`getResourcePaths()` returns a mutable snapshot of immediate children as
percent-encoded context paths, with a trailing slash for directories.
`getMimeType()` uses the deployment's MIME mappings and the runtime defaults.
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

`ServletContextListener` runs before filter and servlet initialization and
after their destruction. Context attributes retain guest object references
across requests, and `ServletContextAttributeListener` receives changes in
descriptor order. The context remains available to the shutdown callbacks.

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
Servlet 6.1's `HttpSession.Accessor` lets application code use the same
session and attributes outside the original request. The runtime keeps the
session active through the callback, including nested calls, and propagates
the callback's exception to the caller. Invalidation, expiration, and ID
rotation make previously obtained accessors stale.

References to `javax.servlet` in classfile types resolve under
`jakarta.servlet` by default. Use `--no-javax-to-jakarta` to keep the original
type names. The binary host applies `@ServletSecurity` permit, deny, and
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
negotiated connection. Recompile WARs with this runtime to get these guest API
properties. Session activation callbacks and WASI HTTP deployments without a
JavaWC runtime host remain in progress.
[Jakarta Servlet lifecycle and URL mapping](https://jakarta.ee/specifications/servlet/6.1/jakarta-servlet-spec-6.1)
· [Servlet authorization comparison](tests/fixtures/ServletSecurityProbe.java)
· [BASIC authentication comparison](tests/fixtures/ServletBasicAuthProbe.java)
· [Programmatic authentication comparison](tests/fixtures/ServletProgrammaticAuthProbe.java)
· [Descriptor security comparison](tests/fixtures/ServletDescriptorSecurityProbe.java)
· [Uncovered HTTP methods comparison](tests/fixtures/ServletDenyUncoveredProbe.java)
· [Servlet role reference comparison](tests/fixtures/ServletRoleReferencesProbe.java)
· [Servlet transport guarantee comparison](tests/fixtures/ServletTransportProbe.java)
· [Servlet TLS comparison](tests/fixtures/ServletTlsProbe.java)

WAR services can declare `ServletContainerInitializer` implementations.
The runtime invokes them before context listeners and eager filters and
servlets. The compiler resolves `@HandlesTypes` against the included WAR
classes, including inherited types and runtime-visible declaration markers.
The set contains class mirrors without triggering class initialization.
`ServletContext.ORDERED_LIBS` exposes the included library names in their
deployment order before initializers and listeners run. Explicit empty ordering
produces an empty list. Unordered deployments leave the attribute absent.
[ServletContainerInitializer](https://jakarta.ee/specifications/servlet/6.1/apidocs/jakarta.servlet/jakarta/servlet/servletcontainerinitializer)
· [Ordered library comparison](tests/fixtures/ServletOrderedLibrariesProbe.java)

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
[Response trailer comparison](tests/fixtures/ServletResponseTrailersProbe.java)

`ServletRequest.getRequestId()` and `getServletConnection()` preserve their
identities across forwards and async redispatch. Requests on the same live
HTTP/1 or HTTP/2 connection share a `ServletConnection` object.
`getProtocolRequestId()` exposes the HTTP/2 stream ID and returns an empty
string for HTTP/1 requests.
[Request identity comparison](tests/fixtures/ServletRequestIdentityProbe.java)

`ServletInputStream.read(ByteBuffer)` shares the HTTP input buffer and checks
readiness before consuming body data. The default wrapper preserves virtual
bulk reads. Blocking `readLine()` preserves the line ending and returns the
number of bytes copied.
[Servlet input buffer comparison](tests/fixtures/ServletInputBufferProbe.java)

`ServletRequest.getReader()` decodes the same streamed body as `getInputStream()`
using the selected request charset. The request reuses its reader across calls
and enforces exclusive access between the reader and byte stream. For form data
with no charset, the reader applies the Servlet 6.1 US-ASCII default.
[Servlet reader comparison](tests/fixtures/ServletRequestReaderProbe.java)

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
fall back to UTF-8. `followRedirects` supports
`NEVER`, `NORMAL`, and `ALWAYS`. Relative locations resolve against the current
request URI. Redirects preserve or replace the request method and body based on
the response status. Cross-origin hops remove credentials and cookies.
The `jdk.httpclient.redirects.retrylimit` property sets the number of attempts
available to the initial request, redirects, and Basic authentication retries.
The default is five attempts. Each hop gets its own request timeout, and
`previousResponse()` exposes intermediate
responses with their headers and requests. `sendAsync()` starts a Rust transport
task and returns a `CompletableFuture` before the response arrives. Multiple
transfers can run concurrently. Futures support `join`, timed and untimed
`get`, completion and cancellation checks, and `cancel(true)` to abort a
transfer. Starting with Java 21, `shutdown()` drains accepted requests and
rejects new ones. `shutdownNow()` aborts outstanding work.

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
exceptions. Executor-based and multi-source stage operations remain in
progress.
[Java HttpClient](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpClient.html)
· [HttpClient lifecycle comparison](tests/fixtures/HttpClientLifecycleProbe.java)

`HttpClient.newWebSocketBuilder()` supports direct `ws://` and `wss://`
connections on Java 11 and later. It supports text and binary fragments,
ping and pong, demand-driven listener callbacks, and the closing handshake.
Secure connections use the client's JSSE settings and OpenSSL for TLS before
the HTTP/1.1 upgrade. A configured proxy can tunnel WebSocket connections using
CONNECT and challenge-based Basic authentication.

`HttpClient.Builder.executor()` captures a Java `Executor` for each built
client. `sendAsync()` submits the start of the exchange to that executor.
`send()` initiates the exchange from its caller. Both methods run the response
body handler through the executor. A queued start can be cancelled before
the transport sends the request. `HttpClient.executor()` returns the
configured executor with its Java object identity intact. On Java 21 and
later, a queued response handler keeps the client active during `shutdown()`.
[HttpClient executor comparison](tests/fixtures/HttpClientExecutorProbe.java)
· [Executor shutdown comparison](tests/fixtures/HttpExecutorShutdownProbe.java)

On Java 19 and later, `HttpClient.Builder.localAddress()` chooses the source
address for new HTTP and HTTPS connections, including proxy connections.
Each built client retains its configuration across requests and redirects.
Passing `null` restores automatic address selection for subsequently built
clients.
[Source address comparison](tests/fixtures/HttpLocalAddressProbe.java)

Request builders honor the case-insensitive `jdk.httpclient.allowRestrictedHeaders`
property. The runtime captures this policy when header validation first
initializes it. HTTP/1.1 and HTTP/2 use explicit request headers and supply a
default `User-Agent` from the selected Java version. Cross-origin redirects
strip an explicitly supplied `Host`.
[Request header comparison](tests/fixtures/HttpRequestHeaderPolicyProbe.java)

`HttpClient.Builder.proxy()` accepts fixed and application-defined
`ProxySelector` instances, including `Builder.NO_PROXY`. Clients without a
builder override capture the current `ProxySelector.getDefault()` value.
The built-in selector evaluates Java networking properties and bypass patterns
at request time. HTTP proxies receive absolute-form requests. HTTPS opens a
CONNECT tunnel per exchange and then negotiates HTTP/1.1 or HTTP/2 with the
origin. Redirects retain the selected route. Desktop proxy discovery remains
in progress.
[Proxy comparison](tests/fixtures/HttpProxyProbe.java)
· [Default proxy comparison](tests/fixtures/HttpDefaultProxyProbe.java)

`HttpClient.Builder.authenticator()` handles HTTP Basic challenges from the
origin in synchronous and asynchronous requests. The client scopes reused
credentials by origin and directory and applies the target release's rules
for character encoding and explicit `Authorization` headers. Basic proxy
authentication supports both HTTP forwarding and HTTPS CONNECT, with separate
origin and proxy credential caches and scheme policies.
[Basic authentication comparison](tests/fixtures/HttpBasicAuthenticationProbe.java)
· [Proxy authentication comparison](tests/fixtures/HttpProxyAuthenticationProbe.java)

`HttpClient.Builder.cookieHandler()` accepts application-defined handlers
and the standard `CookieManager`. Requests and responses, including redirect
hops, pass through the handler. The in-memory `CookieStore` retains
`HttpCookie` identity across lookups. It supports the standard acceptance
policies and application-supplied policies. Both synchronous and asynchronous
sends propagate handler failures. `getCookies()` returns an unmodifiable
live view of the membership. The expiry parser handles common legacy
two-digit years and numeric GMT offsets.
[HTTP cookie handler comparison](tests/fixtures/HttpCookieHandlerProbe.java)
· [Cookie manager comparison](tests/fixtures/HttpCookieManagerProbe.java)

`HttpURLConnection` captures the default cookie handler when the connection
opens. Buffered requests call it for each redirect hop. Fixed-length and
chunked streaming uploads call it before writing the body and after receiving
the response, with one response callback per streamed request.
[Buffered URL cookie comparison](tests/fixtures/UrlCookieProbe.java)
· [Streaming URL cookie comparison](tests/fixtures/UrlCookieStreamingProbe.java)

Request and response `HttpHeaders` support case-insensitive lookups and an
unmodifiable map of header names to lists of values. Repeated values keep
their original order. `HttpHeaders.of` trims and copies the supplied data
and invokes its filter in the Java store. `firstValueAsLong` uses Java
numeric parsing and returns an `OptionalLong` that supports `stream()`.
[Java HttpHeaders](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpHeaders.html)

`HttpRequest.equals()` and `hashCode()` use the method, URI, and headers.
`URI` uses Java's case and percent-escape rules for equality and hashing.
On Java 25, `HttpResponse.connectionLabel()` identifies the transport connection
for each response, including responses saved in redirect history.
[Java HttpRequest](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpRequest.html)
· [Java HttpResponse](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.html)

For cleartext `http:` requests that prefer HTTP/2, the runtime sends the
first request with an `h2c` upgrade. On acceptance, HTTP/2 stream 1 receives
the response to that request. A server that declines the upgrade can respond
with HTTP/1.1. Each client can reuse an upgraded connection to the same origin
for concurrent requests. Each response stream has its own flow-control window,
so a caller can leave one body unread while consuming another. The runtime
reports the negotiated protocol in `HttpResponse.version()`. HTTP/2 server
push and HTTP/2 through the external WASI component interface are in progress.
[Cleartext HTTP/2 upgrade](https://www.rfc-editor.org/rfc/rfc7540.html#section-3.2)
· [Java HttpClient.Builder](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpClient.Builder.html#version(java.net.http.HttpClient.Version))

Custom `BodyHandler` implementations can select a `BodySubscriber` from the
final status, headers, and HTTP version in `ResponseInfo`. Subscribers receive
read-only buffers according to their demand. Their `getBody()` stage can
complete before the transfer finishes. The binary runtime also implements
`BodyHandlers.fromSubscriber()`, `BodyHandlers.replacing()`, and the
corresponding `BodySubscribers` adapters.
[Java BodySubscriber](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodySubscriber.html)

`BodyPublishers.ofString(String, Charset)` encodes the request with an explicit
charset. `BodyHandlers.ofString(Charset)` uses the supplied charset for the
response. Custom handlers can use `BodySubscribers.ofString(Charset)` or
`BodySubscribers.ofByteArray()` to collect the body from the remaining bytes
of each `ByteBuffer`, completing the result at the end of the transfer.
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
Expect-enabled TLS HTTP/2 uses a dedicated connection.
[HTTP request and byte consumer comparison](tests/fixtures/HttpRequestCopyAndConsumerProbe.java)
· [HTTP Expect comparison](tests/fixtures/HttpExpectContinueProbe.java)
· [JDK 24 release notes](https://www.oracle.com/java/technologies/javase/24all-relnotes.html)

`BodySubscribers.mapping` passes Flow callbacks to the downstream subscriber
and maps its completion stage on the Java application's WasmGC store.
Java 25's `BodyHandlers.limiting` and `BodySubscribers.limiting` count each
buffer's remaining bytes and cancel the upstream subscription with an
`IOException` when the body exceeds the limit.
[Java BodySubscribers](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodySubscribers.html)
· [HTTP body decorator comparison](tests/fixtures/HttpBodyDecoratorsProbe.java)

`BodyHandlers.buffering` and `BodySubscribers.buffering` deliver full batches
at the requested size and deliver a shorter final batch when there is demand.
The adapter slices incoming buffers and propagates cancellation upstream.
`ofInputStream` and `ofPublisher` can be wrapped by `buffering` and
`limiting`. The corresponding `BodySubscribers` expose the live body through
Flow, so the application can consume a prefix while the tail is in transit.
[HTTP buffering API](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpResponse.BodySubscribers.html#buffering(java.net.http.HttpResponse.BodySubscriber,int))
· [HTTP buffering comparison](tests/fixtures/HttpBodyBufferingProbe.java)
· [Live publisher comparison](tests/fixtures/HttpLivePublisherProbe.java)
· [Live input stream comparison](tests/fixtures/HttpLiveInputStreamProbe.java)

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
[Line body comparison](tests/fixtures/HttpLineBodyProbe.java)

The `BodyHandlers.fromLineSubscriber` and `BodySubscribers.fromLineSubscriber`
overloads send decoded lines to a Flow subscriber according to its demand.
Custom separators can span buffers. If EOF arrives while a line awaits demand,
javawc retains the final unterminated line for delivery on a later request.
[Line subscriber comparison](tests/fixtures/HttpLineSubscriberProbe.java)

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
[Body publisher comparison](tests/fixtures/HttpConcatPublisherProbe.java)

`BodyPublishers.ofFile(Path)` streams a file on a WASI preopen in chunks of up
to 16 KiB. The file is reopened for each subscription, including when a
redirect resends the body. The publisher supports direct Flow subscriptions
and closes the input on completion, cancellation, or failure. Java 11 reads
the current file length when asked. Java 17 and later retain the length from
publisher creation.
[Java BodyPublishers.ofFile](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpRequest.BodyPublishers.html#ofFile(java.nio.file.Path))
· [OpenJDK file publisher](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/java.net.http/share/classes/jdk/internal/net/http/RequestPublishers.java#L206-L285)

`BodyPublishers.ofByteArrays(Iterable<byte[]>)` obtains a new iterator for
each subscription, including redirect replays. It sends buffers of up to
16 KiB through the existing Flow upload path. Java 11 computes and caches
the body length. Java 17 and later stream with an unknown length.
[Java BodyPublishers.ofByteArrays](https://docs.oracle.com/en/java/javase/25/docs/api/java.net.http/java/net/http/HttpRequest.BodyPublishers.html#ofByteArrays(java.lang.Iterable))
· [Iterable upload comparison](tests/fixtures/HttpIterablePublisherProbe.java)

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
[HTTP body EOF comparison](tests/fixtures/HttpBodyEofProbe.java)
· [HTTP chunk framing comparison](tests/fixtures/HttpChunkControlProbe.java)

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
References to `javax.json` resolve to
`jakarta.json` by default. Use `--no-javax-to-jakarta` to keep legacy names.
[Jakarta JSON Processing](https://jakarta.ee/specifications/jsonp/2.1/)
· [sonic-rs](https://docs.rs/sonic-rs/0.5.12/sonic_rs/)
· [JSON number comparison](tests/fixtures/JsonNumberPrecisionProbe.java)
· [Retained JSON number comparison](tests/fixtures/JsonRetainedNumberProbe.java)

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
[JSON Pointer comparison](tests/fixtures/JsonPointerProbe.java)
· [Retained JSON Pointer comparison](tests/fixtures/JsonRetainedPointerProbe.java)
· [JSON Merge Patch comparison](tests/fixtures/JsonMergePatchProbe.java)
· [Retained JSON Merge Patch comparison](tests/fixtures/JsonRetainedMergeProbe.java)
· [JSON Patch comparison](tests/fixtures/JsonPatchProbe.java)
· [Retained JSON Patch comparison](tests/fixtures/JsonRetainedPatchProbe.java)
· [Retained JSON Patch diff comparison](tests/fixtures/JsonRetainedPatchDiffProbe.java)

`Json.createGenerator` writes JSON incrementally to a supplied `Writer` or a
UTF-8 `OutputStream`. It supports fluent object and array writes, explicit
flushing, and the JSON-P generation exceptions.
[JSON generator comparison](tests/fixtures/JsonGeneratorProbe.java)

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
`DocumentBuilder.parse(InputStream)` supports namespace-aware parsing.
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
document that registered them. DTD and schema attribute defaults and types,
DOM user-data callbacks, and the remaining JAXP factories and configuration
are in progress.
[JAXP DocumentBuilderFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/parsers/DocumentBuilderFactory.html)
· [Java DOM Node](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/w3c/dom/Node.html)
· [Java DOM NamedNodeMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/w3c/dom/NamedNodeMap.html)
· [Java DOM Document](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/w3c/dom/Document.html#adoptNode(org.w3c.dom.Node))
· [fastxml](https://docs.rs/fastxml/0.12.1/fastxml/)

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
`ErrorHandler.fatalError`. The locator uses the positions supplied by fastxml
for start tags. Use the `http://xml.org/sax/properties/lexical-handler`
property on `SAXParser` or `XMLReader` to register a `LexicalHandler`, such as
a subclass of `DefaultHandler2`. It receives comments throughout the document
and the boundaries of CDATA sections, including empty sections. CDATA text
reaches the content handler between those boundaries. The factory and reader
expose the `namespaces`, `namespace-prefixes`, and `xmlns-uris` SAX features.
The reader applies feature changes to subsequent callbacks, and
`SAXParser.reset()` restores its initial features and clears the handlers.
Fastxml checks namespace well-formedness in both namespace modes.
UTF-32 and EBCDIC autodetection, DTD and entity callbacks, external entity
resolution, and other feature and property configuration are in progress.
[Java InputSource](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/xml/sax/InputSource.html)
· [XML encoding detection](https://www.w3.org/TR/xml/#sec-guessing)
· [Java XMLReader](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/xml/sax/XMLReader.html)
· [SAX feature IDs](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/xml/sax/package-summary.html#package-description)
· [Java LexicalHandler](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/org/xml/sax/ext/LexicalHandler.html)
· [Streaming comparison](tests/fixtures/SaxStreamingProbe.java)
· [Lexical event comparison](tests/fixtures/SaxLexicalProbe.java)
· [Namespace feature comparison](tests/fixtures/SaxFeaturesProbe.java)

SAX validation checks internal DTD element content models and supported
attribute declarations while delivering the same streaming callbacks.
Validation failures reach `ErrorHandler.error`. External DTD validation and
XML Schema validation remain in progress.
[SAX validation comparison](tests/fixtures/SaxValidationProbe.java)

`XMLInputFactory` creates a StAX `XMLStreamReader` from a Java character or
byte stream. The cursor starts at `START_DOCUMENT` and pulls fastxml events
through `next()`, `nextTag()`, or `getElementText()`. It exposes namespace
lookup, declarations, attributes, document metadata, comments, processing
instructions, and text with UTF-16 range copying. `getName()` and
`getAttributeName(int)` return immutable `QName` values. The namespace context
follows the cursor's scope. `Location` snapshots preserve line, column, supplied
system ID, and the UTF-16 offset for character input. Parse exceptions carry a
location when the parser reports one. The coalescing setting is captured at cursor
creation. A worker thread per open cursor waits between events, and stream reads
call Java on the owning Wasm store. Closing the cursor releases the worker and
leaves the input stream open. Byte offsets, relative system ID resolution, DTD
and entity events, additional factory properties, the event-reader API, and XML
output are in progress.
[Java XMLStreamReader](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/stream/XMLStreamReader.html)
· [Java QName](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/namespace/QName.html)
· [StAX comparison](tests/fixtures/StaxStreamProbe.java)
· [Name and location comparison](tests/fixtures/StaxMetadataProbe.java)

`TransformerFactory.newInstance().newTransformer()` copies a `DOMSource`
or a `StreamSource` backed by an input stream or reader. `DOMResult` can
receive a fresh document or insert copies into an existing tree.
`StreamResult` writes to an output stream or writer, including `System.out`,
`ByteArrayOutputStream`, and `StringWriter`. XML output preserves namespace
bindings, comments, processing instructions, and CDATA. It supports output
properties for encoding, the XML declaration, indentation, and the document
type. The same API can serialize a signed DOM for verification by OpenJDK.
XSLT stylesheets, bulk output properties, and input or output specified
solely by a system ID are in progress.
[JAXP TransformerFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/transform/TransformerFactory.html)
· [JAXP OutputKeys](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml/javax/xml/transform/OutputKeys.html)

## Cryptography and TLS in binary archives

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
[Digest subclass comparison](tests/fixtures/DigestSubclassProbe.java)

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
[PKCS#12 comparison](tests/fixtures/Pkcs12StoreProbe.java)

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
[JKS comparison](tests/fixtures/JksFixtureProbe.java)
· [Entry comparison](tests/fixtures/KeyStoreEntryProbe.java)
· [Creation date comparison](tests/fixtures/KeyStoreCreationDateProbe.java)
· [Certificate alias comparison](tests/fixtures/KeyStoreCertificateAliasProbe.java)

`PKCS12Attribute` encodes text and binary values into DER and reads ASN.1
strings, numbers, object identifiers, booleans, and times. It returns defensive
copies of its encoding. PKCS#12 entries expose stored bag attributes and keep
their values and ordering when an existing store is saved again.
[PKCS#12 attribute comparison](tests/fixtures/Pkcs12AttributeProbe.java)
· [Bag attribute interoperability](tests/fixtures/Pkcs12BagAttributesProbe.java)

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
[Certificate alternative-name comparison](tests/fixtures/CertificateAlternativeNamesProbe.java)

The `Collection` `CertStore` reads certificates and CRLs from a live Java
collection. It accepts Java selectors and provider SPIs. `PKIXParameters`
copies its store list and target selector according to the Java API.
`PKIXBuilderParameters` adds the path-length constraint and supports
initialization from trust anchors or a key store.
[Builder parameter comparison](tests/fixtures/PkixBuilderParametersProbe.java)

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
[Code source comparison](tests/fixtures/CodeSourceImplicationProbe.java)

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
[PKIX trust manager comparison](tests/fixtures/PkixTrustManagerProbe.java)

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
enabled TLS versions and cipher suites. Both `send()` and `sendAsync()` use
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

`XMLSignatureFactory` creates and validates enveloped DOM signatures with
OpenSSL. It resolves same-document references, including IDs registered on
the signing or validation context, and supports inclusive Canonical XML 1.0
and exclusive canonicalization. `KeyInfo` can carry RSA, EC, and DSA public
key values. Its `X509Data` entries preserve certificate chains, CRLs, subject
names, subject key identifiers, and issuer names with arbitrary-precision
serial numbers. Validation uses the key or `KeySelector` supplied by the
Java application. External references, additional transforms, and custom
XML structures in `KeyInfo` are in progress.
[Java XMLSignatureFactory](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml.crypto/javax/xml/crypto/dsig/XMLSignatureFactory.html)
· [Java X509Data](https://docs.oracle.com/en/java/javase/25/docs/api/java.xml.crypto/javax/xml/crypto/dsig/keyinfo/X509Data.html)
· [XML Signature Syntax and Processing](https://www.w3.org/TR/xmldsig-core/)

`BigInteger` stores signed values in platform OpenSSL BIGNUMs and supports
radix conversions, signed byte arrays, arithmetic, modular operations,
and bitwise operations. The certificate runtime uses it for serial numbers.
`BigDecimal` reuses that arbitrary-precision storage and keeps the signed
decimal scale in WasmGC. It supports parsing, formatting, comparison, addition,
subtraction, multiplication, division with exact or explicit rounding,
integral quotients and remainders, exact conversions, and rescaling.
`MathContext` values configure significant-digit rounding through
`BigDecimal.round` and `plus`.
[BigDecimal comparison](tests/fixtures/BigDecimalProbe.java)
· [Decimal division comparison](tests/fixtures/BigDecimalDivideProbe.java)
· [MathContext comparison](tests/fixtures/MathContextProbe.java)
· [Jackson Core decimal comparison](tests/fixtures/JacksonDecimalProbe.java)

`DecimalFormat` formats `long` and `double` values using locale symbols or
an explicit symbol table. Pattern changes preserve the old pattern on an
invalid input, and formatters copy settings passed as `DecimalFormatSymbols`.
The default constructor follows `Locale.Category.FORMAT` independently
of the display locale.
[Decimal format comparison](tests/fixtures/DecimalFormatProbe.java)

`DateFormatSymbols` uses the formatting locale or an explicitly supplied
locale. Era, month, weekday, and AM/PM names use the selected Java release's
locale data. Getters and setters copy the name arrays.
[Date symbol comparison](tests/fixtures/DateFormatSymbolsProbe.java)

The JNDI reference types keep ordered addresses and factory metadata in WasmGC.
They support reference cloning, live address enumeration, and string and binary
address values. Applications can implement `Context`, `NamingEnumeration`,
`NameParser`, and `ObjectFactory`, and use `NameClassPair` and `Binding`
for returned entries. Naming provider lookup remains in progress.
[JNDI reference comparison](tests/fixtures/JndiReferenceProbe.java)
· [JNDI context comparison](tests/fixtures/JndiContextProbe.java)

`SQLException` and its standard transient, non-transient, and recoverable
subclasses keep the SQL state, vendor error code, and next exception in WasmGC.
Exception iteration traverses the primary failure, its cause chain, and the
next exceptions and their causes. `SQLWarning` validates warning-chain types.
[SQL exception comparison](tests/fixtures/SqlExceptionProbe.java)

`java.sql.Date`, `Time`, and `Timestamp` support legacy constructors, JDBC
text conversion, and the corresponding `java.time` conversions. The
runtime uses the guest's default time zone for legacy conversions and
preserves nanosecond precision in timestamps.
[JDBC date and time comparison](tests/fixtures/SqlDateTimeProbe.java)

JDBC drivers can implement the runtime's `java.sql`, `javax.sql`, and XA
interfaces. Their declarations include release-specific methods, generic
signatures, checked exceptions, constants, and the standard default method
bodies. Pooled connection and statement events preserve their original source
and SQL exception. Complete database access is in progress.
[JDBC connection contract](https://docs.oracle.com/en/java/javase/25/docs/api/java.sql/java/sql/Connection.html)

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

## Files in WASI mounts

`java.io.File` uses Unix-style guest paths. Use `--dir HOST::GUEST` with
`javawc-cli run` or `javawc-cli serve` to make a host directory available to
Java. Relative paths use the guest working directory, which defaults to
`/`. The runtime uses preopened WASI directory capabilities for metadata,
listing, creation, rename, deletion, and last-modified updates. Permission
queries and filesystem capacity queries use the Linux filesystem host.
`File.toURI()` quotes guest paths and appends a slash to directory URIs.
`File(URI)` validates and decodes an absolute hierarchical `file:` URI.
`File.getCanonicalPath()` and `getCanonicalFile()` resolve the existing path
prefix under the mount and normalize missing suffixes. Canonical names use
guest paths. A symlink that escapes the preopened directory raises `IOException`.
[File URI comparison](tests/fixtures/FileUriProbe.java)
· [Canonical path comparison](tests/fixtures/FileCanonicalProbe.java)

`Paths.get`, `Path.of` on Java 11 and later, and `File.toPath` use the same
default filesystem's path rules. The built-in paths support name traversal,
normalization, resolution, relative paths, conversion to `File`, and file
URI round trips through `Path.toUri()` and `Paths.get(URI)`.
`Files.createDirectory` dispatches to the path's provider, and
`Files.createDirectories` creates missing ancestors on the default WASI
filesystem. The WASI provider supports directory creation with default
attributes.
[Java Files](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/Files.html)

`FileSystems.getDefault()` and `Path.getFileSystem()` share the WASI-backed
default filesystem. The runtime discovers additional URI-scheme providers
through `ServiceLoader` and supports glob matching and Rust-compatible regex
matching through `FileSystem.getPathMatcher()`. On Linux, `Path.toRealPath`
uses preopened directories and supports both symbolic-link resolution and
`NOFOLLOW_LINKS`. ZIP and JRT providers, NIO attribute views, and watch services
remain in progress.
[Java File](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/File.html)
· [Java Path](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/Path.html)
· [FileSystems](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/FileSystems.html)

`Files.newDirectoryStream` reads directory entries lazily and supports both
glob filters and Java filter callbacks. `Files.readSymbolicLink` returns the
stored target, including relative paths and targets that do not exist. Both
methods delegate to the provider of the supplied path. The default provider
uses WASI directory capabilities.
[Files](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/Files.html)

`Files.move` delegates to the path provider. On Linux the default provider
supports preopen-confined renames, atomic moves on one filesystem, and
non-atomic moves of regular files, symbolic links, and empty directories
between mounted filesystems.
[File move comparison](tests/fixtures/FilesMoveProbe.java)

`Files.copy` supports path-to-path copies through the selected provider and
stream copies through Java streams and the target provider. The default Linux
provider supports replacing existing paths, preserving regular-file attributes,
and copying links with `NOFOLLOW_LINKS`. Stream overloads leave the stream
supplied by the caller open.
[Path copy comparison](tests/fixtures/FilesPathCopyProbe.java)
· [Stream copy comparison](tests/fixtures/FilesStreamCopyProbe.java)

On Linux, `Files.getFileStore` exposes mount metadata and live capacity.
`Files` also supports reading and changing POSIX permission sets and DOS flags
within preopened directories. Basic attribute snapshots expose file kind, size,
timestamps, and file identity. The basic view updates access and modification
times using the selected Java release's precision.
[FileStore](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/FileStore.html)
· [BasicFileAttributes](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/file/attribute/BasicFileAttributes.html)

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
`FileChannel.map` exposes mapped views with shared or copy-on-write modes.
`AsynchronousFileChannel` supports positioned I/O and locking through futures
and completion handlers, with optional application executors.
[File input comparison](tests/fixtures/FileInputProbe.java)
· [FileChannel](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/nio/channels/FileChannel.html)
· [Asynchronous channel comparison](tests/fixtures/AsyncFileChannelProbe.java)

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
· [Signed class comparison](tests/fixtures/CodeOriginProbe.java)

`PropertyPermission` checks read and write actions for exact and wildcard
property names. Its permission collection combines matching action grants.
[Property permission comparison](tests/fixtures/PropertyPermissionProbe.java)

`FilePermission` checks file action masks, path wildcards and recursive
grants with the selected release's lexical or canonical path rules.
[File permission comparison](tests/fixtures/FilePermissionProbe.java)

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
[Provider comparison](tests/fixtures/SecurityProviderProbe.java)
· [Provider version comparison](tests/fixtures/SecurityProviderVersionProbe.java)
· [Provider service comparison](tests/fixtures/SecurityProviderServiceProbe.java)
· [Provider key comparison](tests/fixtures/SecurityProviderKeyProbe.java)
· [Provider instantiation comparison](tests/fixtures/SecurityProviderInstanceProbe.java)

The Rust runtime implements Gregorian `Calendar` field resolution, date
arithmetic, and locale-dependent week numbering. It uses the configured
default time zone and supports lenient and strict validation, mutable
Gregorian cutover dates, week dates, field limits and rolling, comparisons,
and conversion to and from `Date`. It accepts explicit `TimeZone` instances
with region or fixed-offset rules. Alternate calendar systems remain in progress.
[Calendar](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Calendar.html)
· [GregorianCalendar](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/GregorianCalendar.html)
· [TimeZone comparison](tests/fixtures/LegacyTimeZoneProbe.java)

`Instant` stores epoch seconds and the nanosecond adjustment in WasmGC. It
supports the epoch factories, arithmetic, comparison, ISO formatting and
parsing, the wall clock, and conversions to and from `Date`. Java 8 and 11
use their release's UTC-only ISO instant syntax. The ISO formatter uses the
proleptic Gregorian calendar across the complete Instant range.
[Instant comparison](tests/fixtures/InstantProbe.java)

`LocalDate` uses a proleptic Gregorian epoch day. It supports the Java year
range, ISO parsing and formatting, date arithmetic, and comparisons.
`LocalDate.now()` uses the configured default time zone.
[LocalDate comparison](tests/fixtures/LocalDateProbe.java)

`LocalTime` and `LocalDateTime` support ISO parsing and formatting, local
arithmetic, and conversion from instants with region or offset time zones.
[Local clock comparison](tests/fixtures/LocalClockProbe.java)

`TemporalAdjusters` provides calendar and weekday adjustments, including
ordinal weekdays and month and year boundaries. The date and date-time
types invoke application-defined adjustments through `Temporal`.
[TemporalAdjusters](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/time/temporal/TemporalAdjusters.html)

`ZonedDateTime` converts between instants and local dates in region and offset
zones. `ZoneId` and `ZoneOffset` use the Rust runtime's bundled time-zone data.
`ZoneId.systemDefault()` follows the Java `TimeZone` default. `ZoneRules`
resolves local offsets in gaps and overlaps and finds the previous and next
offset transitions. `ZonedDateTime.toOffsetDateTime()` preserves the instant,
local time, and resolved offset. `OffsetDateTime` and `OffsetTime` provide
component factories, getters, conversions, and timeline comparisons.
`LocalDateTime.atZone` advances across a gap and selects the earlier offset
in an overlap. `ZonedDateTime.ofLocal` can use a preferred valid offset,
and date and time adjusters retain the current offset when it remains valid.
`DateTimeFormatter` supports ISO zoned date-time and RFC 1123 parsing and
formatting, including offsets used in HTTP headers. A formatter can return a
`TemporalAccessor` that exposes its resolved date, time, instant, offset, and
zone. The parse result can be queried directly or converted to a matching
`Instant` or `OffsetDateTime`.
`DateTimeFormatterBuilder` supports pattern and literal appends, parsing
case directives, and independent formatter snapshots. Offset patterns
support `X`, `x`, and `Z`, including localized GMT prefixes.
[Zoned date-time comparison](tests/fixtures/ZonedDateTimeProbe.java)
· [Zone rules comparison](tests/fixtures/ZoneRulesProbe.java)
· [Zone transition comparison](tests/fixtures/ZoneOffsetTransitionProbe.java)
· [Zoned adjustment comparison](tests/fixtures/ZonedAdjusterProbe.java)
· [Offset values comparison](tests/fixtures/OffsetValuesProbe.java)
· [Offset adjustment comparison](tests/fixtures/OffsetAdjustmentProbe.java)
· [Formatter parse result comparison](tests/fixtures/TemporalFormatterParseProbe.java)
· [Formatter builder comparison](tests/fixtures/DateTimeFormatterBuilderProbe.java)
· [Spring Web header round trip](tests/fixtures/SpringContentDispositionProbe.java)

`Period` supports ISO year, month, and day amounts, checked arithmetic,
normalization, and calculating calendar differences between two `LocalDate`
values.
[Period arithmetic comparison](tests/fixtures/PeriodProbe.java)

The Java 25 Class-File API can parse class bytes and expose names, versions,
access flags, interfaces, field models, method models, and their UTF-8 entries.
Class generation and modification through `CodeBuilder` remain in progress.
[Class-File API comparison](tests/fixtures/ClassFileApiProbe.java)

## Java compiler APIs

JavaWC implements `SourceVersion`, `ElementKind`, `TypeKind`,
`Diagnostic.Kind`, and `Completions` in Rust, using the corresponding OpenJDK
releases as the reference. The implementation uses release-specific enum
constants and Unicode identifier properties. On Java 11 and later, these
types belong to the `java.compiler` module.
[Java compiler API](https://docs.oracle.com/en/java/javase/25/docs/api/java.compiler/module-summary.html)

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
[Compiler implementation](src/java/compiler.rs) · [Runtime compiler entry point](src/runtime_cli/archive/compiler.rs)

The `run` method accepts UTF-8 source files, dependency JARs on
the class path, and an output directory through WASI preopens. It writes JVM
classfiles and reports diagnostics through the supplied error stream or
`System.err`. On Java 11 and later, `--release` can select Java 8, 11, 17, 21,
or 25 up to the current runtime release. The CLI converts JAR and WAR archives
to Wasm.
[Java compiler provider](https://docs.oracle.com/en/java/javase/25/docs/api/java.compiler/javax/tools/ToolProvider.html)
· [Compiler entry point](src/runtime_cli/archive/compiler.rs)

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
[Runtime declarations](src/wasm/bytecode/declarations.rs)
· [JLS packages and modules](https://docs.oracle.com/javase/specs/jls/se25/html/jls-7.html)

The compiler also resolves registered Jakarta Servlet types on the application
class path. Explicit dependency declarations take precedence. When a
deployment has no `.class` entry for a registered Servlet type, the
application class loader can return a virtual declaration with the generic
method signatures and declared exceptions of its registered members.
[Servlet method metadata](src/runtime_data/servlet-methods-6.1.tsv)

The compiler emits declaration annotations on types, fields, methods,
constructors, and formal parameters using annotation types from the same
compilation, the runtime, or the class path. It emits JVM annotation
interfaces from `@interface` declarations, checks their element types and
defaults, and applies their retention and target policies. It validates
`@Repeatable` containers and packs repeated declaration annotations in source
order. It checks `@Override` against inherited signatures, copies declaration
and parameter annotations to generated bridge methods, and applies the
selected release's rules for `@SafeVarargs`.
[Annotation compilation](src/java/compiler/emit/annotations.rs)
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
[Servlet annotation declarations](src/wasm/bytecode/annotation/servlet.rs)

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
· [Task implementation](src/wasm/bytecode/compiler/task.rs)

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
declarations. JRT- and ZIP-backed `Path` objects and additional filesystem
providers are in progress.
[Standard Java file manager](https://docs.oracle.com/en/java/javase/25/docs/api/java.compiler/javax/tools/StandardJavaFileManager.html)
· [File manager implementation](src/wasm/bytecode/compiler/manager.rs)
· [Virtual classfile inputs](src/java/compiler/platform.rs)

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
· [Named module classfile generation](src/java/compiler/emit/module_class.rs)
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
[Tokenizer](src/java/compiler.rs) · [Java lexical structure](https://docs.oracle.com/javase/specs/jls/se25/html/jls-3.html)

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
[Parser](src/java/compiler/syntax.rs) · [Java class declarations](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html)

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
[Initializer code generation](src/java/compiler/emit/body.rs)
· [Java class initialization](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.4)
· [Java object construction](https://docs.oracle.com/javase/specs/jls/se25/html/jls-12.html#jls-12.5)

The compiler records primitive and `String` constant variables in a classfile's
`ConstantValue` attributes. It resolves constant expressions across source
types and dependency classfiles, including interface fields. Compiled reads of
static constants use the embedded value without initializing the declaring
type. Reads through an instance preserve evaluation of the receiver expression
and its null check where required. Other `final` fields still initialize at
runtime.
[Constant expression evaluation](src/java/compiler/constants.rs)
· [Java constant expressions](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.29)
· [Java binary compatibility](https://docs.oracle.com/javase/specs/jls/se25/html/jls-13.html#jls-13.1)

The compiler, reflection, and generated `.class` resources share the constants
of Rust-backed Java types. Availability follows the selected Java release,
including `Math.TAU` and `Float.PRECISION` on Java 21 and 25. The runtime
also exposes the Jakarta Servlet 6.1 status codes and request attributes on its
registered types. Filesystem separator fields keep their runtime values.
[Platform constant metadata](src/runtime_data/platform-constants.tsv)
· [Jakarta Servlet constant values](https://jakarta.ee/specifications/servlet/6.1/apidocs/constant-values)

The Rust compiler emits JVM monitor instructions for `synchronized` blocks.
It evaluates the monitor expression once and releases the acquired monitor
when control leaves the block, including on a return, loop transfer, or
exception. The same JVM classfiles can run on a JVM or be packaged in a JAR
and converted to Wasm by `javawc-cli`.
[Monitor lowering](src/java/compiler/emit/body/control.rs)
· [OpenJDK Gen](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/jvm/Gen.java)

`JavaCompiler.run` and `getTask` also lower `assert` statements. The generated
classfiles consult the assertion status of the enclosing top-level type during
class initialization. Interfaces share a synthetic assertion holder within
that type. Disabled assertions skip both expressions. Failed assertions
evaluate the optional detail once and use the corresponding `AssertionError`
constructor.
[Assertion code generation](src/java/compiler/emit/assertions.rs)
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
[Compiler loop generation](src/java/compiler/emit/body/control.rs)
· [Enhanced for specification](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.14.2)
· [OpenJDK Lower](https://github.com/openjdk/jdk/blob/jdk-25%2B36/src/jdk.compiler/share/classes/com/sun/tools/javac/comp/Lower.java)

Generated classfiles preserve generic type parameters and bounds on classes,
interfaces, records, methods, and constructors in JVM `Signature` attributes.
The compiler uses erased descriptors for JVM calls and fields, inserts
reference casts for specialized member reads, and emits bridge methods for
overrides whose inherited descriptors differ. Full checking of type argument
bounds and capture conversion is in progress.
[Compiler type resolution](src/java/compiler/resolve/generic_types.rs)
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
[Invocation type resolution](src/java/compiler/resolve/methods/invocation.rs)
· [Nested invocation resolution](src/java/compiler/resolve/methods/nested.rs)
· [Constructor resolution](src/java/compiler/resolve/constructors.rs)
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
[Functional interface resolution](src/java/compiler/resolve/methods/functional.rs) · [Method reference generation](src/java/compiler/emit/body/expression/references.rs) · [JLS method references](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.13)

Lambda expressions use the same call sites for expression and block bodies.
The compiler checks explicit and inferred parameter types and return values
against the target method. It captures the initialized locals the body
references, checks that they are final or effectively final, and preserves
the lexical receiver for `this`, `super`, and nested lambdas. Capture analysis
uses the selected Java release's syntax for parameters, including `var` and
unnamed parameters. Full definite assignment and overload inference remain
in progress.
[Lambda generation](src/java/compiler/emit/body/expression/lambdas.rs) · [JLS lambda expressions](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.27)

The declaration stage registers packages, module descriptors, and top-level
and member types across source files. It records canonical and JVM binary
names and reports duplicate declarations and conflicting package and type
names. Compact source files get file-derived binary names, and their implicit
classes can only be looked up by binary name.
[Declaration entry](src/java/compiler/enter.rs) · [Java binary names](https://docs.oracle.com/javase/specs/jls/se25/html/jls-13.html#jls-13.1)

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
[Nesting metadata](src/java/compiler/emit/nesting.rs) · [Java 8 private access](src/java/compiler/emit/private_access.rs) · [JVM InnerClasses attribute](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.6)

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
[Local type declarations](src/java/compiler/enter.rs) · [Java scopes](https://docs.oracle.com/javase/specs/jls/se25/html/jls-6.html#jls-6.3) · [JVM EnclosingMethod attribute](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.7)
[Captured locals](src/java/compiler/emit/body/captures.rs) · [Java inner classes and enclosing instances](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.1.3)

The Rust compiler emits anonymous classes for object creation expressions
and enum constants with class bodies. An anonymous constructor forwards
arguments to the selected superclass constructor, stores captured values,
and runs instance initializers. Checked exceptions from initializers are
checked at the creation site. Qualified creation passes the enclosing
instance required by the superclass. In Java 11 and later, the supported
modes also infer anonymous superclass and superinterface type arguments
from diamond expressions.
[Anonymous constructor generation](src/java/compiler/emit/anonymous.rs) · [Java anonymous classes](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.9.5)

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
[Type-name resolver](src/java/compiler/resolve.rs) · [Java import declarations](https://docs.oracle.com/javase/specs/jls/se25/html/jls-7.html#jls-7.5)

Field binding uses declared and inherited fields from source and dependency
JARs. It handles simple names, typed qualifiers, `super`, and static field
imports. The binding records the declaring class, the class named in a JVM
field reference, access flags, and the erased field descriptor. Erasure uses
the leftmost type parameter bound and retains array dimensions from the type
and declarator. Expression attribution and constant folding remain in progress.
[Field binding](src/java/compiler/resolve/fields.rs) · [Java symbolic references](https://docs.oracle.com/javase/specs/jls/se25/html/jls-13.html#jls-13.1)

Method binding accepts already typed arguments and searches source and binary
methods in lexical, inherited, and static import scopes. It considers strict
fixed-arity, loose fixed-arity, and variable-arity applicability in that
order. The binding supplies the selected JVM method descriptor and argument
conversions. Generic inference and target typing of poly expressions remain
in progress.
[Method binding](src/java/compiler/resolve/methods.rs) · [Java overload resolution](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.12.2)

Constructor binding applies the same overload search to the constructors of
the target class for `new`, `this(...)`, `super(...)`, and enum constants. It
accounts for default constructors, canonical and compact record constructors,
and constructor visibility. The JVM descriptor includes the enclosing
instance of an inner member or local class or the implicit enum name and
ordinal. Complete constructor body validation remains in progress.
[Constructor binding](src/java/compiler/resolve/constructors.rs) · [Java constructor declarations](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.8)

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
[Classfile generation](src/java/compiler/emit.rs) · [JVM classfile format](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html)

The compiler reads `throws` declarations from source and dependency
classfiles and writes JVM `Exceptions` attributes. It checks checked
exceptions from `throw`, method and constructor calls, and implicit resource
closure against enclosing handlers and declarations. Checks also cover
precise rethrow of effectively final catch parameters and the throws clauses
of lambda and method reference targets. Coverage of platform method
declarations and generic exception inference is in progress.
[Exception analysis](src/java/compiler/emit/body/exceptions.rs) · [Java exception checking](https://docs.oracle.com/javase/specs/jls/se25/html/jls-11.html#jls-11.2) · [JVM Exceptions attribute](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.5)

Enum emission includes constructor delegation, declaration-order initialization,
and the implicit `values()` and `valueOf(String)` methods. `values()` returns
a fresh array, and enum switch dispatch uses constant names across dependency
reordering. An exhaustive switch expression reports an unmatched constant from
a newer dependency using the exception defined for its Java release.
[Enum classfile generation](src/java/compiler/emit/enum_class.rs) · [Java enum declarations](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.9)

For Java 17, 21, and 25, the compiler emits the `Record` attribute,
implicit component accessors, canonical and compact constructors, and
`ObjectMethods` bootstrap calls for implicit `equals`, `hashCode`, and
`toString`. It supports variable-arity record components and preserves
explicit implementations of record methods. Propagation of record-component
annotations remains in progress.
[Record classfile generation](src/java/compiler/emit/record_class.rs) · [Java record declarations](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.10)

The compiler handles type patterns in `instanceof` and scopes bindings through
short-circuit conditions, `if`, and loops. Java 21 and 25 also support guarded
`switch` cases and nested record patterns over source and library records.
Accessor exceptions surface as `MatchException` with the original cause.
Switch exhaustiveness follows non-generic sealed hierarchies from source and
library classfiles, including sealed component types inside record patterns.
Generic hierarchy exhaustiveness remains in progress.
[Pattern matching](src/java/compiler/emit/body/control/patterns.rs) · [Java patterns](https://docs.oracle.com/javase/specs/jls/se25/html/jls-14.html#jls-14.30)

The compiler reads and emits `PermittedSubclasses` for Java 17 and later.
Sealed classes and interfaces support explicit `permits` and inference
from direct subtypes in the same source unit. The Wasm linker checks direct
supertypes against their permitted-subclass metadata. The runtime exposes
`Class.isSealed()` and `Class.getPermittedSubclasses()` for archive classes
and classes defined by a Java class loader. The query returns a fresh array
of loadable direct subtypes without initializing them.
[Sealed hierarchy resolution](src/java/compiler/resolve/sealed.rs) · [JVM permitted-subclass attribute](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html#jvms-4.7.31)

`ClassLoader.defineClass()` resolves the direct superclass and interfaces
through the defining loader before publishing the class. The runtime checks
type kind, package access, final superclasses, and sealed parent permissions.
Failures use the Java linkage exceptions for the selected release.
[Class definition](src/wasm/bytecode/resource/defined.rs) · [JVMS class derivation](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-5.html#jvms-5.3.5)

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

The runtime's `Formatter` writes to an `Appendable` and supports string
builders, print streams, output streams, and files. The `%s` conversion
invokes guest `Formattable.formatTo` with the current sink, locale, flags,
width, and precision. The callback can format recursively or append to the
same output. Date and time conversions remain in progress.
[Java Formatter](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Formatter.html)
· [Java Formattable](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/Formattable.html)

Java 25's `java.lang.IO` uses the runtime's `System.out` and reads complete
lines from the `System.in` stream selected on the first read. It flushes
prompts before reading, applies `stdin.encoding` with a UTF-8 fallback, and
wraps input failures in `IOError`.
[Java 25 `IO`](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/IO.html)

The Rust runtime computes `BreakIterator` character, word, line, and sentence
boundaries using the selected OpenJDK release's tables and Thai dictionary.
Java 21 and 25 use their respective extended grapheme cluster rules.
`StringCharacterIterator` and custom `CharacterIterator` ranges keep Java's
UTF-16 offsets. Loading third-party `BreakIteratorProvider` implementations
and OpenJDK's fallback for iterators that reject their end index remain in progress.
[BreakIterator](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/text/BreakIterator.html)

`Collator.getInstance()` and `getInstance(Locale)` use the selected OpenJDK
release's locale rules and weights. The Rust runtime implements comparison
strengths, Unicode decomposition, and collation keys with Java's byte order.
Custom rule strings, element iterators, and third-party collation providers
remain in progress.
[Collator](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/text/Collator.html)

The runtime implements `MessageFormat` for positional substitution, quoted
text, decimal number styles, and `choice` patterns with nested arguments.
Pattern offsets and parse positions use UTF-16 code units. The runtime uses
the selected OpenJDK release's decimal patterns and symbols, with the locale
captured when an explicit number subformat is created. Instance formatting,
parsing, and the static convenience method share the same implementation.
Date, time, list, and compact number subformats, format replacement, and
attributed iterators remain in progress.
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
· [JUL comparison](tests/fixtures/JulLoggerProbe.java)

JUL `Formatter` subclasses can localize log messages through the record's
resource bundle and apply `MessageFormat` to positional arguments. Handlers
retain the application formatter object.
[JUL formatter comparison](tests/fixtures/JulFormatterProbe.java)
· [JUL configuration comparison](tests/fixtures/JulConfigurationProbe.java)
· [JUL error manager comparison](tests/fixtures/JulErrorManagerProbe.java)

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
until `clearCache()`. Archive classpath
bundles can also supply `.properties` resources. `PropertyResourceBundle`
accepts streams and readers. Custom `Control` strategies, explicit loader
and module overloads, soft-reference eviction, and concurrent initialization
remain in progress.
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
· [Hashtable object-stream comparison](tests/fixtures/SerializedHashtablesProbe.java)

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
Set cloning, serialization, and Java 21 sequenced operations are in progress.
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
Java object streams round-trip both maps while preserving aliases and
`LinkedHashMap` encounter order.
[LinkedHashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/LinkedHashMap.html)
· [SequencedMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/SequencedMap.html)
· [Map serialization comparison](tests/fixtures/SerializedHashMapsProbe.java)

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
· [Object-stream comparison](tests/fixtures/SerializedIdentityMapsProbe.java)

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
· [Collection utility comparison](tests/fixtures/CollectionsUtilityProbe.java)

`Set.of` and `Set.copyOf` build immutable sets on the same hash table.
Colliding entries use chains. Array identity hashes can collide for arrays
of the same length.
[Java HashMap](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/util/HashMap.html)

The archive runtime provides character output through `BufferedWriter`,
`OutputStreamWriter`, and `PrintWriter`. Stream constructors accept Java
`OutputStream` and `Writer` implementations. Encoding preserves UTF-16 pairs
across writes, and `PrintWriter` records I/O errors for `checkError()`. Servlet
response writers use the same `PrintWriter` methods and retain the response's
charset and buffer handling. File constructors, formatters, and stateful
charset encoders still require additional runtime support.
[Java PrintWriter](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/io/PrintWriter.html)

## License

Licensed under the [GNU General Public License, version 2 only, with the Classpath Exception](LICENSE).
