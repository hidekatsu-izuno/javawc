import java.security.*;
import java.util.*;

@SuppressWarnings({"removal", "deprecation"})
public class SecurityViewsProbe {
    static final class User implements Principal {
        private final String name;
        User(String name) { this.name = name; }
        public String getName() { return name; }
    }
    static final class Grants extends PermissionCollection {
        private final List<Permission> items = new ArrayList<>();
        public void add(Permission p) { items.add(p); }
        public Enumeration<Permission> elements() { return Collections.enumeration(items); }
        public boolean implies(Permission p) { return items.contains(p); }
        public int hashCode() { return 42; }
    }
    public static void main(String[] args) throws Exception {
        Permission p = new RuntimePermission("test");
        var denied = AccessControlException.class.getConstructor(String.class, Permission.class)
                .newInstance("denied", p);
        if (denied.getPermission() != p || !"denied".equals(denied.getMessage())) throw new AssertionError();
        var failed = PrivilegedActionException.class.getConstructor(Exception.class).newInstance(denied);
        if (failed.getException() != denied || failed.getCause() != denied) throw new AssertionError();
        var source = new CodeSource(null, (CodeSigner[]) null);
        System.out.println(source);
        System.out.println(new ProtectionDomain(source, null));
        var grants = new Grants();
        grants.add(p);
        grants.add(new SecurityPermission("test2"));
        System.out.println(grants.elementsAsStream().count());
        System.out.println(grants.elementsAsStream().findFirst().get().getName());
        grants.setReadOnly();
        System.out.println(grants.elementsAsStream().isParallel());
        System.out.println(grants);
        System.out.println(new ProtectionDomain(source, grants, null,
                new Principal[] {new User("first"), new User("second")}));
    }
}
