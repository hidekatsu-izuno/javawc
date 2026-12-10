import java.io.File;
import java.io.FilePermission;
import java.security.Permission;
import java.security.PermissionCollection;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Enumeration;
import java.util.List;

public final class FilePermissionProbe {
    private static void compare(String label, String grant, String query) {
        FilePermission left = new FilePermission(grant, "read");
        FilePermission right = new FilePermission(query, "read");
        System.out.println(label + "=" + left.implies(right) + ":"
                + left.equals(right) + ":" + left.hashCode());
    }

    private static void construct(String label, String name, String actions) {
        try {
            FilePermission accepted = new FilePermission(name, actions);
            System.out.println(label + "=" + accepted.getActions() + ":" + accepted.getName());
        } catch (RuntimeException failure) {
            System.out.println(label + "=" + failure.getClass().getSimpleName()
                    + ":" + failure.getMessage());
        }
    }

    public static void main(String[] args) {
        String cwd = new File("").getAbsolutePath();
        compare("current", "*", "hello");
        compare("parent", "*", "../hello");
        compare("recursive-current", "-", "hello/sub");
        compare("recursive-parent", "-", "../hello");
        compare("relative-rooted", "/-", "hello");
        compare("absolute-rooted", "/-", "/hello");
        compare("sibling-leaf", "d/*", "d/a");
        compare("sibling-recursive", "d/*", "d/-");
        compare("recursive-directory", "d/-", "d");
        compare("recursive-sibling", "d/-", "d/*");
        compare("recursive-equal", "d/-", "d/-");
        compare("recursive-child", "d/-", "d/sub/*");
        compare("recursive-normalized", "d/-", "d/../d/a");
        compare("empty-path", "", ".");
        compare("empty-wildcard", "", "*");
        compare("wildcard-relative", "../-", "next");
        compare("literal-star", "foo*", "foo-");
        compare("lexical-star", "d/*/..", "d");
        compare("invalid", "nul\0", "nul\0");
        compare("all-invalid", "<<ALL FILES>>", "nul\0");
        compare("slash-normalized", "d//-", "d/a");
        compare("symbolic-name", "link", "actual");
        compare("symbolic-directory", "link/-", "actual/item");
        compare("canonical-alias", "d/a", cwd + "/d/a");
        compare("unicode", "é/ok", "é/ok");
        FilePermission invalid = new FilePermission("bad\0name", "read");
        System.out.println("invalid-identity=" + invalid.implies(invalid) + ":" + invalid.equals(invalid));

        construct("actions", "test", "readlink, delete, EXECUTE, ReAd, write");
        construct("null-actions", "test", null);
        construct("empty-actions", "test", "");
        construct("leading-comma", "test", ",read");
        construct("trailing-comma", "test", "read,");
        construct("unknown-action", "test", "readlinkread");
        construct("name-after-action", null, "bad");
        construct("null-name", null, "read");
        FilePermission read = new FilePermission("single", "read");
        System.out.println("text=" + read + ":" + read.implies(new RuntimePermission("single"))
                + ":" + read.implies(null));
        PermissionCollection grants = read.newPermissionCollection();
        grants.add(read);
        grants.add(new FilePermission("single", "write"));
        grants.add(new FilePermission("d/-", "read"));
        grants.add(new FilePermission("d/a", "write"));
        List<String> entries = new ArrayList<>();
        Enumeration<Permission> permissions = grants.elements();
        while (permissions.hasMoreElements()) {
            Permission permission = permissions.nextElement();
            entries.add(permission.getName() + ":" + permission.getActions());
        }
        Collections.sort(entries);
        System.out.println("entries=" + entries);
        System.out.println("accumulate=" + grants.implies(new FilePermission("single", "read,write"))
                + ":" + grants.implies(new FilePermission("d/a", "read,write"))
                + ":" + grants.implies(new FilePermission("d/other", "read,write")));
        grants.setReadOnly();
        try {
            grants.add(read);
        } catch (SecurityException failure) {
            System.out.println("read-only=" + failure.getMessage());
        }
        try {
            grants.add(new RuntimePermission("single"));
        } catch (IllegalArgumentException failure) {
            System.out.println("wrong-type=" + failure.getMessage());
        }
    }
}
