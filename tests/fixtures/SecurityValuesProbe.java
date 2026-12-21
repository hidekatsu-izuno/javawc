import java.net.URI;
import java.security.*;
import java.security.cert.Certificate;

@SuppressWarnings("removal")
public class SecurityValuesProbe {
    static final class Gate implements Guard {
        int calls;
        public void checkGuard(Object value) {
            if (!"payload".equals(value) || ++calls > 1) throw new SecurityException("blocked");
        }
    }
    public static void main(String[] args) {
        SecurityPermission broad = new SecurityPermission("provider.*", "ignored");
        System.out.println(broad.implies(new SecurityPermission("provider.name")) + ":" +
                broad.implies(new RuntimePermission("provider.name")) + ":" + broad.getActions());
        Gate gate = new Gate();
        GuardedObject guarded = new GuardedObject("payload", gate);
        System.out.println(guarded.getObject() + ":" + new GuardedObject(null, null).getObject());
        try {
            guarded.getObject();
            throw new AssertionError();
        } catch (SecurityException expected) {
            System.out.println(expected.getMessage() + ":" + gate.calls);
        }
        URI uri = URI.create("file:/etc/jaas.conf");
        URIParameter config = new URIParameter(uri);
        System.out.println((config.getURI() == uri) + ":" + (config instanceof Policy.Parameters)
                + ":" + (config instanceof javax.security.auth.login.Configuration.Parameters));
        try {
            new URIParameter(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println(expected.getMessage());
        }
        Certificate[] empty = new Certificate[0];
        UnresolvedPermission u = new UnresolvedPermission("example.Type", "x", null, empty);
        UnresolvedPermission same = new UnresolvedPermission("example.Type", "x", null, empty);
        UnresolvedPermission other = new UnresolvedPermission("example.Type", "x", null, null);
        System.out.println(u + ":" + u.hashCode() + ":" + u.equals(same) + ":" + u.equals(other));
        System.out.println(u.getName() + ":" + u.getUnresolvedType() + ":" + u.getUnresolvedName()
                + ":" + u.getUnresolvedActions() + ":" + u.getActions());
        System.out.println((u.getUnresolvedCerts() != empty) + ":" + u.implies(same));
        PermissionCollection values = u.newPermissionCollection();
        values.add(u);
        System.out.println((values.elements().nextElement() == u) + ":" + values.implies(u));
        try {
            values.add(broad);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("rejected");
        }
    }
}
