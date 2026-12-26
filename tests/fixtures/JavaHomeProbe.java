import java.util.prefs.Preferences;

public class JavaHomeProbe {
    private static void check(String expected) {
        if (!expected.equals(System.getProperty("java.home"))
            || !expected.equals(System.getProperties().getProperty("java.home"))) {
            throw new AssertionError(System.getProperty("java.home"));
        }
    }

    public static void main(String[] args) throws Exception {
        if ("no-home".equals(args[0])) {
            if (System.getProperty("java.home") != null || System.getProperties().containsKey("java.home"))
                throw new AssertionError("unexpected home");
            return;
        }
        check(args[0]);
        if (args.length > 1) {
            Preferences prefs = Preferences.systemRoot();
            prefs.put("location", args[1]);
            prefs.flush();
            return;
        }
        if (!args[0].equals(System.clearProperty("java.home"))
            || System.getProperty("java.home") != null
            || System.getProperties().containsKey("java.home")) {
            throw new AssertionError("clear");
        }
        System.setProperty("java.home", "/temporary");
        check("/temporary");
        System.setProperties(null);
        check(args[0]);
    }
}
