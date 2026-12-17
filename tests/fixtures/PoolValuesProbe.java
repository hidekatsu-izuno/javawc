import java.lang.classfile.*;
import java.lang.classfile.attribute.ConstantValueAttribute;
import java.lang.classfile.constantpool.*;
import java.lang.classfile.instruction.ConstantInstruction;
import java.lang.constant.ConstantDesc;

public class PoolValuesProbe {
    static class Literals {
        static final long BIG = -987654321098L;
        static final int N = 123456;
        static final float F = 1.25f;
        static final double D = -3.5d;
        static final String TEXT = "A\u0000漢字";
        final int instance = 42;
        static int ordinary;
        static int integer() { return N; }
        static long large() { return BIG; }
        static String text() { return TEXT; }
        static float single() { return F; }
        static double decimal() { return D; }
    }

    static void show(ConstantValueEntry entry) {
        System.out.println(entry.tag() + "/" + entry.width() + "/" + entry.typeKind().name());
        if (entry instanceof IntegerEntry i) System.out.println(i.intValue());
        if (entry instanceof FloatEntry f) System.out.println(f.floatValue());
        if (entry instanceof LongEntry l) System.out.println(l.longValue());
        if (entry instanceof DoubleEntry d) System.out.println(d.doubleValue());
        if (entry instanceof StringEntry s) {
            System.out.println(s.utf8().stringValue().equals(s.stringValue()));
            System.out.println(s.equalsString(Literals.TEXT));
        }
    }

    public static void main(String[] args) throws Exception {
        var bytes = PoolValuesProbe.class.getResourceAsStream("/PoolValuesProbe.bin").readAllBytes();
        var model = ClassFile.of().parse(bytes);
        for (var field : model.fields()) {
            var value = field.findAttribute(Attributes.constantValue());
            if (value.isEmpty()) continue;
            var entry = value.get().constant();
            System.out.println(field.fieldName().stringValue() + ":" + entry.index());
            show(entry);
            var wrapped = ConstantValueAttribute.of(entry);
            System.out.println(wrapped.constant() == entry);
            ConstantDesc symbol = entry.constantValue();
            var copy = ConstantValueAttribute.of(symbol);
            System.out.println(copy.attributeName().stringValue());
            show(copy.constant());
        }
        for (var method : model.methods()) {
            for (var element : method.code().orElseThrow().elementList()) {
                if (element instanceof ConstantInstruction.LoadConstantInstruction load) {
                    show((ConstantValueEntry) load.constantEntry());
                }
            }
        }
        System.out.println(PoolEntry.class.getField("TAG_UTF8").getInt(null));
    }
}
