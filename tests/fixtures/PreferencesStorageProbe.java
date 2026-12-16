import java.util.Arrays;
import java.util.prefs.Preferences;
import java.util.prefs.BackingStoreException;

public class PreferencesStorageProbe {
    static final String NODE = "shared/日本._😀/leaf";
    static void visit(Preferences root, String op) throws Exception {
        System.out.println(root.isUserNode() + " " + root.nodeExists(NODE));
        System.out.println(Arrays.toString(root.childrenNames()));
        if ("removed".equals(op)) return;
        Preferences p = root.node(NODE);
        if ("write".equals(op)) {
            p.put("k<&", root.isUserNode() ? "a\n\t😀&" : "system");
            p.put("old", "remove");
            p.putInt("n", 12);
            root.flush();
            p.put("shutdown", "saved");
            return;
        }
        System.out.println(Arrays.toString(root.node("shared").childrenNames()));
        System.out.println(Arrays.toString(p.keys()));
        System.out.println(p.get("k<&", "-") + "/" + p.getInt("n", -1) + "/" + p.get("shutdown", "-"));
        if ("update".equals(op)) {
            p.remove("old");
            p.putInt("n", 13);
            root.sync();
        }
        if ("delete".equals(op)) {
            root.node("shared").removeNode();
            p.flush();
            root.flush();
        }
    }

    public static void main(String[] args) throws Exception {
        if ("defaults".equals(args[1])) {
            Preferences.userRoot().put("user", "default");
            Preferences.systemRoot().put("system", "default");
            return;
        }
        if ("home".equals(args[1])) {
            System.setProperty("user.home", args[0]);
            Preferences.userRoot().put("home", "value");
            Preferences.userRoot().flush();
            return;
        }
        System.setProperty("java.util.prefs.userRoot", args[0]);
        if ("denied".equals(args[1])) {
            Preferences p = Preferences.userRoot();
            p.put("pending", "retained");
            try {
                p.flush();
                throw new AssertionError("unexpected write");
            } catch (BackingStoreException expected) {
                System.out.println(p.get("pending", "lost"));
            }
            return;
        }
        System.setProperty("java.util.prefs.systemRoot", args[0]);
        if ("periodic".equals(args[1])) {
            System.setProperty("java.util.prefs.syncInterval", "0");
            Preferences user = Preferences.userRoot().node("timer");
            Preferences system = Preferences.systemRoot().node("timer");
            user.put("local", "first");
            system.put("shared", "first");
            // No Preferences calls while the test replaces both backing files.
            java.io.File marker = new java.io.File(args[0], "updated");
            for (int i = 0; !marker.exists() && i < 100; ++i) Thread.sleep(100);
            if (!marker.exists()) throw new AssertionError("timer did not save");
            Thread.sleep(2300);
            user.put("local", "second");
            System.out.println(Arrays.toString(user.keys()));
            System.out.println(user.get("local", "-") + "/" + user.get("outside", "-"));
            System.out.println(system.get("shared", "-"));
            return;
        }
        visit(Preferences.userRoot(), args[1]);
        visit(Preferences.systemRoot(), args[1]);
    }
}
