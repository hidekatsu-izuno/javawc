import java.util.Arrays;
import java.util.prefs.BackingStoreException;
import java.util.prefs.InvalidPreferencesFormatException;
import java.util.prefs.Preferences;

public final class PreferencesTreeProbe {
    public static void main(String[] args) throws Exception {
        Preferences root = Preferences.userRoot();
        Preferences system = Preferences.systemRoot();
        System.out.println(root == Preferences.userRoot() && root != system);
        System.out.println(root.name() + ":" + root.absolutePath() + ":" + root.parent());
        System.out.println(root.isUserNode() + ":" + system.isUserNode());
        System.out.println(Preferences.userNodeForPackage(PreferencesTreeProbe.class).absolutePath());
        System.out.println(Preferences.userNodeForPackage(String.class).absolutePath());
        System.out.println(Preferences.systemNodeForPackage(String.class).absolutePath());
        try {
            Preferences.userNodeForPackage(String[].class);
        } catch (IllegalArgumentException expected) {
            System.out.println("array rejected");
        }

        Preferences branch = root.node("/probe");
        System.out.println(branch.nodeExists("a/b"));
        Preferences child = branch.node("a/b");
        System.out.println(child.parent() == branch.node("a"));
        System.out.println(child == branch.node("/probe/a/b"));
        System.out.println(child.node("") == child && child.node("/") == root);
        System.out.println(child.toString());
        System.out.println(child.nodeExists("/probe/a") + ":" + child.nodeExists(""));
        branch.node("zz");
        branch.node("bb");
        System.out.println(Arrays.toString(branch.childrenNames()));
        System.out.println(system.nodeExists("/probe/a/b"));
        for (String invalid : new String[]{"a/", "a//b", "//probe", new String(new char[81]).replace('\0', 'x')}) {
            try {
                branch.node(invalid);
                throw new AssertionError(invalid);
            } catch (IllegalArgumentException expected) {
                System.out.println("bad path");
            }
        }

        for (int limit : new int[]{Preferences.MAX_KEY_LENGTH, Preferences.MAX_VALUE_LENGTH}) {
            String boundary = new String(new char[limit]).replace('\0', 'x');
            boolean key = limit == Preferences.MAX_KEY_LENGTH;
            branch.put(key ? boundary : "limit", key ? "limit" : boundary);
            try {
                branch.put(key ? boundary + "x" : "limit", key ? "limit" : boundary + "x");
                throw new AssertionError(limit);
            } catch (IllegalArgumentException expected) {
                System.out.println(branch.get(key ? boundary : "limit", null).length());
            }
        }
        try {
            child.put("null", null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }

        child.putInt("i", -2147483648);
        child.putLong("l", 9223372036854775807L);
        child.putBoolean("b", true);
        child.putDouble("d", 1.25);
        child.putFloat("f", -2.5f);
        child.putByteArray("bytes", new byte[]{1, 2, 3, 4, -1});
        child.put("label", "日本語");
        child.put("wrong", "not.numeric");
        child.put("mixed", "TrUe");
        System.out.println(Arrays.toString(child.keys()));
        System.out.println(child.getInt("i", 1));
        System.out.println(child.getLong("l", 2L));
        System.out.println(child.getBoolean("b", false));
        System.out.println(child.getBoolean("mixed", false));
        System.out.println(child.getDouble("d", 0));
        System.out.println(child.getFloat("f", 0));
        System.out.println(child.get("bytes", null));
        System.out.println(Arrays.toString(child.getByteArray("bytes", null)));
        System.out.println(child.get("label", ""));
        System.out.println(child.getInt("wrong", 37));
        System.out.println(child.getDouble("wrong", 9.5));
        System.out.println(child.getBoolean("wrong", true));
        byte[] fallback = {42};
        System.out.println(child.getByteArray("wrong", fallback) == fallback);
        child.put("wrong", "AQ");
        System.out.println(child.getByteArray("wrong", fallback) == fallback);
        try {
            child.put("nul\0key", "nul");
            System.out.println(child.get("nul\0key", "missing"));
            child.remove("nul\0key");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            child.put("nul", "a\0b");
            System.out.println(child.get("nul", "").length());
            child.remove("nul");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(child.get("missing", "missing"));
        child.remove("i");
        child.flush();
        child.sync();
        System.out.println(child.getInt("i", 5));
        child.clear();
        System.out.println(child.keys().length);
        branch.removeNode();
        System.out.println(branch.nodeExists("") + ":" + child.nodeExists(""));
        System.out.println(child.absolutePath());
        try {
            child.get("gone", null);
        } catch (IllegalStateException expected) {
            System.out.println("removed");
        }
        System.out.println(root.node("probe") != branch);
        try {
            root.removeNode();
        } catch (UnsupportedOperationException expected) {
            System.out.println("root retained");
        }
        BackingStoreException error = new BackingStoreException("backing");
        System.out.println(error.getMessage());
        System.out.println(new InvalidPreferencesFormatException("parse", error).getCause() == error);
    }
}
