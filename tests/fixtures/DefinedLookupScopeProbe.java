import java.io.InputStream;
import java.lang.invoke.MethodHandles;

public final class DefinedLookupScopeProbe {
    public interface Contract {
        int CODE = 17;
        default int inherited() { return CODE; }
        default int added() { return CODE + 1; }
    }

    public static class Parent {
        public int count = 25;
        public int value() { return count; }
    }

    public static final class Body extends Parent implements Contract {
        public int extra = 19;
        public static Object create() { return new Body(); }
        public String value(int n) { return "v" + n; }
    }

    // The statically linked Parent does not implement Contract. Its hidden
    // subclass adds that interface and inherits a default method from it.
    private static void bounded(Parent instance) throws Exception {
        System.out.println(instance.getClass().getMethod("added").invoke(instance));
        System.out.println(instance.getClass().getField("CODE").getInt(null));
    }

    public static void main(String[] args) throws Exception {
        Class<?> type;
        try (InputStream in = DefinedLookupScopeProbe.class.getResourceAsStream("/lookup.bin")) {
            type = MethodHandles.lookup().defineHiddenClass(in.readAllBytes(), true).lookupClass();
        }
        Object instance = type.getMethod("create").invoke(null);
        System.out.println(type.getMethod("value").invoke(instance));
        System.out.println(type.getMethod("value", int.class).invoke(instance, 3));
        System.out.println(type.getMethod("inherited").invoke(instance));
        System.out.println(type.getField("count").getInt(instance));
        bounded((Parent) instance);
        System.out.println(type.getDeclaredField("extra").getInt(instance));
        System.out.println(type.getDeclaredMethod("value", int.class).invoke(instance, 4));
        try {
            type.getMethod("value", long.class);
            throw new AssertionError();
        } catch (NoSuchMethodException expected) {
            System.out.println("missing");
        }
    }
}
