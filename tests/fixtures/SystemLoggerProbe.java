import java.lang.System.Logger;
import java.lang.System.Logger.Level;
import java.util.Arrays;
import java.util.ListResourceBundle;
import java.util.ResourceBundle;
import java.util.function.Supplier;
import java.util.logging.Handler;
import java.util.logging.LogRecord;

public class SystemLoggerProbe {
    public static void main(String[] args) {
        String name = "javawc.system.logger.probe";
        java.util.logging.Logger jul = java.util.logging.Logger.getLogger(name);
        jul.setUseParentHandlers(false);
        jul.setLevel(java.util.logging.Level.ALL);
        jul.addHandler(new Capture());
        Logger logger = System.getLogger(name);
        Logger another = System.getLogger(name);
        System.out.println(logger.getName() + "/" + logger.getClass().getName() + "/"
            + (logger == another) + "/" + logger.equals(another) + "/"
            + (logger.hashCode() == another.hashCode()));
        for (Level level : Level.values()) {
            System.out.println(level.getName() + "/" + level.getSeverity() + "/"
                + (Level.valueOf(level.getName()) == level) + "/" + logger.isLoggable(level));
            logger.log(level, "line");
        }
        logger.log(Level.WARNING, "parameters {0}", "first", 2);
        logger.log(Level.ERROR, "thrown", new IllegalStateException("detail"));
        logger.log(Level.INFO, () -> "supplier");
        logger.log(Level.INFO, () -> "supplier thrown", new IllegalArgumentException("reason"));
        logger.log(Level.INFO, (Object) new Named());
        logger.log(Level.INFO, (String) null);
        ResourceBundle bundle = new Messages();
        Logger localized = System.getLogger(name, bundle);
        System.out.println(localized.getClass().getName() + "/" + localized.getName());
        localized.log(Level.WARNING, "key");
        localized.log(Level.WARNING, (ResourceBundle) null, "key", (Object[]) null);
        localized.log(Level.WARNING, () -> "lazy key");
        logger.log(Level.WARNING, bundle, "detail {0}", "parameter");
        logger.log(Level.WARNING, bundle, "thrown key", new IllegalArgumentException("bundle"));
        error(() -> System.getLogger(null));
        error(() -> System.getLogger(name, null));
        error(() -> logger.isLoggable(null));
        error(() -> logger.log(null, "line"));
        error(() -> logger.log(Level.INFO, (Object) null));
        error(() -> logger.log(Level.INFO, (Supplier<String>) null));
        jul.setLevel(java.util.logging.Level.WARNING);
        logger.log(Level.DEBUG, (Object) new Named());
        logger.log(Level.DEBUG, () -> { throw new AssertionError("supplier evaluated"); });
        System.out.println("warning " + logger.isLoggable(Level.INFO) + "/" + logger.isLoggable(Level.WARNING));
        jul.setLevel(java.util.logging.Level.OFF);
        System.out.println("off " + logger.isLoggable(Level.OFF));
        error(() -> logger.log(Level.INFO, (Supplier<String>) null));
        Logger custom = new Custom();
        custom.log(Level.INFO, "default");
        custom.log(Level.INFO, () -> "default supplier", new IllegalArgumentException("default throwable"));
        custom.log(Level.INFO, (Object) new Named());
        custom.log(Level.DEBUG, () -> { throw new AssertionError("custom supplier evaluated"); });
    }

    private static final class Capture extends Handler {
        @Override public void close() { }

        @Override public void flush() { }

        @Override public void publish(LogRecord record) {
            Throwable thrown = record.getThrown();
            System.out.println(record.getLoggerName() + "/" + record.getLevel().getName() + "/"
                + record.getMessage() + "/" + (record.getResourceBundle() != null) + "/"
                + Arrays.toString(record.getParameters()) + "/" + (thrown == null ? "-" : thrown.getMessage()));
        }
    }

    private static final class Messages extends ListResourceBundle {
        @Override protected Object[][] getContents() { return new Object[][]{{"key", "translated"}}; }
    }

    private static final class Named {
        @Override public String toString() {
            System.out.println("object evaluated");
            return "object text";
        }
    }

    private static final class Custom implements Logger {
        @Override public String getName() { return "custom"; }

        @Override public boolean isLoggable(Level level) { return level == Level.INFO; }

        @Override public void log(Level level, ResourceBundle bundle, String message, Throwable thrown) {
            System.out.println("custom thrown " + level + "/" + message + "/" + thrown.getMessage());
        }

        @Override public void log(Level level, ResourceBundle bundle, String message, Object... parameters) {
            System.out.println("custom parameters " + level + "/" + message + "/" + Arrays.toString(parameters));
        }
    }

    private static void error(Runnable call) {
        try {
            call.run();
        } catch (RuntimeException error) {
            System.out.println(error.getClass().getSimpleName() + "/" + error.getMessage());
        }
    }
}
