import java.lang.invoke.MethodHandles;

// The test replaces this stub with classfiles containing invokedynamic sites.
class ConcatSites {
    static String empty() { throw new AssertionError(); }
    static String nullRecipe() { throw new AssertionError(); }
    static String computed(Object obj, long n) { throw new AssertionError(); }
    static String invalid(Object obj) { throw new AssertionError(); }
    static String invalidComputed() { throw new AssertionError(); }
    static String metadata(long n) { throw new AssertionError(); }
    static String first(Object obj) { throw new AssertionError(); }
    static String second(Object obj) { throw new AssertionError(); }
    static String primitives() { throw new AssertionError(); }
    static String missing(Object obj) { throw new AssertionError(); }
    static String failure(Object obj) { throw new AssertionError(); }
}

public class ConcatConstantProbe {
    static int links;
    static int renders;
    static int calls;

    public static final class Marker {
        static { System.out.println("marker initialized"); }
    }

    static class Token {
        final String name;
        Token(String name) { this.name = name; }
        public String toString() {
            System.out.println("render " + name + " " + ++renders);
            if ("broken".equals(name)) throw new IllegalStateException("render");
            return name + renders;
        }
    }

    public static Object resolve(MethodHandles.Lookup lookup, String name, Class<?> type) {
        System.out.println("resolve " + name + " " + ++links);
        if ("empty".equals(name)) return "";
        if ("pattern".equals(name)) return "🌸\2{\1}=\1\2!";
        if ("badPattern".equals(name)) return "\2";
        if (type == int.class) return -42;
        if (type == char.class) return 'あ';
        return new Token(name);
    }

    public String toString() { return "arg" + ++calls; }

    public static void main(String[] args) {
        System.out.println(ConcatSites.metadata(42L));
        System.out.println(ConcatSites.metadata(-23L));
        Object obj = new ConcatConstantProbe();
        System.out.println(ConcatSites.first(obj));
        System.out.println(ConcatSites.first(obj));
        System.out.println(ConcatSites.second(null));
        for (int i = 0; i < 2; i++) {
            try {
                System.out.println(ConcatSites.failure(obj));
            } catch (BootstrapMethodError expected) {
                System.out.println("bootstrap failure");
            }
        }
        System.out.println(ConcatSites.primitives());
        System.out.println(ConcatSites.primitives());
        try {
            System.out.println(ConcatSites.missing(obj));
        } catch (BootstrapMethodError expected) {
            System.out.println(expected.getCause().getClass().getName());
        }
        System.out.println(ConcatSites.computed(obj, 100));
        System.out.println(ConcatSites.computed(null, Long.MIN_VALUE));
        for (int i = 0; i < 2; i++) {
            try {
                System.out.println(ConcatSites.invalid(obj));
            } catch (BootstrapMethodError e) {
                if (i == 0) System.out.println(e.getCause().getClass().getName());
            }
            try {
                System.out.println(ConcatSites.invalidComputed());
            } catch (BootstrapMethodError e) {
                if (i == 0) System.out.println(e.getCause().getClass().getName());
            }
        }
        System.out.println(ConcatSites.empty().length());
        try {
            System.out.println(ConcatSites.nullRecipe());
        } catch (BootstrapMethodError e) {
            System.out.println(e.getCause().getClass().getName());
        }
        System.out.println(links + "/" + renders + "/" + calls);
    }
}
