import java.io.IOException;
import java.util.logging.LogManager;

public class LoggingConfigurationProbe {
    private static void show(LogManager manager) {
        for (String key : new String[] {"handlers", ".level", "java.util.logging.FileHandler.pattern",
                "java.util.logging.FileHandler.limit", "java.util.logging.FileHandler.count",
                "java.util.logging.FileHandler.maxLocks", "java.util.logging.FileHandler.formatter",
                "java.util.logging.ConsoleHandler.level", "java.util.logging.ConsoleHandler.formatter",
                "com.xyz.foo.level", "custom"}) {
            System.out.println(key + "=" + manager.getProperty(key));
        }
    }

    public static void main(String[] args) throws IOException {
        LogManager manager = LogManager.getLogManager();
        show(manager);
        String key = "java.util.logging.config.file";
        System.setProperty(key, args[0] + "/explicit");
        manager.readConfiguration();
        show(manager);
        System.setProperty(key, args[0] + "/missing");
        try {
            manager.readConfiguration();
            throw new AssertionError("missing file");
        } catch (IOException expected) {
            System.out.println(expected.getClass().getName());
        }
        show(manager);
        System.setProperty(key, args[0] + "/empty");
        manager.readConfiguration();
        show(manager);
        // The reference JVM keeps its real java.home for module loading.
        if (args.length > 1) System.setProperty(key, args[1]);
        else System.clearProperty(key);
        manager.readConfiguration();
        show(manager);
    }
}
