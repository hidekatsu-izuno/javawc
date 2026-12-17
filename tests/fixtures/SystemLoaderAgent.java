import java.lang.instrument.Instrumentation;

public class SystemLoaderAgent {
    static {
        ClassLoader loader = ClassLoader.getSystemClassLoader();
        System.out.println("agent=" + loader.getClass().getName());
        System.out.println("agent-context=" + (Thread.currentThread().getContextClassLoader() == loader));
    }
    public static void agentmain(String args, Instrumentation instrumentation) throws Exception {
        System.out.println("agent-resource=" + ClassLoader.getSystemResourceAsStream("alias").read());
        System.out.println("instrumented=" + (instrumentation != null));
        System.setProperty("java.system.class.loader", "changed-by-agent");
    }
}
