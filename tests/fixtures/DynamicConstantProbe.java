import java.lang.classfile.ClassBuilder;
import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.DirectMethodHandleDesc;
import java.lang.constant.DynamicConstantDesc;
import java.lang.constant.MethodHandleDesc;
import java.lang.constant.MethodTypeDesc;
import java.nio.file.Files;
import java.nio.file.Path;

import static java.lang.constant.ConstantDescs.*;

public class DynamicConstantProbe {
    static int calls;
    static int initialized;
    static int retries;

    static String make(String prefix, long number) {
        calls++;
        return new String(prefix + number);
    }

    static long twice(long number) {
        return number * 2;
    }

    static String fail() {
        calls++;
        throw new IllegalStateException("bootstrap failure");
    }

    static String retry() {
        if (++retries == 1) throw new AssertionError("transient bootstrap error");
        return "retried";
    }

    static final class Holder {
        static final int VALUE;
        static int mutable;

        static {
            initialized++;
            VALUE = 321;
        }
    }

    enum Color { RED, BLUE }

    public static void main(String[] args) {
        System.out.println("unresolved " + calls + " " + initialized);
        String first = DynamicConstantValues.value();
        System.out.println(first + " " + (first == DynamicConstantValues.same()) + " " + calls);
        System.out.println("separate " + (first == DynamicConstantValues.separate()) + " " + calls);
        System.out.println("literals " + (DynamicConstantValues.empty() == null) + " "
                + (DynamicConstantValues.primitive() == long.class) + " "
                + (DynamicConstantValues.color() == Color.BLUE));
        System.out.println("fields " + initialized + " " + DynamicConstantValues.field() + " "
                + DynamicConstantValues.maximum() + " " + initialized);
        System.out.println("nested " + DynamicConstantValues.nested());
        BootstrapMethodError firstFailure = null;
        for (int i = 0; i < 2; i++) {
            try {
                DynamicConstantValues.failure();
            } catch (BootstrapMethodError expected) {
                System.out.println("failure " + calls + " " + (expected.getCause() instanceof IllegalStateException));
                if (firstFailure == null) firstFailure = expected;
                else System.out.println("replayed " + (expected != firstFailure) + " "
                        + (expected.getCause() != firstFailure.getCause()) + " "
                        + expected.getCause().getMessage());
            }
        }
        try {
            DynamicConstantValues.invalidNull();
        } catch (BootstrapMethodError expected) {
            System.out.println("invalid null " + (expected.getCause() instanceof IllegalArgumentException));
        }
        try {
            DynamicConstantValues.invalidField();
        } catch (IncompatibleClassChangeError expected) {
            System.out.println("non-final field");
        }
        try {
            DynamicConstantValues.retry();
        } catch (AssertionError expected) {
            System.out.println("transient " + retries);
        }
        System.out.println(DynamicConstantValues.retry() + " " + retries);
    }
}

// The generator overwrites this class so javac can type-check the probe above.
class DynamicConstantValues {
    static String value() { throw new AssertionError(); }
    static String same() { throw new AssertionError(); }
    static String separate() { throw new AssertionError(); }
    static String empty() { throw new AssertionError(); }
    static Class<?> primitive() { throw new AssertionError(); }
    static DynamicConstantProbe.Color color() { throw new AssertionError(); }
    static int field() { throw new AssertionError(); }
    static int maximum() { throw new AssertionError(); }
    static long nested() { throw new AssertionError(); }
    static String failure() { throw new AssertionError(); }
    static int invalidNull() { throw new AssertionError(); }
    static int invalidField() { throw new AssertionError(); }
    static String retry() { throw new AssertionError(); }
}

class WriteDynamicConstantValues {
    private static final ClassDesc PROBE = ClassDesc.of("DynamicConstantProbe");
    private static final ClassDesc HOLDER = ClassDesc.of("DynamicConstantProbe$Holder");
    private static final ClassDesc COLOR = ClassDesc.of("DynamicConstantProbe$Color");

    private static DirectMethodHandleDesc staticMethod(ClassDesc owner, String name, MethodTypeDesc type) {
        return MethodHandleDesc.ofMethod(DirectMethodHandleDesc.Kind.STATIC, owner, name, type);
    }

    private static void getter(ClassBuilder builder, String name, DynamicConstantDesc<?> value) {
        var type = value.constantType();
        builder.withMethodBody(name, MethodTypeDesc.of(type), ClassFile.ACC_STATIC, code -> {
            code.ldc(value);
            if (type.equals(CD_int)) code.ireturn();
            else if (type.equals(CD_long)) code.lreturn();
            else code.areturn();
        });
    }

    public static void main(String[] args) throws Exception {
        var make = staticMethod(PROBE, "make", MethodTypeDesc.of(CD_String, CD_String, CD_long));
        var twice = staticMethod(PROBE, "twice", MethodTypeDesc.of(CD_long, CD_long));
        var fail = staticMethod(PROBE, "fail", MethodTypeDesc.of(CD_String));
        var retry = staticMethod(PROBE, "retry", MethodTypeDesc.of(CD_String));
        var value = DynamicConstantDesc.ofNamed(BSM_INVOKE, "word", CD_String, make, "value ", 7);
        var field = DynamicConstantDesc.ofNamed(BSM_GET_STATIC_FINAL, "VALUE", CD_int, HOLDER);
        var defaultStaticFinal = staticMethod(ClassDesc.of("java.lang.invoke.ConstantBootstraps"),
                "getStaticFinal", MethodTypeDesc.of(CD_Object,
                        ClassDesc.of("java.lang.invoke.MethodHandles$Lookup"), CD_String, CD_Class));

        byte[] classfile = ClassFile.of().build(ClassDesc.of("DynamicConstantValues"), builder -> {
            builder.withVersion(55, 0);
            getter(builder, "value", value);
            getter(builder, "same", value);
            getter(builder, "separate", DynamicConstantDesc.ofNamed(BSM_INVOKE, "separate", CD_String,
                    make, "value ", 7));
            getter(builder, "empty", DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "empty", CD_String));
            getter(builder, "primitive", DynamicConstantDesc.ofNamed(BSM_PRIMITIVE_CLASS, "J", CD_Class));
            getter(builder, "color", DynamicConstantDesc.ofNamed(BSM_ENUM_CONSTANT, "BLUE", COLOR));
            getter(builder, "field", field);
            getter(builder, "maximum", DynamicConstantDesc.ofNamed(defaultStaticFinal, "MAX_VALUE", CD_int));
            getter(builder, "nested", DynamicConstantDesc.ofNamed(BSM_INVOKE, "nested", CD_long, twice, field));
            getter(builder, "failure", DynamicConstantDesc.ofNamed(BSM_INVOKE, "failure", CD_String, fail));
            getter(builder, "invalidNull", DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "invalid", CD_int));
            getter(builder, "invalidField", DynamicConstantDesc.ofNamed(BSM_GET_STATIC_FINAL, "mutable", CD_int, HOLDER));
            getter(builder, "retry", DynamicConstantDesc.ofNamed(BSM_INVOKE, "retry", CD_String, retry));
        });
        Files.write(Path.of(args[0], "DynamicConstantValues.class"), classfile);
    }
}
