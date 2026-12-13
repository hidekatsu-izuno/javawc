import java.lang.classfile.ClassBuilder;
import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDesc;
import java.lang.constant.DirectMethodHandleDesc;
import java.lang.constant.DirectMethodHandleDesc.Kind;
import java.lang.constant.DynamicConstantDesc;
import java.lang.constant.MethodHandleDesc;
import java.lang.constant.MethodTypeDesc;
import java.lang.invoke.MethodHandles.Lookup;
import java.nio.file.Files;
import java.nio.file.Path;

import static java.lang.constant.ConstantDescs.*;

public class ApplicationBootstrapProbe {
    static int arguments;
    static int initializedAfter = -1;
    static int executions;
    static int failures;

    static String argument() { arguments++; return "nested"; }
    static String[] array() { return new String[] {"a", "b"}; }

    public static void main(String[] args) {
        System.out.println("before " + arguments + " " + initializedAfter);
        System.out.println(ApplicationValues.info());
        System.out.println("initialized after " + initializedAfter);
        Lookup lookup = ApplicationValues.lookup();
        System.out.println("lookup " + (lookup.lookupClass() == ApplicationValues.class) + " "
                + lookup.lookupModes() + " " + lookup.hasPrivateAccess() + " " + lookup);
        Object first = ApplicationValues.first();
        System.out.println("cache " + (first == ApplicationValues.same()) + " "
                + (first != ApplicationValues.distinct()) + " " + executions);
        System.out.println("number " + ApplicationValues.number());
        System.out.println(ApplicationValues.made().value);
        System.out.println(ApplicationValues.gather());
        System.out.println(ApplicationValues.pack());
        System.out.println(ApplicationValues.fromInterface());
        System.out.println("void " + ApplicationValues.voidReference());

        for (int i = 0; i < 10; i++) {
            try {
                switch (i) {
                    case 0: ApplicationValues.badPrefix(); break;
                    case 1: ApplicationValues.badArity(); break;
                    case 2: ApplicationValues.badResult(); break;
                    case 3: case 5: ApplicationValues.throwing(); break;
                    case 4: ApplicationValues.voidPrimitive(); break;
                    case 6: ApplicationValues.inaccessible(); break;
                    case 7: ApplicationValues.six(); break;
                    case 8: ApplicationValues.seven(); break;
                    default: ApplicationValues.badGather();
                }
            } catch (LinkageError expected) {
                Throwable cause = expected.getCause();
                System.out.println("failure " + i + " " + expected.getClass().getSimpleName() + " "
                        + (cause == null ? "-" : cause.toString())
                        + " " + arguments + " " + executions + " " + failures);
            }
        }
    }
}

class ApplicationBootstraps {
    static { ApplicationBootstrapProbe.initializedAfter = ApplicationBootstrapProbe.arguments; }

    static String info(Lookup lookup, Object name, Object type, long number, Class<?> token, String text) {
        return lookup.lookupClass().getName() + " " + name + " " + (type == String.class)
                + " " + number + " " + token.getName() + " " + text;
    }

    static Lookup lookup(Lookup lookup, String name, Class<?> type) { return lookup; }

    static Object fresh(Lookup lookup, String name, Class<?> type) {
        ApplicationBootstrapProbe.executions++;
        return new Object();
    }

    static Object number(Lookup lookup, String name, Class<?> type) { return Short.valueOf((short) 27); }

    static String gather(Lookup lookup, String name, Class<?> type, long... values) {
        return "gather " + values.length + " " + values[0] + " " + values[1];
    }

    static String pack(Lookup lookup, String name, Class<?> type, Object... values) {
        return "pack " + values.length + " " + (values[0] instanceof String[]);
    }

    static void voidValue(Lookup lookup, String name, Class<?> type) { ApplicationBootstrapProbe.executions++; }

    static String badPrefix(Object lookup, String name, Class<?> type, String extra) { return "unexpected"; }

    static int badResult(Lookup lookup, String name, Class<?> type) {
        ApplicationBootstrapProbe.executions++;
        return 4;
    }

    static Object throwing(Lookup lookup, String name, Class<?> type) {
        ApplicationBootstrapProbe.failures++;
        throw new IllegalStateException("bootstrap implementation failed");
    }

    private static String privateMethod(Lookup lookup, String name, Class<?> type) { return "unexpected"; }
}

interface ApplicationBootstrapInterface {
    static String create(Lookup lookup, String name, Class<?> type) { return "interface " + name; }
}

class ApplicationBootstrapResult {
    final String value;

    ApplicationBootstrapResult(Lookup lookup, String name, Class<?> type, int value) {
        this.value = "constructor " + (lookup.lookupClass() == ApplicationValues.class)
                + " " + name + " " + (type == ApplicationBootstrapResult.class) + " " + value;
    }
}

// The generator overwrites this class after javac type-checks the probe.
class ApplicationValues {
    static String info() { throw new AssertionError(); }
    static Lookup lookup() { throw new AssertionError(); }
    static Object first() { throw new AssertionError(); }
    static Object same() { throw new AssertionError(); }
    static Object distinct() { throw new AssertionError(); }
    static long number() { throw new AssertionError(); }
    static ApplicationBootstrapResult made() { throw new AssertionError(); }
    static String gather() { throw new AssertionError(); }
    static String pack() { throw new AssertionError(); }
    static String fromInterface() { throw new AssertionError(); }
    static Object voidReference() { throw new AssertionError(); }
    static String six() { throw new AssertionError(); }
    static String seven() { throw new AssertionError(); }
    static String badGather() { throw new AssertionError(); }
    static String badPrefix() { throw new AssertionError(); }
    static String badArity() { throw new AssertionError(); }
    static String badResult() { throw new AssertionError(); }
    static Object throwing() { throw new AssertionError(); }
    static int voidPrimitive() { throw new AssertionError(); }
    static String inaccessible() { throw new AssertionError(); }
}

class WriteApplicationValues {
    private static final ClassDesc PROBE = ClassDesc.of("ApplicationBootstrapProbe");
    private static final ClassDesc BOOTSTRAPS = ClassDesc.of("ApplicationBootstraps");
    private static final ClassDesc RESULT = ClassDesc.of("ApplicationBootstrapResult");
    private static final ClassDesc INTERFACE = ClassDesc.of("ApplicationBootstrapInterface");

    private static DirectMethodHandleDesc bootstrap(String name, ClassDesc result, ClassDesc... extra) {
        ClassDesc[] params = new ClassDesc[3 + extra.length];
        params[0] = CD_MethodHandles_Lookup;
        params[1] = CD_String;
        params[2] = CD_Class;
        System.arraycopy(extra, 0, params, 3, extra.length);
        return MethodHandleDesc.ofMethod(Kind.STATIC, BOOTSTRAPS, name, MethodTypeDesc.of(result, params));
    }

    private static void load(ClassBuilder builder, String name, DynamicConstantDesc<?> value) {
        var type = value.constantType();
        builder.withMethodBody(name, MethodTypeDesc.of(type), ClassFile.ACC_STATIC, code -> {
            code.ldc(value);
            switch (type.descriptorString()) {
                case "I" -> code.ireturn();
                case "J" -> code.lreturn();
                default -> code.areturn();
            }
        });
    }

    public static void main(String[] args) throws Exception {
        var argument = MethodHandleDesc.ofMethod(Kind.STATIC, PROBE, "argument", MethodTypeDesc.of(CD_String));
        var nested = DynamicConstantDesc.ofNamed(BSM_INVOKE, "nested", CD_String, argument);
        var badNested = DynamicConstantDesc.ofNamed(BSM_INVOKE, "alsoNested", CD_String, argument);
        var arrayMaker = MethodHandleDesc.ofMethod(Kind.STATIC, PROBE, "array", MethodTypeDesc.of(CD_String.arrayType()));
        var array = DynamicConstantDesc.ofNamed(BSM_INVOKE, "array", CD_String.arrayType(), arrayMaker);
        var info = MethodHandleDesc.ofMethod(Kind.STATIC, BOOTSTRAPS, "info", MethodTypeDesc.of(CD_String,
                CD_MethodHandles_Lookup, CD_Object, CD_Object, CD_long, CD_Class, CD_String));
        var first = DynamicConstantDesc.ofNamed(bootstrap("fresh", CD_Object), "first", CD_Object);
        var fromInterface = MethodHandleDesc.ofMethod(Kind.INTERFACE_STATIC, INTERFACE, "create",
                MethodTypeDesc.of(CD_String, CD_MethodHandles_Lookup, CD_String, CD_Class));
        var constructor = MethodHandleDesc.ofConstructor(RESULT, CD_MethodHandles_Lookup, CD_String, CD_Class, CD_int);
        var invalid = MethodHandleDesc.ofMethod(Kind.STATIC, BOOTSTRAPS, "badPrefix",
                MethodTypeDesc.of(CD_String, CD_Object, CD_String, CD_Class, CD_String));

        byte[] classfile = ClassFile.of().build(ClassDesc.of("ApplicationValues"), builder -> {
            builder.withVersion(55, 0);
            load(builder, "info", DynamicConstantDesc.ofNamed(info, "info", CD_String, 7, CD_Integer, nested));
            load(builder, "lookup", DynamicConstantDesc.ofNamed(bootstrap("lookup", CD_MethodHandles_Lookup),
                    "lookup", CD_MethodHandles_Lookup));
            load(builder, "first", first);
            load(builder, "same", first);
            load(builder, "distinct", DynamicConstantDesc.ofNamed(bootstrap("fresh", CD_Object), "distinct", CD_Object));
            load(builder, "number", DynamicConstantDesc.ofNamed(bootstrap("number", CD_Object), "number", CD_long));
            load(builder, "made", DynamicConstantDesc.ofNamed(constructor, "made", RESULT, 9));
            load(builder, "gather", DynamicConstantDesc.ofNamed(bootstrap("gather", CD_String, CD_long.arrayType()),
                    "gather", CD_String, 13, 17L));
            load(builder, "pack", DynamicConstantDesc.ofNamed(bootstrap("pack", CD_String, CD_Object.arrayType()),
                    "pack", CD_String, array));
            load(builder, "fromInterface", DynamicConstantDesc.ofNamed(fromInterface, "fromInterface", CD_String));
            load(builder, "voidReference", DynamicConstantDesc.ofNamed(bootstrap("voidValue", CD_void), "voidRef", CD_Object));
            load(builder, "badPrefix", DynamicConstantDesc.ofNamed(invalid, "badPrefix", CD_String, badNested));
            load(builder, "badArity", DynamicConstantDesc.ofNamed(bootstrap("fresh", CD_Object), "badArity", CD_String, 1));
            load(builder, "six", DynamicConstantDesc.ofNamed(bootstrap("fresh", CD_Object),
                    "six", CD_String, 1, 2, 3, 4, 5, 6));
            load(builder, "seven", DynamicConstantDesc.ofNamed(bootstrap("fresh", CD_Object),
                    "seven", CD_String, 1, 2, 3, 4, 5, 6, 7));
            load(builder, "badGather", DynamicConstantDesc.ofNamed(bootstrap("gather", CD_String, CD_long.arrayType()),
                    "badGather", CD_String, 2.5, 3L));
            load(builder, "badResult", DynamicConstantDesc.ofNamed(bootstrap("badResult", CD_int), "badResult", CD_String));
            load(builder, "throwing", DynamicConstantDesc.ofNamed(bootstrap("throwing", CD_Object), "throwing", CD_Object));
            load(builder, "voidPrimitive", DynamicConstantDesc.ofNamed(bootstrap("voidValue", CD_void), "voidPrim", CD_int));
            load(builder, "inaccessible", DynamicConstantDesc.ofNamed(bootstrap("privateMethod", CD_String), "private", CD_String));
        });
        Files.write(Path.of(args[0], "ApplicationValues.class"), classfile);
    }
}
