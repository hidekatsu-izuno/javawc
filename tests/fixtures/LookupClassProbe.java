import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodHandles.Lookup;

public class LookupClassProbe {
    static int initialized;
    static class Hidden {
        static { initialized++; }
    }
    public static class Visible {
        static { initialized++; }
    }

    public static void main(String[] args) throws Exception {
        Lookup lookup = MethodHandles.lookup();
        Lookup external = MethodHandles.publicLookup();
        System.out.println(lookup.findClass("LookupClassProbe$Hidden") == Hidden.class);
        System.out.println(lookup.findClass("[[LLookupClassProbe$Hidden;") == Hidden[][].class);
        System.out.println(lookup.accessClass(Hidden.class) == Hidden.class);
        System.out.println(external.accessClass(Visible.class) == Visible.class);
        System.out.println(external.accessClass(int.class) == int.class);
        System.out.println(external.accessClass(int[][].class) == int[][].class);
        System.out.println(external.findClass("java.lang.String") == String.class);
        for (Class<?> target : new Class<?>[] { Hidden.class, Hidden[][].class, null }) {
            try {
                System.out.println(external.accessClass(target));
            } catch (IllegalAccessException denied) {
                System.out.println(denied.getMessage());
            } catch (NullPointerException missing) {
                System.out.println("null");
            }
        }
        for (String name : new String[] { "LookupClassProbe$Visible", "missing.Missing" }) {
            try {
                System.out.println(external.findClass(name));
            } catch (ClassNotFoundException missing) {
                System.out.println("missing");
            }
        }
        System.out.println(initialized);
    }
}
