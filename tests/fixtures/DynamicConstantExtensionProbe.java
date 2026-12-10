import java.lang.classfile.ClassBuilder;
import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDesc;
import java.lang.constant.DirectMethodHandleDesc.Kind;
import java.lang.constant.DynamicConstantDesc;
import java.lang.constant.MethodHandleDesc;
import java.lang.constant.MethodTypeDesc;
import java.nio.file.Files;
import java.nio.file.Path;

import static java.lang.constant.ConstantDescs.*;

public class DynamicConstantExtensionProbe {
    static int arguments;
    static int initializedAfter;
    static int constructions;

    static Object boxed() { return Integer.valueOf(65538); }
    static int argument() { arguments++; return 9; }

    interface Description {
        String describe(String suffix);
    }

    static class Base implements Description {
        public String describe(String suffix) { return "base " + suffix; }
    }

    static final class Derived extends Base {
        static { initializedAfter = arguments; }

        private final long value;

        Derived(long value) {
            constructions++;
            this.value = value;
        }

        @Override
        public String describe(String suffix) { return "derived " + value + " " + suffix; }
    }

    public static void main(String[] args) {
        System.out.println("convert " + ExtensionValues.toByte() + " " + ExtensionValues.toShort()
                + " " + (int) ExtensionValues.toChar() + " " + ExtensionValues.toBoolean()
                + " " + ExtensionValues.toFalse() + " " + ExtensionValues.fromBoolean());
        System.out.println("floating " + (Double.doubleToRawLongBits(ExtensionValues.zero()) == 0)
                + " " + ExtensionValues.infinity() + " " + ExtensionValues.nan());
        System.out.println("references " + (ExtensionValues.box() == Integer.valueOf(7))
                + " " + ExtensionValues.reference());
        for (int i = 0; i < 3; i++) {
            try {
                switch (i) {
                    case 0 -> ExtensionValues.wrongPrimitive();
                    case 1 -> ExtensionValues.wrongReference();
                    default -> ExtensionValues.wrongInterface();
                }
            } catch (BootstrapMethodError expected) {
                System.out.println("cast failure " + i + " " + (expected.getCause() instanceof ClassCastException));
            }
        }

        Object first = ExtensionValues.constructed();
        System.out.println("constructor " + arguments + " " + initializedAfter + " " + constructions
                + " " + (first == ExtensionValues.sameObject()));
        System.out.println("virtual " + ExtensionValues.virtual());
        System.out.println("interface " + ExtensionValues.interfaceCall());
        try {
            ExtensionValues.nullVirtual();
        } catch (BootstrapMethodError expected) {
            System.out.println("null receiver " + (expected.getCause() instanceof NullPointerException));
        }
    }
}

// The generator overwrites this class so javac can type-check the probe above.
class ExtensionValues {
    static byte toByte() { throw new AssertionError(); }
    static short toShort() { throw new AssertionError(); }
    static char toChar() { throw new AssertionError(); }
    static boolean toBoolean() { throw new AssertionError(); }
    static boolean toFalse() { throw new AssertionError(); }
    static int fromBoolean() { throw new AssertionError(); }
    static double zero() { throw new AssertionError(); }
    static long infinity() { throw new AssertionError(); }
    static int nan() { throw new AssertionError(); }
    static Object box() { throw new AssertionError(); }
    static String reference() { throw new AssertionError(); }
    static int wrongPrimitive() { throw new AssertionError(); }
    static String wrongReference() { throw new AssertionError(); }
    static Runnable wrongInterface() { throw new AssertionError(); }
    static DynamicConstantExtensionProbe.Derived constructed() { throw new AssertionError(); }
    static DynamicConstantExtensionProbe.Derived sameObject() { throw new AssertionError(); }
    static String virtual() { throw new AssertionError(); }
    static String interfaceCall() { throw new AssertionError(); }
    static String nullVirtual() { throw new AssertionError(); }
}

class WriteExtensionValues {
    private static final ClassDesc PROBE = ClassDesc.of("DynamicConstantExtensionProbe");
    private static final ClassDesc BASE = ClassDesc.of("DynamicConstantExtensionProbe$Base");
    private static final ClassDesc DERIVED = ClassDesc.of("DynamicConstantExtensionProbe$Derived");
    private static final ClassDesc DESCRIPTION = ClassDesc.of("DynamicConstantExtensionProbe$Description");

    private static DynamicConstantDesc<?> cast(String name, ClassDesc type, ConstantDesc value) {
        return DynamicConstantDesc.ofNamed(BSM_EXPLICIT_CAST, name, type, value);
    }

    private static void getter(ClassBuilder builder, String name, DynamicConstantDesc<?> value) {
        var type = value.constantType();
        builder.withMethodBody(name, MethodTypeDesc.of(type), ClassFile.ACC_STATIC, code -> {
            code.ldc(value);
            switch (type.descriptorString()) {
                case "J" -> code.lreturn();
                case "D" -> code.dreturn();
                case "I", "B", "C", "S", "Z" -> code.ireturn();
                default -> code.areturn();
            }
        });
    }

    public static void main(String[] args) throws Exception {
        var boxed = MethodHandleDesc.ofMethod(Kind.STATIC, PROBE, "boxed", MethodTypeDesc.of(CD_Object));
        var seed = MethodHandleDesc.ofMethod(Kind.STATIC, PROBE, "argument", MethodTypeDesc.of(CD_int));
        var constructor = MethodHandleDesc.ofConstructor(DERIVED, CD_long);
        var virtual = MethodHandleDesc.ofMethod(Kind.VIRTUAL, BASE, "describe", MethodTypeDesc.of(CD_String, CD_String));
        var interfaceCall = MethodHandleDesc.ofMethod(Kind.INTERFACE_VIRTUAL, DESCRIPTION, "describe",
                MethodTypeDesc.of(CD_String, CD_String));
        var boxedValue = DynamicConstantDesc.ofNamed(BSM_INVOKE, "boxed", CD_Object, boxed);
        var argument = DynamicConstantDesc.ofNamed(BSM_INVOKE, "argument", CD_int, seed);
        var object = DynamicConstantDesc.ofNamed(BSM_INVOKE, "constructed", DERIVED, constructor, argument);
        var empty = DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "empty", CD_Object);
        var emptyBase = DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "empty", BASE);
        var trueValue = cast("toBoolean", CD_boolean, 3);

        byte[] classfile = ClassFile.of().build(ClassDesc.of("ExtensionValues"), builder -> {
            builder.withVersion(59, 0);
            getter(builder, "toByte", cast("toByte", CD_byte, 258L));
            getter(builder, "toShort", cast("toShort", CD_short, boxedValue));
            getter(builder, "toChar", cast("toChar", CD_char, 65537));
            getter(builder, "toBoolean", trueValue);
            getter(builder, "toFalse", cast("toFalse", CD_boolean, 2L));
            getter(builder, "fromBoolean", cast("fromBoolean", CD_int, trueValue));
            getter(builder, "zero", cast("zero", CD_double, empty));
            getter(builder, "infinity", cast("infinity", CD_long, Double.NEGATIVE_INFINITY));
            getter(builder, "nan", cast("nan", CD_int, Double.NaN));
            getter(builder, "box", cast("box", CD_Object, 7));
            getter(builder, "reference", cast("reference", CD_String, "preserved"));
            getter(builder, "wrongPrimitive", cast("wrongPrimitive", CD_int, "not a primitive"));
            getter(builder, "wrongReference", cast("wrongReference", CD_String, 12));
            getter(builder, "wrongInterface", cast("wrongInterface", ClassDesc.of("java.lang.Runnable"), "wrong"));
            getter(builder, "constructed", object);
            getter(builder, "sameObject", object);
            getter(builder, "virtual", DynamicConstantDesc.ofNamed(BSM_INVOKE, "virtual", CD_String, virtual, object, "v"));
            getter(builder, "interfaceCall", DynamicConstantDesc.ofNamed(BSM_INVOKE, "interfaceCall", CD_String,
                    interfaceCall, object, "i"));
            getter(builder, "nullVirtual", DynamicConstantDesc.ofNamed(BSM_INVOKE, "nullVirtual", CD_String,
                    virtual, emptyBase, "n"));
        });
        Files.write(Path.of(args[0], "ExtensionValues.class"), classfile);
    }
}
