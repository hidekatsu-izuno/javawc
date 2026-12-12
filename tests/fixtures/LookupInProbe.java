import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodHandles.Lookup;

public class LookupInProbe {
    static class Nested {
        static { System.out.println("unexpected initialization"); }
    }
    public static class Visible {}

    static void show(Lookup base, Class<?> target) {
        try {
            Lookup scoped = base.in(target);
            System.out.println(scoped + " " + scoped.lookupModes() + " "
                    + (base == scoped) + " " + (scoped.lookupClass() == target));
        } catch (IllegalArgumentException invalid) {
            System.out.println(invalid.getMessage());
        } catch (NullPointerException missing) {
            System.out.println("null");
        }
    }
    public static void main(String[] args) {
        Lookup local = MethodHandles.lookup();
        for (Lookup base : new Lookup[] {local, MethodHandles.publicLookup(), local.in(String.class)}) {
            for (Class<?> target : new Class<?>[] { LookupInProbe.class, Nested.class, Visible.class,
                    Neighbor.class, Object.class, String.class, java.util.List.class, java.sql.Driver.class,
                    Lookup.class, int.class, String[].class, null }) {
                show(base, target);
            }
        }
    }
}
class Neighbor {}
