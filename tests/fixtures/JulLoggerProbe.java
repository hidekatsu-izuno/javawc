import java.util.ResourceBundle;
import java.util.logging.ConsoleHandler;
import java.util.logging.Filter;
import java.util.logging.Handler;
import java.util.logging.Level;
import java.util.logging.LogRecord;
import java.util.logging.Logger;

public final class JulLoggerProbe {
    private static final class Sink extends Handler {
        private final String label;
        private final boolean checkLevel;
        private Runnable mutation;

        Sink(String label, boolean checkLevel) {
            this.label = label;
            this.checkLevel = checkLevel;
        }

        @Override public void publish(LogRecord record) {
            if (checkLevel && !isLoggable(record)) {
                return;
            }
            String parameter = record.getParameters() == null ? "-" : String.valueOf(record.getParameters()[0]);
            System.out.println(label + " " + record.getLevel().getName() + " " + record.getLoggerName()
                    + " " + record.getMessage() + " p=" + parameter);
            if (mutation != null) {
                Runnable action = mutation;
                mutation = null;
                action.run();
            }
        }

        @Override public void flush() {}
        @Override public void close() {}
    }

    private static void check(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException ex) {
            System.out.println(label + " " + ex.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) {
        Logger root = Logger.getLogger("");
        Handler[] defaults = root.getHandlers();
        System.out.println("root " + root.getName().isEmpty() + " " + (root.getParent() == null)
                + " " + root.getLevel() + " " + defaults.length
                + " " + (defaults[0] instanceof ConsoleHandler) + " " + defaults[0].getLevel());
        for (Handler handler : defaults) {
            root.removeHandler(handler);
        }

        Logger child = Logger.getLogger(new String("javawc.probe.inner"));
        System.out.println("registry " + (child == Logger.getLogger("javawc.probe.inner")) + " "
                + (child.getParent() == root) + " " + (Logger.getGlobal() == Logger.getLogger("global"))
                + " " + (Logger.global == Logger.getGlobal()));
        Logger anonymous = Logger.getAnonymousLogger();
        System.out.println("anonymous " + (anonymous != Logger.getAnonymousLogger())
                + " " + (anonymous.getName() == null) + " " + (anonymous.getParent() == root));
        Logger parent = Logger.getLogger("javawc.probe");
        Logger sibling = Logger.getLogger("javawc.probes");
        System.out.println("parents " + (child.getParent() == parent) + " " + (sibling.getParent() == root)
                + " " + (child.getLevel() == null));
        parent.setLevel(Level.WARNING);
        System.out.println("levels " + child.isLoggable(Level.INFO) + " " + child.isLoggable(Level.WARNING));
        child.setLevel(Level.OFF);
        System.out.println("off " + child.isLoggable(Level.SEVERE) + " " + child.isLoggable(Level.OFF));
        child.setLevel(null);
        check("null level query", () -> child.isLoggable(null));
        check("null parent", () -> child.setParent(null));
        check("null handler", () -> child.addHandler(null));

        Sink first = new Sink("first", false);
        Sink second = new Sink("second", true);
        Sink third = new Sink("third", false);
        child.addHandler(first);
        child.addHandler(second);
        child.addHandler(first);
        second.setLevel(Level.SEVERE);
        first.setLevel(Level.OFF);
        parent.addHandler(new Sink("parent", false));
        root.addHandler(new Sink("root-handler", false));
        Handler[] snapshot = child.getHandlers();
        snapshot[0] = second;
        System.out.println("snapshot " + (child.getHandlers()[0] == first));
        parent.setFilter(record -> false);
        first.mutation = () -> {
            child.removeHandler(second);
            child.addHandler(third);
        };
        child.log(Level.SEVERE, "event-1", "arg");
        child.warning("event-2");
        child.setUseParentHandlers(false);
        child.removeHandler(first);
        child.severe("event-3");

        Filter allow = record -> !"quiet".equals(record.getMessage());
        child.setFilter(allow);
        System.out.println("filter identity " + (child.getFilter() == allow));
        child.severe("quiet");
        int[] supplierInvocations = {0};
        child.info(() -> {
            supplierInvocations[0]++;
            return "filtered-by-level";
        });
        child.severe(() -> {
            supplierInvocations[0]++;
            return "lazy";
        });
        System.out.println("supplied " + supplierInvocations[0]);
        recordChecks(child);
    }

    private static void recordChecks(Logger child) {
        LogRecord direct = new LogRecord(Level.SEVERE, "record");
        LogRecord next = new LogRecord(Level.INFO, null);
        System.out.println("generated " + (next.getSequenceNumber() > direct.getSequenceNumber())
                + " " + (direct.getThreadID() == (int) Thread.currentThread().getId()));
        direct.setMillis(-4321);
        direct.setThreadID(-25);
        direct.setSequenceNumber(53);
        direct.setSourceClassName("Class");
        direct.setSourceMethodName("method");
        direct.setLoggerName("manually-named");
        direct.setResourceBundleName("specified");
        direct.setThrown(new IllegalStateException("attached"));
        System.out.println("record " + direct.getMillis() + " " + direct.getThreadID() + " "
                + direct.getSequenceNumber() + " " + direct.getSourceClassName() + " "
                + direct.getSourceMethodName() + " " + direct.getResourceBundleName() + " "
                + direct.getThrown().getMessage());
        child.log(direct);
        check("null record", () -> child.log((LogRecord) null));
        check("record null level", () -> direct.setLevel(null));
        child.addHandler(new Handler() {
            @Override public void publish(LogRecord record) {
                System.out.println("source " + record.getSourceClassName() + " " + record.getSourceMethodName());
            }
            @Override public void flush() {}
            @Override public void close() {}
        });
        child.logp(Level.SEVERE, "Explicit", "origin", "event-4", new Object[]{"many"});

        Logger bundle = Logger.getLogger("javawc.localized", "JulProbeBundle");
        ResourceBundle resources = bundle.getResourceBundle();
        bundle.setResourceBundle(resources);
        System.out.println("bundle " + bundle.getResourceBundleName() + " " + resources.getString("key"));
        Logger localized = Logger.getLogger("javawc.localized.child");
        localized.setUseParentHandlers(false);
        localized.addHandler(new Handler() {
            @Override public void publish(LogRecord record) {
                System.out.println("inherited bundle " + record.getResourceBundleName() + " "
                        + (record.getResourceBundle() == resources));
            }
            @Override public void flush() {}
            @Override public void close() {}
        });
        localized.info("key");
    }
}
