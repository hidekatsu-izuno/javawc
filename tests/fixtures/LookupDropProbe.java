import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodHandles.Lookup;
import java.lang.invoke.MethodType;

public class LookupDropProbe {
    static class Sibling {
        private static int secret() { return 77; }
    }
    private static int secret() { return 42; }
    static int local() { return 23; }
    public static int visible() { return 11; }

    static void check(Lookup base, int mode) throws Throwable {
        System.out.println(mode);
        Lookup lookup;
        try {
            lookup = base.dropLookupMode(mode);
        } catch (IllegalArgumentException invalid) {
            System.out.println(invalid.getMessage());
            return;
        }
        System.out.println(lookup + " " + lookup.lookupModes() + " " + lookup.hasPrivateAccess()
                + " " + (lookup == base) + " " + (lookup.dropLookupMode(mode) == lookup));
        try {
            System.out.println(lookup.accessClass(String.class));
        } catch (IllegalAccessException denied) {
            System.out.println("no class access");
        }
        Lookup sibling = lookup.in(Sibling.class);
        System.out.println(sibling + " " + sibling.lookupModes());
        try {
            System.out.println((int) sibling.findStatic(Sibling.class, "secret",
                    MethodType.methodType(int.class)).invokeExact());
        } catch (IllegalAccessException denied) {
            System.out.println("no sibling access");
        }
        Lookup remote = lookup.in(String.class);
        System.out.println(remote + " " + remote.lookupModes());
        Lookup returned = remote.in(LookupDropProbe.class);
        System.out.println(returned + " " + returned.lookupModes());
        for (String name : new String[] {"secret", "local", "visible"}) {
            try {
                System.out.println((int) lookup.findStatic(LookupDropProbe.class, name,
                        MethodType.methodType(int.class)).invokeExact());
            } catch (IllegalAccessException denied) {
                System.out.println("denied");
            }
        }
    }
    public static void main(String[] args) throws Throwable {
        for (Lookup lookup : new Lookup[] {MethodHandles.lookup(), MethodHandles.publicLookup()}) {
            for (int mode : new int[] {1, 2, 4, 8, 16, 32, 64, 0, 3, -1, 128}) {
                check(lookup, mode);
            }
        }
    }
}
