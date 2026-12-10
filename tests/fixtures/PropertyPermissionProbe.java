import java.security.BasicPermission;
import java.security.Permission;
import java.security.PermissionCollection;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Enumeration;
import java.util.List;
import java.util.PropertyPermission;

public final class PropertyPermissionProbe {
    private interface Step {
        Object run();
    }

    private static String visible(String value) {
        if (value == null) {
            return "null";
        }
        return value.replace("\0", "<NUL>").replace("\n", "<LF>")
                .replace("\r", "<CR>").replace("\t", "<TAB>").replace("\f", "<FF>")
                .replace("\u000B", "<VT>").replace("\u00a0", "<NBSP>");
    }

    private static void show(String label, Step action) {
        try {
            System.out.println(label + "=" + action.run());
        } catch (RuntimeException failure) {
            System.out.println(label + "=" + failure.getClass().getSimpleName()
                    + "|" + visible(failure.getMessage()));
        }
    }

    private static PropertyPermission property(String name, String actions) {
        return new PropertyPermission(name, actions);
    }

    public static void main(String[] args) throws InterruptedException {
        String[] actions = {
                "read", "WRITE", " \r\t\f\nwrite, rEaD ", "write,write,read",
                null, "", " ", ",", ", read ", " ,read", ",,read",
                "read,", "read,   ", "read,,write", "read, ,write", "read write",
                "read\0", "read\u000B", "read, \u00a0write", "xread", "readwrite",
        };
        for (int index = 0; index < actions.length; index++) {
            String action = actions[index];
            show("action-" + index, () -> property("test", action).getActions());
        }
        show("null-name", () -> property(null, "invalid"));
        show("empty-name", () -> property("", "invalid"));
        PropertyPermission wildcard = property("app.*", "write,read");
        show("type", () -> wildcard instanceof BasicPermission);
        show("name", wildcard::getName);
        show("text", wildcard::toString);
        show("matches", () -> wildcard.implies(property("app.child", "read"))
                + ":" + wildcard.implies(property("app.child.*", "write"))
                + ":" + wildcard.implies(property("app.", "read"))
                + ":" + wildcard.implies(property("app", "read"))
                + ":" + wildcard.implies(property("apple.child", "read")));
        show("mask", () -> property("app.*", "read").implies(property("app.child", "write"))
                + ":" + wildcard.implies(property("app.child", "read,write"))
                + ":" + wildcard.implies(new RuntimePermission("app.child"))
                + ":" + wildcard.implies(null));
        show("literal", () -> property("app.*.key", "read").implies(property("app.other.key", "read"))
                + ":" + property("app.*.key", "read").implies(property("app.*.key", "read"))
                + ":" + property("exitVM", "read").implies(property("exitVM.1", "read")));
        show("equals", () -> wildcard.equals(property("app.*", "READ,WRITE"))
                + ":" + wildcard.equals(property("app.*", "read"))
                + ":" + wildcard.equals(property("app.child", "read,write"))
                + ":" + (wildcard.hashCode() == "app.*".hashCode()));

        PermissionCollection grants = wildcard.newPermissionCollection();
        show("collection", () -> grants.getClass().getName() + ":" + grants.isReadOnly()
                + ":" + grants.implies(property("app.child", "read")));
        grants.add(property("*", "read"));
        grants.add(property("app.*", "write"));
        grants.add(property("single", "read"));
        grants.add(property("single", "write"));
        show("union", () -> grants.implies(property("app.child", "read,write"))
                + ":" + grants.implies(property("app.*", "read,write"))
                + ":" + grants.implies(property("app", "write"))
                + ":" + grants.implies(property("other.child", "read"))
                + ":" + grants.implies(property("single", "read,write"))
                + ":" + grants.implies(property("single.*", "read,write")));
        show("elements", () -> {
            List<String> values = new ArrayList<>();
            Enumeration<Permission> elements = grants.elements();
            while (elements.hasMoreElements()) {
                Permission element = elements.nextElement();
                values.add(element.getName() + ":" + element.getActions());
            }
            Collections.sort(values);
            return values;
        });
        show("wrong-type", () -> { grants.add(new RuntimePermission("other")); return "unexpected"; });
        show("null-add", () -> { grants.add(null); return "unexpected"; });
        grants.setReadOnly();
        show("read-only", () -> { grants.add(property("late", "read")); return "unexpected"; });
        show("type-after-read-only", () -> { grants.add(null); return "unexpected"; });

        PermissionCollection replacements = wildcard.newPermissionCollection();
        PropertyPermission superset = property("replacement", "read,write");
        replacements.add(property("replacement", "read"));
        replacements.add(superset);
        replacements.add(property("replacement", "read"));
        show("replacement-identity", () -> replacements.elements().nextElement() == superset);

        PermissionCollection shared = wildcard.newPermissionCollection();
        Thread reader = new Thread(() -> {
            for (int i = 0; i < 20; i++) {
                shared.add(property("test." + i, "read"));
                Thread.yield();
            }
        });
        Thread writer = new Thread(() -> {
            for (int i = 0; i < 20; i++) {
                shared.add(property("test." + i, "write"));
                Thread.yield();
            }
        });
        reader.start();
        writer.start();
        reader.join();
        writer.join();
        int matched = 0;
        for (int i = 0; i < 20; i++) {
            if (shared.implies(property("test." + i, "read,write"))) {
                matched++;
            }
        }
        System.out.println("concurrent=" + matched);
    }
}
