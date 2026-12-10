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

public class DynamicConstantSpecialProbe {
    static int arguments;

    static String argument() { arguments++; return "argument"; }
    static String[] array() { return new String[] {"array", "tail"}; }

    public static void main(String[] args) {
        System.out.println(SpecialValues.virtualCall());
        System.out.println(SpecialValues.distantCall());
        System.out.println(SpecialValues.interfaceCall());
        System.out.println(SpecialValues.privateCall());
        System.out.println(SpecialValues.varargsCall());
        System.out.println(SpecialValues.fixedCall());
        System.out.println(SpecialInterfaceValues.currentInterface());
        System.out.println(SpecialInterfaceValues.parentInterface());
        try {
            System.out.println("object handle " + (SpecialInterfaceValues.objectMethod() == SpecialReceiver.class));
        } catch (BootstrapMethodError expected) {
            Throwable cause = expected.getCause();
            System.out.println("object handle " + cause.getClass().getSimpleName() + " " + cause.getMessage());
        }
        for (int i = 0; i < 8; i++) {
            try {
                switch (i) {
                    case 0: SpecialValues.wrongReceiver(); break;
                    case 1: SpecialValues.nullReceiver(); break;
                    case 2: SpecialValues.wrongArgument(); break;
                    case 3: SpecialValues.missing(); break;
                    case 4: SpecialValues.staticMember(); break;
                    case 5: SpecialValues.unrelatedInterface(); break;
                    case 6: SpecialValues.indirectInterface(); break;
                    default: SpecialValues.abstractMember();
                }
            } catch (LinkageError expected) {
                Throwable cause = expected.getCause();
                System.out.println("failure " + i + " " + expected.getClass().getSimpleName() + " "
                        + (cause == null ? "-" : cause.getClass().getSimpleName()) + " " + arguments);
            }
        }
    }
}

class SpecialTop {
    public String describe(String value) { return "top " + value; }
    public String gather(String[] values) { return "top gather"; }
    public String pass(String... values) { return "top pass"; }
    public static String staticMember(String value) { return "static " + value; }
}

class SpecialMiddle extends SpecialTop {
    @Override public String describe(String value) { return "middle " + value; }
    @Override public String gather(String... values) { return "gather " + values.length + " " + values[1]; }
    @Override public String pass(String[] values) { return "pass " + values.length + " " + values[0]; }
}

interface SpecialParentDefaults {
    default String parent(String value) { return "parent " + value; }
}

interface SpecialDefaults extends SpecialParentDefaults {
    default String fallback(String value) { return "default " + value; }
    String abstractName(String value);
}

interface SpecialOther {
    default String unrelated(String value) { return "other " + value; }
}

interface SpecialInterfaceValues extends SpecialParentDefaults {
    static String currentInterface() { throw new AssertionError(); }
    static String parentInterface() { throw new AssertionError(); }
    static Class<?> objectMethod() { throw new AssertionError(); }
}

// The generator overwrites this class after javac type-checks the probe.
abstract class SpecialValues extends SpecialMiddle implements SpecialDefaults {
    static String virtualCall() { throw new AssertionError(); }
    static String distantCall() { throw new AssertionError(); }
    static String interfaceCall() { throw new AssertionError(); }
    static String privateCall() { throw new AssertionError(); }
    static String varargsCall() { throw new AssertionError(); }
    static String fixedCall() { throw new AssertionError(); }
    static String wrongReceiver() { throw new AssertionError(); }
    static String nullReceiver() { throw new AssertionError(); }
    static String wrongArgument() { throw new AssertionError(); }
    static String missing() { throw new AssertionError(); }
    static String staticMember() { throw new AssertionError(); }
    static String unrelatedInterface() { throw new AssertionError(); }
    static String indirectInterface() { throw new AssertionError(); }
    static String abstractMember() { throw new AssertionError(); }
}

class SpecialReceiver extends SpecialValues implements SpecialInterfaceValues {
    @Override public String describe(String value) { return "receiver " + value; }
    @Override public String fallback(String value) { return "override " + value; }
    @Override public String abstractName(String value) { return "override " + value; }
}

class WriteSpecialValues {
    private static final ClassDesc PROBE = ClassDesc.of("DynamicConstantSpecialProbe");
    private static final ClassDesc TOP = ClassDesc.of("SpecialTop");
    private static final ClassDesc MIDDLE = ClassDesc.of("SpecialMiddle");
    private static final ClassDesc DEFAULTS = ClassDesc.of("SpecialDefaults");
    private static final ClassDesc PARENT = ClassDesc.of("SpecialParentDefaults");
    private static final ClassDesc OTHER = ClassDesc.of("SpecialOther");
    private static final ClassDesc VALUES = ClassDesc.of("SpecialValues");
    private static final ClassDesc INTERFACE_VALUES = ClassDesc.of("SpecialInterfaceValues");
    private static final ClassDesc RECEIVER = ClassDesc.of("SpecialReceiver");
    private static final MethodTypeDesc TEXT = MethodTypeDesc.of(CD_String, CD_String);
    private static final MethodTypeDesc ARRAY = MethodTypeDesc.of(CD_String, CD_String.arrayType());

    private static DynamicConstantDesc<?> invoke(String name, ClassDesc type, ConstantDesc... args) {
        return DynamicConstantDesc.ofNamed(BSM_INVOKE, name, type, args);
    }

    private static void load(ClassBuilder builder, String name, ConstantDesc... args) {
        builder.withMethodBody(name, MethodTypeDesc.of(CD_String), ClassFile.ACC_PUBLIC | ClassFile.ACC_STATIC,
                code -> code.ldc(invoke(name, CD_String, args)).areturn());
    }

    private static MethodHandleDesc special(Kind kind, ClassDesc owner, String name, MethodTypeDesc type) {
        return MethodHandleDesc.ofMethod(kind, owner, name, type);
    }

    public static void main(String[] args) throws Exception {
        var virtual = MethodHandleDesc.ofMethod(Kind.VIRTUAL, TOP, "describe", TEXT);
        var direct = special(Kind.SPECIAL, TOP, "describe", TEXT);
        var receiver = invoke("receiver", RECEIVER, MethodHandleDesc.ofConstructor(RECEIVER));
        var other = invoke("other", TOP, MethodHandleDesc.ofConstructor(TOP));
        var empty = DynamicConstantDesc.ofNamed(BSM_NULL_CONSTANT, "empty", VALUES);
        var array = invoke("array", CD_String.arrayType(),
                MethodHandleDesc.ofMethod(Kind.STATIC, PROBE, "array", MethodTypeDesc.of(CD_String.arrayType())));
        var argument = invoke("argument", CD_String,
                MethodHandleDesc.ofMethod(Kind.STATIC, PROBE, "argument", MethodTypeDesc.of(CD_String)));

        byte[] classfile = ClassFile.of().build(VALUES, builder -> {
            builder.withVersion(55, 0).withFlags(ClassFile.ACC_SUPER | ClassFile.ACC_ABSTRACT)
                    .withSuperclass(MIDDLE).withInterfaceSymbols(DEFAULTS);
            builder.withMethodBody("<init>", MTD_void, 0,
                    code -> code.aload(0).invokespecial(MIDDLE, "<init>", MTD_void, false).return_());
            builder.withMethodBody("hidden", TEXT, ClassFile.ACC_PRIVATE, code -> code.aload(1).areturn());
            load(builder, "virtualCall", virtual, receiver, "test");
            load(builder, "distantCall", direct, receiver, "test");
            load(builder, "interfaceCall", special(Kind.INTERFACE_SPECIAL, DEFAULTS, "fallback", TEXT), receiver, "test");
            load(builder, "privateCall", special(Kind.SPECIAL, VALUES, "hidden", TEXT), receiver, "hidden");
            load(builder, "varargsCall", special(Kind.SPECIAL, TOP, "gather", ARRAY), receiver, "one", "two");
            load(builder, "fixedCall", special(Kind.SPECIAL, TOP, "pass", ARRAY), receiver, array);
            load(builder, "wrongReceiver", direct, other, "test");
            load(builder, "nullReceiver", direct, empty, "test");
            load(builder, "wrongArgument", direct, empty, 1);
            load(builder, "missing", special(Kind.SPECIAL, VALUES, "missingMember", TEXT), receiver, "test");
            load(builder, "staticMember", special(Kind.SPECIAL, TOP, "staticMember", TEXT), receiver, "test");
            load(builder, "unrelatedInterface", special(Kind.INTERFACE_SPECIAL, OTHER, "unrelated", TEXT), receiver, "test");
            load(builder, "indirectInterface", special(Kind.INTERFACE_SPECIAL, PARENT, "parent", TEXT), receiver, "test");
            load(builder, "abstractMember", special(Kind.INTERFACE_SPECIAL, DEFAULTS, "abstractName", TEXT), receiver, argument);
        });
        Files.write(Path.of(args[0], "SpecialValues.class"), classfile);

        byte[] interfaceFile = ClassFile.of().build(INTERFACE_VALUES, builder -> {
            builder.withVersion(55, 0).withFlags(ClassFile.ACC_INTERFACE | ClassFile.ACC_ABSTRACT)
                    .withInterfaceSymbols(PARENT);
            builder.withMethodBody("hidden", TEXT, ClassFile.ACC_PRIVATE, code -> code.aload(1).areturn());
            load(builder, "currentInterface", special(Kind.INTERFACE_SPECIAL, INTERFACE_VALUES, "hidden", TEXT),
                    receiver, "interface private");
            load(builder, "parentInterface", special(Kind.INTERFACE_SPECIAL, PARENT, "parent", TEXT), receiver, "interface");
            var getClass = special(Kind.SPECIAL, CD_Object, "getClass", MethodTypeDesc.of(CD_Class));
            builder.withMethodBody("objectMethod", MethodTypeDesc.of(CD_Class), ClassFile.ACC_PUBLIC | ClassFile.ACC_STATIC,
                    code -> code.ldc(invoke("objectMethod", CD_Class, getClass, receiver)).areturn());
        });
        Files.write(Path.of(args[0], "SpecialInterfaceValues.class"), interfaceFile);
    }
}
