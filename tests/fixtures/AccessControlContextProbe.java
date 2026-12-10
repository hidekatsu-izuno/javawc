import java.security.AccessControlContext;
import java.security.AccessControlException;
import java.security.AccessController;
import java.security.DomainCombiner;
import java.security.Permission;
import java.security.PermissionCollection;
import java.security.Principal;
import java.security.ProtectionDomain;

public final class AccessControlContextProbe {
    private static final class Combiner implements DomainCombiner {
        @Override
        public ProtectionDomain[] combine(ProtectionDomain[] current, ProtectionDomain[] assigned) {
            throw new AssertionError("constructing an access-control context must not run the combiner");
        }
    }

    private static void check(String label, AccessControlContext context, Permission permission) {
        try {
            context.checkPermission(permission);
            System.out.println(label + " allowed");
        } catch (AccessControlException expected) {
            System.out.println(label + " " + expected.getMessage() + " "
                    + (expected.getPermission() == permission) + " " + (expected.getPermission() == null));
        }
    }

    public static void main(String[] args) {
        RuntimePermission granted = new RuntimePermission("javawc.context.granted");
        RuntimePermission denied = new RuntimePermission("javawc.context.denied");
        PermissionCollection permissions = granted.newPermissionCollection();
        permissions.add(granted);
        ProtectionDomain allow = new ProtectionDomain(null, permissions);
        ProtectionDomain refuse = new ProtectionDomain(null, null);
        System.out.println("domain " + (allow.getPermissions() == permissions)
                + " " + permissions.isReadOnly() + " " + allow.implies(granted)
                + " " + allow.implies(denied) + " " + refuse.implies(granted));

        Principal principal = new Principal() {
            @Override
            public String getName() {
                return "archive";
            }
        };
        Principal[] originalPrincipals = {principal};
        ProtectionDomain full = new ProtectionDomain(null, null,
                AccessControlContextProbe.class.getClassLoader(), originalPrincipals);
        originalPrincipals[0] = null;
        Principal[] principals = full.getPrincipals();
        principals[0] = null;
        System.out.println("principals " + full.getPrincipals()[0].getName()
                + " " + (full.getClassLoader() == AccessControlContextProbe.class.getClassLoader())
                + " " + allow.getPrincipals().length);

        ProtectionDomain[] input = {null, allow, allow};
        AccessControlContext single = new AccessControlContext(input);
        input[1] = refuse;
        AccessControlContext same = new AccessControlContext(new ProtectionDomain[] {allow});
        AccessControlContext mixed = new AccessControlContext(new ProtectionDomain[] {refuse, allow});
        AccessControlContext reverse = new AccessControlContext(new ProtectionDomain[] {allow, refuse});
        AccessControlContext empty = new AccessControlContext(new ProtectionDomain[] {});
        AccessControlContext nullOnly = new AccessControlContext(new ProtectionDomain[] {null});
        System.out.println("sets " + single.equals(same) + " " + mixed.equals(reverse)
                + " " + single.equals(mixed) + " " + empty.equals(nullOnly)
                + " " + (mixed.hashCode() == (allow.hashCode() ^ refuse.hashCode())));
        DomainCombiner combiner = new Combiner();
        AccessControlContext combined = new AccessControlContext(single, combiner);
        System.out.println("combine " + (combined.getDomainCombiner() == combiner) + " "
                + combined.equals(new AccessControlContext(single, combiner)) + " "
                + combined.equals(single) + " " + (single.getDomainCombiner() == null));

        check("explicit grant", single, granted);
        check("explicit deny", single, denied);
        check("intersection", mixed, granted);
        check("empty", empty, denied);
        AccessControlContext current = AccessController.getContext();
        AccessControlContext next = AccessController.getContext();
        System.out.println("capture " + (current == next) + " " + current.equals(next)
                + " " + current.equals(empty));
        if (args.length != 0) {
            try {
                AccessController.checkPermission(denied);
                throw new AssertionError("unknown permission granted");
            } catch (AccessControlException expected) {
                System.out.println("controller " + expected.getMessage() + " "
                        + (expected.getPermission() == denied));
            }
        }
    }
}
