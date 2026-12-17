import java.util.Properties;

public class LauncherPropertiesProbe {
    static void report() {
        Properties properties = System.getProperties();
        String path = System.getProperty("java.class.path");
        String command = System.getProperty("sun.java.command");
        System.out.println(System.getProperty("sun.java.launcher"));
        System.out.println(path.equals(System.getenv("EXPECTED_PATH")));
        System.out.println(command != null && command.startsWith(path)
                ? command.substring(path.length()) : command);
        System.out.println(properties.containsKey("sun.java.command"));
    }
    public static void main(String[] args) {
        report();
        System.clearProperty("sun.java.command");
        System.setProperty("sun.java.launcher", "changed");
        System.setProperties(null);
        report();
    }
}
