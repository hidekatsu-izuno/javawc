import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.util.logging.Filter;
import java.util.logging.Handler;
import java.util.logging.Level;
import java.util.logging.LogManager;
import java.util.logging.LogRecord;
import java.util.logging.Logger;

public final class JulResetProbe {
    private static final class Independent extends LogManager {}

    private static final class Sink extends Handler {
        private final Logger owner;
        private final Throwable failure;
        private int closed;
        private int remaining;
        private boolean propertyCleared;

        Sink(Logger owner, Throwable failure) {
            this.owner = owner;
            this.failure = failure;
        }

        @Override public void publish(LogRecord record) {}
        @Override public void flush() {}

        @Override public void close() {
            closed++;
            remaining = owner.getHandlers().length;
            propertyCleared = LogManager.getLogManager().getProperty("javawc.reset.probe") == null;
            if (failure instanceof RuntimeException) {
                throw (RuntimeException) failure;
            }
            if (failure instanceof Error) {
                throw (Error) failure;
            }
        }
    }

    public static void main(String[] args) throws Exception {
        LogManager manager = LogManager.getLogManager();
        configure(manager, "first");
        Logger root = Logger.getLogger("");
        Logger parent = Logger.getLogger("javawc.reset");
        Logger child = Logger.getLogger("javawc.reset.child");
        Logger anonymous = Logger.getAnonymousLogger();
        Sink rootSink = new Sink(root, null);
        Sink first = new Sink(parent, new IllegalStateException("handler close"));
        Sink second = new Sink(parent, null);
        Sink anonymousSink = new Sink(anonymous, null);
        root.addHandler(rootSink);
        parent.addHandler(first);
        parent.addHandler(second);
        parent.addHandler(first);
        anonymous.addHandler(anonymousSink);
        root.setLevel(Level.OFF);
        parent.setLevel(Level.FINE);
        child.setLevel(Level.WARNING);
        anonymous.setLevel(Level.SEVERE);
        parent.setUseParentHandlers(false);
        Filter filter = record -> false;
        parent.setFilter(filter);

        LogManager independent = new Independent();
        configure(independent, "separate");
        independent.reset();
        System.out.println("isolated=" + independent.getProperty("javawc.reset.probe") + "|"
                + manager.getProperty("javawc.reset.probe") + "|" + (rootSink.closed == 0));

        manager.reset();
        System.out.println("properties=" + manager.getProperty("javawc.reset.probe") + "|" + manager.getProperty(".level"));
        System.out.println("handlers=" + root.getHandlers().length + "|" + parent.getHandlers().length + "|"
                + rootSink.closed + "|" + first.closed + "|" + second.closed + "|" + second.remaining
                + "|" + second.propertyCleared);
        System.out.println("levels=" + root.getLevel() + "|" + parent.getLevel() + "|" + child.getLevel()
                + "|" + child.isLoggable(Level.INFO) + "|" + child.isLoggable(Level.FINE));
        System.out.println("retained=" + (Logger.getLogger("") == root) + "|"
                + (Logger.getLogger("javawc.reset.child") == child) + "|" + (child.getParent() == parent)
                + "|" + !parent.getUseParentHandlers() + "|" + (parent.getFilter() == filter));
        System.out.println("anonymous=" + anonymous.getLevel() + "|" + anonymous.getHandlers().length + "|" + anonymousSink.closed);

        Logger failed = Logger.getLogger("javawc.failed.reset");
        failed.setLevel(Level.WARNING);
        AssertionError error = new AssertionError("close interrupted reset");
        Sink fatal = new Sink(failed, error);
        Sink survivor = new Sink(failed, null);
        failed.addHandler(fatal);
        failed.addHandler(survivor);
        try {
            manager.reset();
        } catch (AssertionError expected) {
            System.out.println("fatal=" + (expected == error) + "|" + fatal.closed + "|" + survivor.closed
                    + "|" + failed.getHandlers().length + "|" + failed.getLevel());
        }
        Thread retry = new Thread(manager::reset);
        retry.start();
        retry.join(3000);
        System.out.println("retry=" + !retry.isAlive() + "|" + survivor.closed + "|" + failed.getLevel());
        configure(manager, "again");
        System.out.println("reconfigure=" + manager.getProperty("javawc.reset.probe"));
        Class<?>[] declared = LogManager.class.getMethod("reset").getExceptionTypes();
        System.out.println("declared=" + (declared.length == 0 ? "none" : declared[0].getName()));
    }

    private static void configure(LogManager manager, String value) throws Exception {
        byte[] bytes = ("javawc.reset.probe=" + value + "\n").getBytes(StandardCharsets.ISO_8859_1);
        manager.readConfiguration(new ByteArrayInputStream(bytes));
    }
}
