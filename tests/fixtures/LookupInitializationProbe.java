import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodHandles.Lookup;

public class LookupInitializationProbe {
    static int initialized;
    static int mark(String name) {
        System.out.println(name);
        return ++initialized;
    }
    interface Parent {
        int id = mark("parent");
        default int id() { return id; }
    }
    interface Passive {
        int id = mark("passive");
    }
    static class Base {
        static int id = mark("base");
    }
    static class Child extends Base implements Parent, Passive {
        static int id = mark("child");
    }
    static class Broken {
        static int value = fail();
        static int fail() { throw new IllegalStateException("failed"); }
    }

    public static void main(String[] args) throws Exception {
        Lookup lookup = MethodHandles.lookup();
        Class<?> child = lookup.findClass("LookupInitializationProbe$Child");
        System.out.println(initialized);
        try {
            MethodHandles.publicLookup().ensureInitialized(child);
        } catch (IllegalAccessException denied) {
            System.out.println(denied.getMessage());
        }
        System.out.println(initialized);
        System.out.println(lookup.ensureInitialized(child) == Child.class);
        System.out.println(lookup.ensureInitialized(Child.class) == child);
        System.out.println(initialized);
        lookup.ensureInitialized(Passive.class);
        for (Class<?> target : new Class<?>[] { int.class, void.class, String[][].class, null }) {
            try {
                System.out.println(lookup.ensureInitialized(target));
            } catch (IllegalArgumentException invalid) {
                System.out.println(invalid.getMessage());
            } catch (NullPointerException missing) {
                System.out.println("null");
            }
        }
        for (int i = 0; i < 2; i++) {
            try {
                lookup.ensureInitialized(Broken.class);
            } catch (LinkageError failure) {
                System.out.println(failure);
                System.out.println(failure.getCause());
            }
        }
    }
}
