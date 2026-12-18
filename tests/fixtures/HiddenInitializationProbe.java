import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodHandles.Lookup;

public class HiddenInitializationProbe {
    public static int calls;
    public static String initialized;

    public static class Body {
        static int value = initialize();
        static int initialize() {
            HiddenInitializationProbe.initialized = Body.class.getName();
            throw new IllegalStateException("attempt " + ++HiddenInitializationProbe.calls);
        }
        public static int read() { return value; }
    }

    private static Throwable check(Lookup lookup, int attempt) throws Exception {
        Class<?> type = lookup.lookupClass();
        try {
            if (attempt == 1) type.getDeclaredMethod("read").invoke(null);
            else lookup.ensureInitialized(type);
            throw new AssertionError("unexpected success");
        } catch (LinkageError error) {
            if (attempt == 0 && !type.getName().equals(initialized)) {
                throw new AssertionError("initializer used another definition");
            }
            String message = error.getMessage();
            if (message != null) message = message.replace(type.getName(), "<hidden>");
            System.out.println(error.getClass().getName() + " " + message);
            System.out.println(error.getCause());
            return error.getCause();
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes;
        try (var in = Body.class.getResourceAsStream("HiddenInitializationProbe$Body.class")) {
            bytes = in.readAllBytes();
        }
        Lookup first = MethodHandles.lookup().defineHiddenClass(bytes, false);
        Lookup second = MethodHandles.lookup().defineHiddenClass(bytes, false, Lookup.ClassOption.STRONG);
        if (first.lookupClass().getName().equals(second.lookupClass().getName())) {
            throw new AssertionError("hidden classes must have distinct names");
        }
        for (Lookup lookup : new Lookup[]{first, second}) {
            Class<?> type = lookup.lookupClass();
            Class<?> array = java.lang.reflect.Array.newInstance(type, 1, 1).getClass();
            System.out.println(array.getName().equals("[[L" + type.getName() + ";"));
            System.out.println(array.getComponentType().getComponentType() == type);
        }
        check(first, 0);
        check(second, 0);
        Throwable saved = check(first, 1);
        Throwable other = check(second, 1);
        System.out.println(saved != other);
        System.out.println(saved == check(first, 2));
        System.out.println(other == check(second, 2));
        System.out.println(calls);
    }
}
