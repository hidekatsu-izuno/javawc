import java.lang.invoke.MethodType;
import java.util.Arrays;

public class MethodTypeTransformProbe {
    private static int initialized;

    static class Reference {
        static { initialized++; }
    }

    public static void main(String[] args) {
        MethodType transformed = MethodType.methodType(void.class, boolean.class, byte.class,
                short.class, char.class, int.class, long.class, float.class, double.class,
                int[].class, Reference[][].class, Void.class, Reference.class);
        MethodType expectedWrapped = MethodType.methodType(Void.class, Boolean.class, Byte.class,
                Short.class, Character.class, Integer.class, Long.class, Float.class, Double.class,
                int[].class, Reference[][].class, Void.class, Reference.class);
        MethodType wrapped = transformed.wrap();
        System.out.println("wrap " + (wrapped == expectedWrapped) + " " + (wrapped.wrap() == wrapped)
                + " " + wrapped.toMethodDescriptorString());
        System.out.println("unwrap " + (wrapped.unwrap() == transformed) + " "
                + (wrapped.unwrap().unwrap() == transformed) + " " + (wrapped.unwrap().parameterType(10) == Void.class));
        MethodType expectedErased = MethodType.methodType(void.class, boolean.class, byte.class,
                short.class, char.class, int.class, long.class, float.class, double.class,
                Object.class, Object.class, Object.class, Object.class);
        MethodType erased = transformed.erase();
        System.out.println("erase " + (erased == expectedErased) + " " + (erased.erase() == erased)
                + " " + erased.toMethodDescriptorString());
        MethodType generic = transformed.generic();
        System.out.println("generic " + (generic == MethodType.genericMethodType(transformed.parameterCount()))
                + " " + (generic == wrapped.erase()) + " " + (generic.generic() == generic));

        MethodType mixed = MethodType.methodType(Integer.class, short.class, Long.class, Double.class,
                Integer[].class, double[][].class, Void.class);
        MethodType expectedMixed = MethodType.methodType(int.class, short.class, long.class, double.class,
                Integer[].class, double[][].class, Void.class);
        System.out.println("mixed " + (mixed.unwrap() == expectedMixed) + " " + mixed.unwrap());
        MethodType noArguments = MethodType.methodType(void.class);
        System.out.println("empty " + (noArguments.erase() == noArguments)
                + " " + (noArguments.unwrap() == noArguments)
                + " " + (noArguments.wrap() == MethodType.methodType(Void.class))
                + " " + (noArguments.generic() == MethodType.methodType(Object.class)));
        MethodType onlyReferences = MethodType.methodType(Reference.class, Reference[].class, Void.class);
        System.out.println("references " + (onlyReferences.wrap() == onlyReferences)
                + " " + (onlyReferences.unwrap() == onlyReferences) + " " + initialized);

        Class<?>[] nearLimit = new Class<?>[128];
        Arrays.fill(nearLimit, Long.class);
        nearLimit[127] = Integer.class;
        MethodType validWide = MethodType.methodType(Void.class, nearLimit).unwrap();
        System.out.println("slot limit " + validWide.parameterCount() + " " + (validWide.returnType() == void.class)
                + " " + (validWide.parameterType(127) == int.class));
        nearLimit[127] = Long.class;
        MethodType invalidWide = MethodType.methodType(Void.class, nearLimit);
        try {
            invalidWide.unwrap();
        } catch (IllegalArgumentException expected) {
            System.out.println("slot overflow " + (invalidWide.parameterType(127) == Long.class));
        }
    }
}
