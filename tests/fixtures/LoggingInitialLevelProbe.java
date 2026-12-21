import java.util.logging.*;

public class LoggingInitialLevelProbe {
    static class Named extends Logger {
        Named(String name) { super(name, null); }
    }

    public static void main(String[] args) throws Exception {
        Logger named = Logger.getLogger("custom");
        System.out.println(Logger.getLogger("").getLevel());
        System.out.println(Logger.getGlobal().getLevel());
        System.out.println(named.getLevel());
        System.out.println(Logger.getLogger("invalid").getLevel());
        System.out.println(Logger.getLogger("inherited").isLoggable(Level.INFO));
        named.setLevel(Level.FINEST);
        System.out.println(Logger.getLogger("custom").getLevel());
        LogManager manager = LogManager.getLogManager();
        Named added = new Named("added");
        System.out.println(manager.addLogger(added));
        System.out.println(added.getLevel());
        manager.readConfiguration();
        System.out.println(named.getLevel());
    }
}
