import java.security.CodeSource;
import java.security.Permission;
import java.security.PermissionCollection;
import java.security.Policy;
import java.security.ProtectionDomain;

public final class SecurityPolicyProbe {
    @SuppressWarnings("removal")
    public static void main(String[] args) {
        Permission requested = new RuntimePermission("javawc.example");
        Policy original = Policy.getPolicy();
        System.out.println(original == Policy.getPolicy());
        Policy supplied = new Policy() {
            @Override public boolean implies(ProtectionDomain domain, Permission permission) {
                return permission == requested;
            }
        };
        boolean modern = false;
        try {
            Policy.setPolicy(supplied);
            System.out.println((Policy.getPolicy() == supplied) + ":" + Policy.getPolicy().implies(null, requested));
        } catch (UnsupportedOperationException expected) {
            modern = true;
            System.out.println(expected.getMessage());
            System.out.println(Policy.getPolicy() == original);
        } finally {
            if (!modern) {
                Policy.setPolicy(original);
            }
        }
        Policy base = new Policy() {};
        PermissionCollection empty = base.getPermissions((CodeSource) null);
        System.out.println((empty == Policy.UNSUPPORTED_EMPTY_COLLECTION) + ":" + empty.isReadOnly() + ":" +
                           empty.elements().hasMoreElements() + ":" + empty.implies(requested));
        System.out.println(base.getProvider() + ":" + base.getType() + ":" + base.getParameters());
        try {
            empty.add(requested);
        } catch (SecurityException expected) {
            System.out.println(expected.getMessage());
        }
        if (modern) {
            System.out.println((original.getPermissions((ProtectionDomain) null) == empty) + ":" +
                               original.implies(null, requested));
        }
    }
}
