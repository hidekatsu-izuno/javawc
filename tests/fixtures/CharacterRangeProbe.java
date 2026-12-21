import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.classfile.instruction.*;
import java.util.ArrayList;
import static java.lang.classfile.ClassFile.DebugElementsOption.DROP_DEBUG;

public class CharacterRangeProbe {
    static class Sample {
        static int sum(int n) {
            int total = 0;
            for (int i = 0; i < n; i++) {
                if (i % 2 == 0) total += i;
                else total -= i;
            }
            return total;
        }
    }

    static void show(CharacterRangeInfo row) {
        System.out.println("raw " + row.startPc() + " " + row.endPc() + " "
                + row.characterRangeStart() + " " + row.characterRangeEnd() + " " + row.flags());
    }

    static void inspect(ClassFile context, byte[] bytes, boolean debug) {
        for (var method : context.parse(bytes).methods()) {
            if (!method.methodName().equalsString("sum")) continue;
            CodeAttribute code = method.findAttribute(Attributes.code()).orElseThrow();
            var ranges = code.findAttribute(Attributes.characterRangeTable()).orElseThrow()
                    .characterRangeTable();
            if (ranges.isEmpty()) throw new AssertionError();
            for (var row : ranges) show(row);
            int count = 0;
            for (CodeElement element : code) {
                if (element instanceof CharacterRange range) {
                    int start = code.labelToBci(range.startScope());
                    int end = code.labelToBci(range.endScope());
                    System.out.println("range " + start + " " + end + " "
                            + range.characterRangeStart() + " " + range.characterRangeEnd() + " " + range.flags());
                    var row = ranges.get(count++);
                    if (row.startPc() != start || row.endPc() + 1 != end) throw new AssertionError();
                } else if (element instanceof LocalVariable local) {
                    System.out.println("local " + local.slot());
                } else if (element instanceof LabelTarget target) {
                    System.out.println("label " + code.labelToBci(target.label()));
                }
            }
            if (count != (debug ? ranges.size() : 0)) throw new AssertionError();
            return;
        }
        throw new AssertionError();
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes = CharacterRangeProbe.class.getResourceAsStream("sample.bin").readAllBytes();
        var model = ClassFile.of().parse(bytes);
        var source = model.findAttribute(Attributes.sourceId()).orElseThrow().sourceId();
        var compilation = model.findAttribute(Attributes.compilationId()).orElseThrow().compilationId();
        System.out.println(SourceIDAttribute.of(source).sourceId().stringValue());
        System.out.println(CompilationIDAttribute.of(compilation).compilationId().stringValue());
        System.out.println(SourceIDAttribute.of("ソース").sourceId().stringValue());
        System.out.println(CompilationIDAttribute.of("build-25").compilationId().stringValue());
        inspect(ClassFile.of(), bytes, true);
        inspect(ClassFile.of(DROP_DEBUG), bytes, false);
        var rows = new ArrayList<CharacterRangeInfo>();
        rows.add(CharacterRangeInfo.of(1, 4, 0x80000001, 0x80000004, 257));
        var table = CharacterRangeTableAttribute.of(rows);
        rows.clear();
        show(table.characterRangeTable().get(0));
        try {
            table.characterRangeTable().clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
    }
}
