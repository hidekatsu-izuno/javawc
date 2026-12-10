import java.io.Serializable;
import java.lang.classfile.ClassBuilder;
import java.lang.classfile.ClassFile;
import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDesc;
import java.lang.constant.DirectMethodHandleDesc.Kind;
import java.lang.constant.DynamicConstantDesc;
import java.lang.constant.MethodHandleDesc;
import java.lang.constant.MethodTypeDesc;
import java.lang.invoke.MethodHandles.Lookup;
import java.lang.invoke.MethodType;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

import static java.lang.constant.ConstantDescs.*;

public class MethodTypeConstantProbe {
    static int payloadInitializations;

    public static void main(String[] args) {
        MethodType first = MethodTypeValues.first();
        MethodType fromOtherClass = OtherMethodTypeValues.first();
        MethodType wide = MethodTypeValues.wide();
        System.out.println("intern " + (first == fromOtherClass) + " " + first.equals(fromOtherClass)
                + " " + first.equals(wide) + " " + (first instanceof Serializable));
        System.out.println("shape " + first + " " + first.toMethodDescriptorString()
                + " " + first.parameterCount() + " " + (first.returnType() == String.class)
                + " " + (first.parameterType(0) == MethodTypePayload[][].class));
        System.out.println("wide " + wide + " " + wide.hasPrimitives() + " " + wide.hasWrappers());
        MethodType empty = MethodTypeValues.empty();
        System.out.println("empty " + empty + " " + empty.parameterCount() + " " + empty.hasPrimitives());
        System.out.println("flags " + first.hasPrimitives() + " " + first.hasWrappers());
        int hash = 31 + first.returnType().hashCode();
        for (Class<?> parameter : first.parameterArray()) {
            hash = 31 * hash + parameter.hashCode();
        }
        System.out.println("hash " + (hash == first.hashCode()) + " " + (hash == fromOtherClass.hashCode()));
        Class<?>[] array = first.parameterArray();
        array[0] = Object.class;
        List<Class<?>> list = first.parameterList();
        try {
            list.set(0, Object.class);
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable " + (list.get(0) == first.parameterType(0))
                    + " " + (first.parameterArray()[0] == MethodTypePayload[][].class));
        }
        try {
            first.parameterType(-1);
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("bad index");
        }
        try {
            MethodTypeValues.hidden();
        } catch (IllegalAccessError expected) {
            System.out.println("hidden class");
        }
        try {
            MethodTypeValues.missing();
        } catch (NoClassDefFoundError expected) {
            System.out.println("missing class");
        }
        System.out.println("initialized " + payloadInitializations);
    }
}

class MethodTypePayload {
    static { MethodTypeConstantProbe.payloadInitializations++; }
}

// The generator overwrites these classes after javac type-checks the probes.
class MethodTypeValues {
    static MethodType first() { throw new AssertionError(); }
    static MethodType wide() { throw new AssertionError(); }
    static MethodType empty() { throw new AssertionError(); }
    static MethodType hidden() { throw new AssertionError(); }
    static MethodType missing() { throw new AssertionError(); }
}

class OtherMethodTypeValues {
    static MethodType first() { throw new AssertionError(); }
}

class MethodTypeBootstrapProbe {
    static int bootstraps;
    static int argumentResolutions;

    static String describe(Lookup lookup, String name, Class<?> type, MethodType signature) {
        bootstraps++;
        return name + " " + signature + " " + (lookup.lookupClass() == BootstrapMethodTypeValues.class);
    }

    static MethodType choose(Lookup lookup, String name, Class<?> type, MethodType... signatures) {
        return signatures[1];
    }

    static MethodType orderedArg(Lookup lookup, String name, Class<?> type, MethodType value) {
        argumentResolutions++;
        return value;
    }

    public static void main(String[] args) {
        MethodTypeConstantProbe.main(args);
        System.out.println(BootstrapMethodTypeValues.describe());
        System.out.println("cached " + (BootstrapMethodTypeValues.describe() == BootstrapMethodTypeValues.describe()));
        MethodType chosen = BootstrapMethodTypeValues.chosen();
        System.out.println("chosen " + (chosen == MethodTypeValues.first()) + " " + chosen.lastParameterType());
        System.out.println("empty last " + (MethodTypeValues.empty().lastParameterType() == void.class));
        try {
            BootstrapMethodTypeValues.inaccessible();
        } catch (IllegalAccessError expected) {
            System.out.println("bootstrap hidden class " + argumentResolutions);
        }
        System.out.println("bootstrap executions " + bootstraps);
    }
}

class BootstrapMethodTypeValues {
    static String describe() { throw new AssertionError(); }
    static MethodType chosen() { throw new AssertionError(); }
    static String inaccessible() { throw new AssertionError(); }
}

class WriteMethodTypeValues {
    private static final ClassDesc SHARED_CLASS = ClassDesc.of("MethodTypePayload");
    private static final ClassDesc PROBE = ClassDesc.of("MethodTypeBootstrapProbe");
    private static final ClassDesc HIDDEN = ClassDesc.of("secret.Hidden");
    private static final MethodTypeDesc SHARED = MethodTypeDesc.of(CD_String, SHARED_CLASS.arrayType(2), CD_int);
    private static final MethodTypeDesc WIDE = MethodTypeDesc.of(CD_Integer, CD_Long);
    private static final MethodTypeDesc INACCESSIBLE = MethodTypeDesc.of(CD_void, HIDDEN);

    private static void load(ClassBuilder builder, String name, ClassDesc result, ConstantDesc constant) {
        builder.withMethodBody(name, MethodTypeDesc.of(result), ClassFile.ACC_STATIC,
                code -> code.ldc(constant).areturn());
    }

    private static void store(Path root, ClassDesc type, byte[] classfile) throws Exception {
        String descriptor = type.descriptorString();
        Path file = root.resolve(descriptor.substring(1, descriptor.length() - 1) + ".class");
        Files.createDirectories(file.getParent());
        Files.write(file, classfile);
    }

    public static void main(String[] args) throws Exception {
        var root = Path.of(args[0]);
        var values = ClassDesc.of("MethodTypeValues");
        store(root, values, ClassFile.of().build(values, builder -> {
            builder.withVersion(52, 0);
            load(builder, "first", CD_MethodType, SHARED);
            for (int i = 0; i < 270; i++) {
                builder.constantPool().utf8Entry("padding " + i);
            }
            load(builder, "wide", CD_MethodType, WIDE);
            load(builder, "empty", CD_MethodType, MTD_void);
            load(builder, "hidden", CD_MethodType, INACCESSIBLE);
            load(builder, "missing", CD_MethodType, MethodTypeDesc.of(ClassDesc.of("absent.Missing")));
        }));
        var other = ClassDesc.of("OtherMethodTypeValues");
        store(root, other, ClassFile.of().build(other, builder -> {
            builder.withVersion(52, 0);
            load(builder, "first", CD_MethodType, SHARED);
        }));
        store(root, HIDDEN, ClassFile.of().build(HIDDEN, builder -> builder.withVersion(52, 0).withFlags(ClassFile.ACC_SUPER)));

        var bootstrapValues = ClassDesc.of("BootstrapMethodTypeValues");
        var describe = MethodHandleDesc.ofMethod(Kind.STATIC, PROBE, "describe", MethodTypeDesc.of(CD_String,
                CD_MethodHandles_Lookup, CD_String, CD_Class, CD_MethodType));
        var choose = MethodHandleDesc.ofMethod(Kind.STATIC, PROBE, "choose", MethodTypeDesc.of(CD_MethodType,
                CD_MethodHandles_Lookup, CD_String, CD_Class, CD_MethodType.arrayType()));
        var order = MethodHandleDesc.ofMethod(Kind.STATIC, PROBE, "orderedArg", MethodTypeDesc.of(CD_MethodType,
                CD_MethodHandles_Lookup, CD_String, CD_Class, CD_MethodType));
        var resolved = DynamicConstantDesc.ofNamed(order, "available", CD_MethodType, SHARED);
        store(root, bootstrapValues, ClassFile.of().build(bootstrapValues, builder -> {
            builder.withVersion(55, 0);
            load(builder, "describe", CD_String, DynamicConstantDesc.ofNamed(describe, "metadata", CD_String, SHARED));
            load(builder, "chosen", CD_MethodType, DynamicConstantDesc.ofNamed(choose, "pick", CD_MethodType, WIDE, SHARED));
            load(builder, "inaccessible", CD_String, DynamicConstantDesc.ofNamed(choose, "hidden", CD_String, resolved, INACCESSIBLE));
        }));
    }
}
