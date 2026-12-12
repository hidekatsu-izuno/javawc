# Date style data

Compile both generators with a JDK that supports
`--release 8`. Run both generators on each reference runtime from the repository
root. Set the five home variables to the matching OpenJDK installations.

```bash
work=$(mktemp -d)
javac --release 8 -d "$work" tests/generators/{DateStyleData,TimeNameData}.java
for version in 8 11 17 21 25; do
    home="JAVA${version}_HOME"
    "${!home}/bin/java" -cp "$work" DateStyleData "src/runtime_data/date-styles-$version.tsv" \
        "src/runtime_data/time-styles-$version.tsv"
    "${!home}/bin/java" -cp "$work" TimeNameData "src/runtime_data/date-format-$version.tsv" \
        "src/runtime_data/time-names-$version.tsv"
done
```

The initial tables use Temurin 8u472-b08, 11.0.29+7, 17.0.17+10 and OpenJDK
21.0.2 and 25.0.2. Each UTF-8 row groups the locale tags that share all 24
patterns. After the comma-separated tags, tab-separated columns contain four
date patterns, four time patterns, then sixteen combinations in date-major
order. Each style runs from FULL to SHORT. The last column must match the
short date and time pattern in the corresponding `date-format-*.tsv` table.

The CLI embeds the data. Generating it is independent of building javawc
and running compiled applications.

The `time-styles` and `time-names` files record only the differences between
`java.time` and the existing `java.text` data. Each row stores a locale tag,
a zero-based index, and a replacement value. Style indices use the same order
as the 24 patterns above. Name indices follow the pattern list in
[TimeNameData.java](TimeNameData.java). The Java 8 name table is empty
because no replacements were needed.
