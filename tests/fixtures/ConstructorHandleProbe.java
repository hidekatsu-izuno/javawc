import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.WrongMethodTypeException;

public class ConstructorHandleProbe {
    static int initialized;
    public static class Value {
        static { initialized++; }
        final long number;
        final String name;
        public Value(long number, String name) {
            if (number < 0) throw new IllegalStateException(name);
            this.number = number;
            this.name = name;
        }
        public Value(String... args) { this(args.length, args[0]); }
    }
    private ConstructorHandleProbe() {}

    static MethodHandle dynamic(Class<?> type, MethodType signature) throws Exception {
        return MethodHandles.lookup().findConstructor(type, signature);
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodType signature = MethodType.methodType(void.class, long.class, String.class);
        MethodHandle ctor = lookup.findConstructor(Value.class, signature);
        System.out.println(ctor.type());
        System.out.println(ctor.isVarargsCollector());
        System.out.println(initialized);
        Value first = (Value) ctor.invokeExact(27L, "first");
        Value second = (Value) ctor.invoke(42, "second");
        System.out.println(first.number + ":" + first.name);
        System.out.println(second.number + ":" + second.name);
        System.out.println(first != second);
        System.out.println(initialized);
        try {
            Value bad = (Value) ctor.invokeExact(-1L, "failed");
            System.out.println(bad.name);
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            Object wrong = (Object) ctor.invokeExact(1L, "wrong");
            System.out.println(wrong);
        } catch (WrongMethodTypeException expected) {
            System.out.println("wrong type");
        }
        MethodHandle array = lookup.findConstructor(Value.class, MethodType.methodType(void.class, String[].class));
        System.out.println(array.isVarargsCollector());
        Value words = (Value) array.invokeExact(new String[] {"one", "two"});
        System.out.println(words.number + ":" + words.name);
        MethodType empty = MethodType.methodType(void.class);
        MethodHandle own = dynamic(ConstructorHandleProbe.class, empty);
        System.out.println(own.invokeWithArguments().getClass() == ConstructorHandleProbe.class);
        try {
            MethodHandles.publicLookup().findConstructor(ConstructorHandleProbe.class, empty);
        } catch (IllegalAccessException denied) {
            System.out.println("private");
        }
        for (MethodType missing : new MethodType[] {empty, signature.changeReturnType(Value.class)}) {
            try {
                System.out.println(lookup.findConstructor(Value.class, missing));
            } catch (NoSuchMethodException expected) {
                System.out.println("missing");
            }
        }
        try {
            System.out.println(lookup.findConstructor(int[].class, empty));
        } catch (NoSuchMethodException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
