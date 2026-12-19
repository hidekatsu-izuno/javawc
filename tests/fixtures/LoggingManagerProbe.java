import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.logging.*;

@SuppressWarnings("deprecation")
public class LoggingManagerProbe {
    static final class Named extends Logger {
        Named(String name) { super(name, null); }
    }
    static final class Capture extends Handler {
        public void publish(LogRecord record) {
            System.out.println(record.getLevel() + " " + record.getSourceClassName() + "." +
                record.getSourceMethodName() + " " + record.getMessage() + " " +
                Arrays.toString(record.getParameters()) + " " + (record.getThrown() != null));
        }
        public void flush() {}
        public void close() {}
    }
    static ByteArrayInputStream config(String data) {
        return new ByteArrayInputStream(data.getBytes(StandardCharsets.UTF_8));
    }
    public static void main(String[] args) throws Exception {
        LogManager manager = LogManager.getLogManager();
        Named logger = new Named("probe.registry");
        System.out.println(manager.getLogger(logger.getName()) == null);
        System.out.println(manager.addLogger(logger));
        System.out.println(manager.addLogger(new Named(logger.getName())));
        System.out.println(manager.getLogger(logger.getName()) == logger);
        System.out.println(Collections.list(manager.getLoggerNames()).contains(logger.getName()));
        LoggingMXBean bean = LogManager.getLoggingMXBean();
        System.out.println(bean.getLoggerNames().contains(logger.getName()));
        bean.setLoggerLevel(logger.getName(), "FINER");
        System.out.println(bean.getLoggerLevel(logger.getName()));
        logger.setUseParentHandlers(false);
        logger.addHandler(new Capture());
        logger.entering("demo", "sample");
        logger.entering("demo", "sample", new Object[]{"a","b"});
        logger.exiting("demo", "sample", "ok");
        logger.throwing("demo", "sample", new IllegalArgumentException());
        logger.logrb(Level.INFO, "demo", "sample", (ResourceBundle)null, "hello", "world");
        int[] count = {0};
        Runnable listener = () -> count[0]++;
        manager.addConfigurationListener(listener).addConfigurationListener(listener);
        manager.readConfiguration(config("probe.registry.level=WARNING\nx=y\n"));
        System.out.println(count[0] + ":" + logger.getLevel() + ":" + manager.getProperty("x"));
        manager.updateConfiguration(config("probe.registry.level=INFO\nx=z\n"),
            name -> (oldValue, newValue) -> "x".equals(name) ? oldValue : newValue);
        System.out.println(count[0] + ":" + logger.getLevel() + ":" + manager.getProperty("x"));
        manager.removeConfigurationListener(listener);
        manager.readConfiguration();
        System.out.println(count[0]);
        System.out.println(new LoggingPermission("control", null).getName());
        try { new LoggingPermission("other", ""); }
        catch (IllegalArgumentException expected) { System.out.println("invalid"); }
    }
}
