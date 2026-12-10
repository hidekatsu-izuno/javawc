import java.security.BasicPermission;
import java.security.Guard;
import java.security.Permission;
import java.security.PermissionCollection;
import java.util.Collections;

public final class RuntimePermissionProbe {
    private static final class Custom extends BasicPermission {
        Custom(String name) {
            super(name, "ignored");
        }
    }

    private static final class ActionPermission extends Permission {
        ActionPermission() {
            super(null);
        }

        @Override
        public boolean implies(Permission permission) {
            return permission == this;
        }

        @Override
        public boolean equals(Object other) {
            return other == this;
        }

        @Override
        public int hashCode() {
            return 31;
        }

        @Override
        public String getActions() {
            return "run";
        }
    }

    private static void invalid(String name) {
        try {
            new RuntimePermission(name);
            throw new AssertionError("expected invalid name");
        } catch (IllegalArgumentException | NullPointerException expected) {
            System.out.println("invalid " + expected.getClass().getSimpleName() + " " + expected.getMessage());
        }
    }

    public static void main(String[] args) {
        RuntimePermission group = new RuntimePermission("javawc.*", "ignored");
        RuntimePermission leaf = new RuntimePermission("javawc.compile");
        System.out.println("group " + group + " " + group.getName() + " " + group.getActions()
                + " " + (group.getClass().getSuperclass() == BasicPermission.class));
        System.out.println("implies " + group.implies(leaf) + " " + leaf.implies(group)
                + " " + group.implies(new RuntimePermission("javawc."))
                + " " + group.implies(new Custom("javawc.compile")) + " " + group.implies(null));
        System.out.println("literal " + new RuntimePermission("javawc**").implies(leaf)
                + " " + group.implies(new RuntimePermission("javawc.tools.*"))
                + " " + new RuntimePermission("*").implies(leaf));
        RuntimePermission exit = new RuntimePermission("exitVM");
        System.out.println("exit " + exit.implies(new RuntimePermission("exitVM.9"))
                + " " + exit.implies(new RuntimePermission("exitVM.*"))
                + " " + exit.equals(new RuntimePermission("exitVM.*"))
                + " " + exit.hashCode() + " " + exit.getName());
        invalid(null);
        invalid("");

        ActionPermission action = new ActionPermission();
        Guard guard = action;
        try {
            guard.checkGuard(null);
            System.out.println("guard returned");
        } catch (SecurityException expected) {
            System.out.println("guard " + expected.getMessage());
        }
        System.out.println("base " + action + " " + action.getName()
                + " " + (action.newPermissionCollection() == null));

        PermissionCollection collection = group.newPermissionCollection();
        collection.add(group);
        collection.add(exit);
        collection.add(new RuntimePermission("exitVM.*"));
        System.out.println("collection " + collection.implies(leaf)
                + " " + collection.implies(new RuntimePermission("exitVM.9"))
                + " " + collection.implies(new Custom("javawc.compile"))
                + " " + Collections.list(collection.elements()).size());
        try {
            collection.add(new Custom("javawc.compile"));
            throw new AssertionError("accepted wrong permission type");
        } catch (IllegalArgumentException expected) {
            System.out.println("wrong " + expected.getMessage());
        }
        collection.add(new RuntimePermission("*"));
        collection.setReadOnly();
        System.out.println("readonly " + collection.isReadOnly()
                + " " + collection.implies(new RuntimePermission("anything"))
                + " " + collection.implies(null));
        try {
            collection.add(leaf);
            throw new AssertionError("accepted read-only mutation");
        } catch (SecurityException expected) {
            System.out.println("readonly add " + expected.getMessage());
        }
    }
}
