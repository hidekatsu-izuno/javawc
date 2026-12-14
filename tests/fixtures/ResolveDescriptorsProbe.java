import java.lang.constant.ClassDesc;
import java.lang.constant.Constable;
import java.lang.constant.ConstantDesc;
import java.lang.constant.MethodTypeDesc;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class ResolveDescriptorsProbe {
    static boolean initialized;
    static class Lazy {
        static { initialized = true; }
    }

    public static void main(String[] args) throws Exception {
        var lookup = MethodHandles.lookup();
        try (var bytes = ResolveDescriptorsProbe.class.getResourceAsStream("/hidden.bin")) {
            Class<?> hidden = lookup.defineHiddenClass(bytes.readAllBytes(), false).lookupClass();
            System.out.println("hidden=" + hidden.describeConstable().isEmpty()
                    + "/" + hidden.arrayType().arrayType().describeConstable().isEmpty()
                    + "/" + MethodType.methodType(hidden).describeConstable().isEmpty()
                    + "/" + MethodType.methodType(int.class, hidden.arrayType()).describeConstable().isEmpty());
        }
        for (Class<?> type : new Class<?>[]{boolean.class, byte.class, char.class, short.class,
                int.class, long.class, float.class, double.class, void.class,
                int[][][].class, String.class, Lazy.class, Lazy[][].class}) {
            ClassDesc desc = type.describeConstable().orElseThrow();
            System.out.println(desc.descriptorString() + "/" + (desc.resolveConstantDesc(lookup) == type));
            Constable nominal = type;
            ConstantDesc erased = nominal.describeConstable().orElseThrow();
            if (!desc.equals(erased) || erased.resolveConstantDesc(lookup) != type)
                throw new AssertionError("erased class descriptor");
        }
        for (MethodType type : new MethodType[]{MethodType.methodType(void.class),
                MethodType.methodType(Lazy[].class, int.class, String.class, long[][].class)}) {
            MethodTypeDesc desc = type.describeConstable().orElseThrow();
            System.out.println(desc.descriptorString() + "/" + (desc.resolveConstantDesc(lookup) == type));
            ConstantDesc erased = ((Constable)type).describeConstable().orElseThrow();
            if (!desc.equals(erased) || erased.resolveConstantDesc(lookup) != type)
                throw new AssertionError("erased method descriptor");
        }
        var nested = ResolveDescriptorsProbe.class.describeConstable().orElseThrow().nested("Lazy");
        var edited = MethodTypeDesc.of(nested.arrayType(), nested)
                .insertParameterTypes(0, int.class.describeConstable().orElseThrow())
                .changeParameterType(1, nested.arrayType(2));
        System.out.println("edited=" + (edited.resolveConstantDesc(lookup)
                == MethodType.methodType(Lazy[].class, int.class, Lazy[][].class)));
        var limited = lookup.dropLookupMode(MethodHandles.Lookup.PACKAGE);
        for (ConstantDesc desc : new ConstantDesc[] {
                Lazy[][].class.describeConstable().orElseThrow(),
                MethodType.methodType(Lazy.class).describeConstable().orElseThrow(),
                MethodType.methodType(void.class, Lazy[].class).describeConstable().orElseThrow()}) {
            try {
                desc.resolveConstantDesc(limited);
                throw new AssertionError("lookup should reject package-private class");
            } catch (IllegalAccessException expected) {
                System.out.println("denied");
            }
        }
        System.out.println("initialized=" + initialized);
        try {
            ClassDesc.of("missing.Example").arrayType().resolveConstantDesc(lookup);
        } catch (ClassNotFoundException e) {
            System.out.println("missing");
        }
        try {
            ClassDesc.of("ResolveDescriptorsProbe$Lazy").resolveConstantDesc(MethodHandles.publicLookup());
        } catch (ReflectiveOperationException | TypeNotPresentException e) {
            System.out.println(e.getClass().getName());
        }
        try {
            MethodTypeDesc.ofDescriptor("(Lmissing/Param;)V").resolveConstantDesc(lookup);
        } catch (ReflectiveOperationException | TypeNotPresentException e) {
            System.out.println(e.getClass().getName());
        }
    }
}

final class DescriptorHidden {}
