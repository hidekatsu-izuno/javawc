import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodHandles.Lookup;

public class LookupPreviousProbe {
    public static void main(String[] args) throws Exception {
        Lookup original = MethodHandles.lookup();
        Lookup own = MethodHandles.privateLookupIn(LookupPreviousProbe.class, original);
        System.out.println((own.previousLookupClass() == null) + "|"
                + own.hasFullPrivilegeAccess() + "|" + own.lookupModes());
        Lookup cross = MethodHandles.privateLookupIn(String.class, original);
        System.out.println((cross.lookupClass() == String.class) + "|"
                + (cross.previousLookupClass() == LookupPreviousProbe.class) + "|"
                + cross.hasFullPrivilegeAccess() + "|" + cross.lookupModes() + "|" + cross);
        try {
            MethodHandles.privateLookupIn(String.class, cross);
        } catch (IllegalAccessException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
