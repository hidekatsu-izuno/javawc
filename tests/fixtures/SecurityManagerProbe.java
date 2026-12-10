import java.security.AccessControlContext;
import java.security.Permission;
import java.security.PermissionCollection;
import java.security.ProtectionDomain;

public final class SecurityManagerProbe {
    private static final class Observer extends SecurityManager {
        String last;

        @Override
        public void checkPermission(Permission permission) {
            last = permission.getName();
        }
    }

    private interface Check {
        void run();
    }

    private static void check(String label, Check operation) {
        try {
            operation.run();
            System.out.println(label + " allowed");
        } catch (UnsupportedOperationException | SecurityException | NullPointerException expected) {
            System.out.println(label + " " + expected.getClass().getSimpleName()
                    + " " + expected.getMessage());
        }
    }

    public static void main(String[] args) {
        SecurityManager direct = new SecurityManager();
        System.out.println("default " + (System.getSecurityManager() == null)
                + " " + (direct.getSecurityContext() instanceof AccessControlContext)
                + " " + (direct.getThreadGroup() == Thread.currentThread().getThreadGroup()));

        RuntimePermission permission = new RuntimePermission("javawc.manager.explicit");
        PermissionCollection collection = permission.newPermissionCollection();
        collection.add(permission);
        ProtectionDomain domain = new ProtectionDomain(null, collection);
        AccessControlContext context = new AccessControlContext(new ProtectionDomain[] {domain});
        check("explicit", () -> direct.checkPermission(permission, context));
        check("wrong context", () -> direct.checkPermission(permission, new Object()));
        check("thread", () -> direct.checkAccess(Thread.currentThread()));
        check("null thread", () -> direct.checkAccess((Thread) null));
        check("group", () -> direct.checkAccess(Thread.currentThread().getThreadGroup()));
        check("null group", () -> direct.checkAccess((ThreadGroup) null));

        Observer observer = new Observer();
        check("class loader", observer::checkCreateClassLoader);
        System.out.println("name " + observer.last);
        check("exit", () -> observer.checkExit(41));
        System.out.println("name " + observer.last);
        check("factory", observer::checkSetFactory);
        System.out.println("name " + observer.last);
        check("unset", () -> System.setSecurityManager(null));
        System.out.println("still default " + (System.getSecurityManager() == null));
        if (args.length != 0) {
            check("install", () -> System.setSecurityManager(direct));
        }
    }
}
