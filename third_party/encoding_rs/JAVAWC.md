# JavaWC changes to encoding_rs

This directory starts from the crates.io release of encoding_rs 0.8.44
(SHA-256 `89253175e704ab869b04f9db224d38630e0211a53841a79181deae0889e169f5`).
The original copyright and licenses are in COPYRIGHT and LICENSE-*.
The JavaWC additions in src/java, build and data are part of JavaWC.
This fork requires the Rust standard library.

The workspace uses a Cargo patch for both direct and transitive dependencies.
Check the selection with `tools/low-load cargo tree --offline --locked -i encoding_rs`.
The patch applies to builds rooted in this workspace.

## Lookup and conversion

* `Encoding::for_label` prefers the Java 25 registry and retains upstream
  fallback for labels absent from that registry. Use `java::for_label` and
  `java::charsets::registry` for the release-specific Java names.
* The original web mappings are the baseline for Java deltas. The generator
  and initializers use `for_label_base` and `base_decoder` to avoid recursion.
  JavaWC re-exports the registry and codec modules from this package.
* Java NIO retains its own buffer positions, malformed vs unmappable errors
  and replacement policy. Rust strings require Unicode scalars. The Rust API
  cannot preserve isolated surrogate code units in a string.
* ISO-2022-JP uses the Java state machine for both the label and the
  public Rust constant. ISO-2022-KR shares the EUC-KR mapping and tracks
  the designation and shift state separately for each encoder.
* The generated data is checked against OpenJDK. The binary stores the
  baseline and packed differences. Individual codecs may retain expanded
  lookup pages after first use. The full TSV dumps are build inputs.

## Updating the data

The Java extractors and the Rust baseline generator live in ../../tools.
For double-byte data use the canonical names in data/double-byte.tsv in
first-occurrence order. Pass the same ordered names to DoubleByteCharsets
on OpenJDK 8, 11, 17, 21 and 25 and to double-byte-base.rs linked to this
fork. Run double-byte-charsets.py with the baseline followed by those five
dumps. JavaWC build.rs verifies both mapping directions before packaging.

For the HKSCS family the extractor verifies the supplementary plane
against the original Big5 data, including the restricted 2001 repertoire.
A surrogate marker in the internal BMP table identifies a plane-2 entry.
The marker is resolved before any text is emitted. The inverse is shared
by the three supplementary variants. The verification hashes cover all
65,536 plane-2 positions in addition to the BMP.

For JIS X 0213 include windows-31j before x-SJIS_0213 and x-MS932_0213.
The generator also writes data/jis0213.rs. Both variants use the same
25 composites and 303 supplementary encoder entries. The dump validates
the Windows-932 mapping precedence and the smaller set of supplementary
characters visible to the x-MS932_0213 decoder.

For Japanese ISO-2022 mappings pass the five JapaneseCharsets.java dumps
to tools/japanese-charsets.py in ascending release order. Redirect stdout
to data/japanese.rs. The Windows variants share the JIS X 0208 and 0212
views with the standard codecs. The generator stores only changed runs
and 63 half-width kana overrides. The workspace build checks the two
graphic sets and BMP encoding of each variant against the Java dumps.

For x-EUC-TW and x-IBM964 run tools/TaiwanCharsets.java on each JDK
with a separate existing output directory. Pass those five directories
to tools/taiwan-charsets.py in release order from the workspace root.
The generator checks that all releases agree and that inverting the
decoder in plane order reproduces the encoder. It writes data/taiwan.bin
and data/taiwan.rs. The build checks both directions against the dumps.

For x-ISCII91 run tools/IsciiCharsets.java from the workspace on each
target JDK. Check that the five outputs agree before replacing
data/iscii.rs. The generated tables cover the high 128 input bytes
and the Devanagari block. Stateful rules for halant, nukta, ATR and EXT
are shared by the Rust API and the Java NIO and stream adapters.

For the IBM host mappings, use HostCharsets.java and host-charsets.py
with the argument order in the Python module docstring. The generated
host.bin and host.tsv contain references into shared tables, linear runs,
literal values and reverse overrides. A change to the order of host.tsv
also changes the numeric codec IDs. Keep the two DBCS-only codecs first.

The integration tests in ../../tests/encoding_rs_java.rs exercise public
Rust lookup and fastxml. Compare Java results with
`tools/low-load bash tests/compare-runtime.sh --charset-tables`.
