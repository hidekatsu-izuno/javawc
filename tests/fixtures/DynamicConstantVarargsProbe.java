import java.lang.classfile.ClassBuilder;
import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDesc;
import java.lang.constant.DirectMethodHandleDesc;
import java.lang.constant.DirectMethodHandleDesc.Kind;
import java.lang.constant.DynamicConstantDesc;
import java.lang.constant.MethodHandleDesc;
import java.lang.constant.MethodTypeDesc;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

import static java.lang.constant.ConstantDescs.*;

public class DynamicConstantVarargsProbe {
    static int effects;

    static String labels(String prefix, String... tail) {
        return prefix + " " + tail.length + (tail.length == 0 ? "" : " " + tail[0]);
    }

    static long sum(long base, long... values) {
        for (long value : values) base += value;
        return base;
    }

    static long pair(long a, long b) { return a + b; }
    static Object boxed() { return Integer.valueOf(9); }
    static int tick() { return ++effects; }
    static String[] array() { return new String[] { "seed" }; }
    static String[] fixed(String[] input) { return input; }

    static String objects(Object... values) {
        return values.length + " " + (values[0] instanceof String[] array ? array[0] : "scalar");
    }

    interface Report {
        String report(int... values);
    }

    static final class Counter implements Report {
        private int baseline;

        Counter(int... values) {
            for (int value : values) baseline += value;
        }

        public String report(int... values) {
            int result = baseline;
            for (int value : values) result += value;
            return "counter " + result + " " + values.length;
        }
    }

    public static void main(String[] args) {
        System.out.println(VarargsValues.empty());
        System.out.println(VarargsValues.words());
        System.out.println(VarargsValues.nullWord());
        System.out.println("sums " + VarargsValues.sum() + " " + VarargsValues.jumbo());
        System.out.println("fixed identity " + (VarargsValues.fixed() == VarargsValues.array()));
        System.out.println("collected array " + VarargsValues.objects());
        System.out.println("constructor identity " + (VarargsValues.counter() == VarargsValues.counter()));
        System.out.println(VarargsValues.report());
        for (int i = 0; i < 2; i++) {
            try {
                VarargsValues.badPrimitive();
            } catch (BootstrapMethodError expected) {
                System.out.println("bad primitive " + expected.getCause() + " " + effects);
            }
        }
        for (int index = 0; index < 12; index++) {
            try {
                switch (index) {
                    case 0 -> VarargsValues.nullPrimitive();
                    case 1 -> VarargsValues.badArray();
                    case 2 -> VarargsValues.missing();
                    case 3 -> VarargsValues.fixedArity();
                    case 4 -> VarargsValues.counterArity();
                    case 5 -> VarargsValues.badResult();
                    case 6 -> VarargsValues.bothWrong();
                    case 7 -> VarargsValues.badFixed();
                    case 8 -> VarargsValues.badTwo();
                    case 9 -> VarargsValues.twoTail();
                    case 10 -> VarargsValues.twoFixed();
                    case 11 -> VarargsValues.badArity();
                }
                throw new AssertionError("accepted invalid invocation " + index);
            } catch (BootstrapMethodError expected) {
                System.out.println("failure " + index + " " + expected.getCause());
            }
        }
    }
}

// The generator overwrites this class so javac can type-check the probe above.
class VarargsValues {
    static String empty() { throw new AssertionError(); }
    static String words() { throw new AssertionError(); }
    static String nullWord() { throw new AssertionError(); }
    static long sum() { throw new AssertionError(); }
    static long jumbo() { throw new AssertionError(); }
    static String[] array() { throw new AssertionError(); }
    static String[] fixed() { throw new AssertionError(); }
    static String objects() { throw new AssertionError(); }
    static DynamicConstantVarargsProbe.Counter counter() { throw new AssertionError(); }
    static String report() { throw new AssertionError(); }
    static long badPrimitive() { throw new AssertionError(); }
    static long nullPrimitive() { throw new AssertionError(); }
    static String badArray() { throw new AssertionError(); }
    static String missing() { throw new AssertionError(); }
    static String[] fixedArity() { throw new AssertionError(); }
    static String counterArity() { throw new AssertionError(); }
    static String badResult() { throw new AssertionError(); }
    static String bothWrong() { throw new AssertionError(); }
    static long badFixed() { throw new AssertionError(); }
    static long badTwo() { throw new AssertionError(); }
    static long twoTail() { throw new AssertionError(); }
    static long twoFixed() { throw new AssertionError(); }
    static long badArity() { throw new AssertionError(); }
}

class WriteVarargsValues {
    private static final ClassDesc PROBE = ClassDesc.of("DynamicConstantVarargsProbe");
    private static final ClassDesc COUNTER = ClassDesc.of("DynamicConstantVarargsProbe$Counter");
    private static final ClassDesc REPORT = ClassDesc.of("DynamicConstantVarargsProbe$Report");

    private static DirectMethodHandleDesc handle(String name, ClassDesc result, ClassDesc... params) {
        return MethodHandleDesc.ofMethod(Kind.STATIC, PROBE, name, MethodTypeDesc.of(result, params));
    }

    private static DynamicConstantDesc<?> invoke(String name, ClassDesc result,
            DirectMethodHandleDesc handle, ConstantDesc... arguments) {
        ConstantDesc[] bootstrap = new ConstantDesc[arguments.length + 1];
        bootstrap[0] = handle;
        System.arraycopy(arguments, 0, bootstrap, 1, arguments.length);
        return DynamicConstantDesc.ofNamed(BSM_INVOKE, name, result, bootstrap);
    }

    private static void getter(ClassBuilder builder, String name, DynamicConstantDesc<?> value) {
        var type = value.constantType();
        builder.withMethodBody(name, MethodTypeDesc.of(type), ClassFile.ACC_STATIC, code -> {
            code.ldc(value);
            if (type.equals(CD_long)) code.lreturn();
            else code.areturn();
        });
    }

    public static void main(String[] args) throws Exception {
        var stringArray = CD_String.arrayType();
        var labels = handle("labels", CD_String, CD_String, stringArray);
        var sum = handle("sum", CD_long, CD_long, CD_long.arrayType());
        var array = invoke("array", stringArray, handle("array", stringArray));
        var fixed = handle("fixed", stringArray, stringArray);
        var objects = handle("objects", CD_String, CD_Object.arrayType());
        var constructor = MethodHandleDesc.ofConstructor(COUNTER, CD_int.arrayType());
        var counter = invoke("counter", COUNTER, constructor, 3, 5);
        var report = MethodHandleDesc.ofMethod(Kind.INTERFACE_VIRTUAL, REPORT, "report",
                MethodTypeDesc.of(CD_String, CD_int.arrayType()));
        var boxed = invoke("boxed", CD_Object, handle("boxed", CD_Object));
        var tick = invoke("tick", CD_int, handle("tick", CD_int));
        var nullObject = DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "empty", CD_Object);
        var nullString = DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "empty", CD_String);
        var jumbo = new ConstantDesc[131];
        jumbo[0] = 0L;
        Arrays.fill(jumbo, 1, jumbo.length, 1);

        byte[] classfile = ClassFile.of().build(ClassDesc.of("VarargsValues"), builder -> {
            builder.withVersion(55, 0);
            getter(builder, "empty", invoke("empty", CD_String, labels, "empty"));
            getter(builder, "words", invoke("words", CD_String, labels, "words", "one", "two"));
            getter(builder, "nullWord", invoke("nullWord", CD_String, labels, "null", nullString));
            getter(builder, "sum", invoke("sum", CD_long, sum, 1L, 2, boxed));
            getter(builder, "jumbo", invoke("jumbo", CD_long, sum, jumbo));
            getter(builder, "array", array);
            getter(builder, "fixed", invoke("fixed", stringArray, fixed, array));
            getter(builder, "objects", invoke("objects", CD_String, objects, array));
            getter(builder, "counter", counter);
            getter(builder, "report", invoke("report", CD_String, report, counter, 13));
            getter(builder, "badPrimitive", invoke("badPrimitive", CD_long, sum, 0L, 2.0, tick));
            getter(builder, "nullPrimitive", invoke("nullPrimitive", CD_long, sum, 0L, nullObject));
            getter(builder, "badArray", invoke("badArray", CD_String, labels, "bad", array));
            getter(builder, "missing", invoke("missing", CD_String, labels));
            getter(builder, "fixedArity", invoke("fixedArity", stringArray, fixed, array, array));
            getter(builder, "counterArity", invoke("counterArity", CD_String, report));
            getter(builder, "badResult", invoke("badResult", CD_String, sum, 3L));
            getter(builder, "bothWrong", invoke("bothWrong", CD_String, sum));
            getter(builder, "badFixed", invoke("badFixed", CD_long, sum, 3.5, 8));
            getter(builder, "badTwo", invoke("badTwo", CD_long, sum, 3.5, "wrong"));
            getter(builder, "twoTail", invoke("twoTail", CD_long, sum, 0L, 3.5, "wrong"));
            getter(builder, "twoFixed", invoke("twoFixed", CD_long, handle("pair", CD_long, CD_long, CD_long), 3.5, "wrong"));
            getter(builder, "badArity", invoke("badArity", CD_long, sum));
        });
        Files.write(Path.of(args[0], "VarargsValues.class"), classfile);
    }
}
