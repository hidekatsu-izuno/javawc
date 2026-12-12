import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class VarargsAdapterProbe {
    static Object take(Object value) { return value; }
    static int count(Object[] values) { return values.length; }
    static int words(String... values) { return values.length; }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle take = lookup.findStatic(VarargsAdapterProbe.class, "take",
                MethodType.methodType(Object.class, Object.class));
        MethodHandle ints = take.asVarargsCollector(int[].class);
        int[] numbers = (int[]) ints.invoke(3, 5, 8);
        System.out.println(numbers.length + ":" + numbers[2]);
        System.out.println(ints.type().parameterType(0) == int[].class);
        System.out.println(ints.asFixedArity().type() == ints.type());
        System.out.println(ints.asFixedArity() == ints.asFixedArity());

        MethodHandle count = lookup.findStatic(VarargsAdapterProbe.class, "count",
                MethodType.methodType(int.class, Object[].class));
        MethodHandle collect = count.asVarargsCollector(Object[].class);
        System.out.println(collect.asFixedArity() == count);
        System.out.println(collect.asVarargsCollector(Object[].class) == collect);
        System.out.println((int) collect.invoke());
        System.out.println((int) collect.invoke(1, "two", null));
        MethodHandle strings = collect.asVarargsCollector(String[].class);
        System.out.println((int) strings.invoke("a", "b"));
        System.out.println(strings.asFixedArity().type().parameterType(0) == String[].class);

        MethodHandle words = lookup.findStatic(VarargsAdapterProbe.class, "words",
                MethodType.methodType(int.class, String[].class));
        System.out.println(words.asFixedArity() == words.asFixedArity());
        System.out.println(words.asVarargsCollector(String[].class) == words);
        for (Class<?> bad : new Class<?>[] {Object.class, int[].class, null}) {
            try {
                System.out.println(words.asVarargsCollector(bad));
            } catch (IllegalArgumentException | NullPointerException failure) {
                System.out.println(failure.getClass().getName());
            }
        }
    }
}
