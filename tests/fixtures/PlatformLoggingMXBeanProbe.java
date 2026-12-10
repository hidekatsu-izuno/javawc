import java.lang.management.CompilationMXBean;
import java.lang.management.GarbageCollectorMXBean;
import java.lang.management.ManagementFactory;
import java.lang.management.PlatformLoggingMXBean;
import java.lang.management.PlatformManagedObject;
import java.lang.management.RuntimeMXBean;
import java.util.List;
import java.util.logging.Level;
import java.util.logging.Logger;

public final class PlatformLoggingMXBeanProbe {
    private static final String PARENT = "javawc.platform.fixture";
    private static final String CHILD = PARENT + ".child";

    interface Other extends PlatformManagedObject {}

    private interface Operation {
        Object run();
    }

    private static final class FixtureLevel extends Level {
        FixtureLevel() {
            super("FIXTURE_LEVEL", 223);
        }

        @Override
        public String getName() {
            return "override";
        }
    }

    private static void check(String label, Operation operation) {
        try {
            System.out.println(label + "|" + operation.run());
        } catch (RuntimeException failure) {
            System.out.println(label + "|" + failure.getClass().getName() + "|" + failure.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        PlatformLoggingMXBean bean = ManagementFactory.getPlatformMXBean(PlatformLoggingMXBean.class);
        System.out.println("bean|" + bean.getObjectName().getCanonicalName()
                + "|" + (bean == ManagementFactory.getPlatformMXBean(PlatformLoggingMXBean.class))
                + "|" + (ManagementFactory.getPlatformMXBean(RuntimeMXBean.class) == ManagementFactory.getRuntimeMXBean())
                + "|" + (ManagementFactory.getPlatformMXBean(CompilationMXBean.class) == ManagementFactory.getCompilationMXBean()));
        System.out.println("method|" + PlatformLoggingMXBean.class.getMethod("getLoggerNames").getReturnType().getName());

        List<String> initial = bean.getLoggerNames();
        Logger child = Logger.getLogger(CHILD);
        System.out.println("initial|" + initial.contains("") + "|" + initial.contains("global")
                + "|" + initial.contains(CHILD) + "|" + bean.getLoggerNames().contains(CHILD));
        System.out.println("default|" + bean.getLoggerLevel("") + "|" + bean.getLoggerLevel(CHILD)
                + "|" + bean.getParentLoggerName("") + "|" + bean.getParentLoggerName(CHILD));
        Logger parent = Logger.getLogger(PARENT);
        parent.setLevel(Level.FINE);
        System.out.println("parent|" + bean.getParentLoggerName(CHILD) + "|" + bean.getLoggerLevel(PARENT)
                + "|" + child.isLoggable(Level.FINE));

        bean.setLoggerLevel(CHILD, "900");
        System.out.println("set|" + bean.getLoggerLevel(CHILD) + "|" + (child.getLevel() == Level.WARNING)
                + "|" + child.isLoggable(Level.FINE));
        bean.setLoggerLevel(CHILD, null);
        System.out.println("inherit|" + bean.getLoggerLevel(CHILD) + "|" + (child.getLevel() == null)
                + "|" + child.isLoggable(Level.FINE));

        Level custom = new FixtureLevel();
        child.setLevel(custom);
        System.out.println("custom-direct|" + bean.getLoggerLevel(CHILD) + "|" + child.getLevel().getName());
        bean.setLoggerLevel(CHILD, "FIXTURE_LEVEL");
        Level mirrored = child.getLevel();
        bean.setLoggerLevel(CHILD, "223");
        System.out.println("custom-mirror|" + bean.getLoggerLevel(CHILD) + "|" + mirrored.getName()
                + "|" + (mirrored != custom) + "|" + (mirrored.getClass() == Level.class) + "|" + (child.getLevel() == mirrored));

        List<String> snapshot = bean.getLoggerNames();
        snapshot.clear();
        System.out.println("snapshot|" + snapshot.size() + "|" + bean.getLoggerNames().contains(CHILD)
                + "|" + bean.getLoggerNames().contains(PARENT));
        check("missing-level", () -> bean.getLoggerLevel(PARENT + ".missing"));
        check("missing-parent", () -> bean.getParentLoggerName(PARENT + ".missing"));
        check("null-level", () -> bean.getLoggerLevel(null));
        check("null-parent", () -> bean.getParentLoggerName(null));
        check("null-name", () -> { bean.setLoggerLevel(null, "INFO"); return null; });
        check("missing-name", () -> { bean.setLoggerLevel(PARENT + ".missing", "INVALID"); return null; });
        check("wrong-level", () -> { bean.setLoggerLevel(CHILD, "INVALID"); return null; });
        check("unknown-interface", () -> ManagementFactory.getPlatformMXBean(Other.class));
        check("null-interface", () -> ManagementFactory.getPlatformMXBean(null));
        check("multiple", () -> ManagementFactory.getPlatformMXBean(GarbageCollectorMXBean.class));
    }
}
