import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodHandles.Lookup;
import java.lang.reflect.Method;

public final class LookupFactoryProbe {
    private static final class Inner {
        static Lookup direct() {
            return MethodHandles.lookup();
        }

        static Lookup reflected() throws Exception {
            return (Lookup) MethodHandles.class.getMethod("lookup").invoke(null);
        }
    }

    public static void main(String[] args) throws Exception {
        Lookup local = MethodHandles.lookup();
        Lookup publicLookup = MethodHandles.publicLookup();
        System.out.println(local.lookupClass().getName() + " " + local.lookupModes() + " " + local);
        System.out.println(publicLookup.lookupClass().getName() + " " + publicLookup.lookupModes()
                + " " + publicLookup + " " + (publicLookup == MethodHandles.publicLookup()));
        System.out.println(Inner.direct().lookupClass() == Inner.class);
        System.out.println(Inner.reflected().lookupClass() == Inner.class);
        System.out.println(MethodHandles.class.getMethod("publicLookup").invoke(null) == publicLookup);

        for (String query : new String[] {"hasPrivateAccess", "previousLookupClass", "hasFullPrivilegeAccess"}) {
            try {
                Method accessor = Lookup.class.getMethod(query);
                System.out.println(query + " " + accessor.invoke(local) + " " + accessor.invoke(publicLookup));
            } catch (NoSuchMethodException unavailable) {
                System.out.println(query + " unavailable");
            }
        }
    }
}
