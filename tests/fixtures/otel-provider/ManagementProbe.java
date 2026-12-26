import java.util.Map;

// The same entry point runs with and without the optional server JAR.
public class ManagementProbe {
    public static void main(String[] args) throws Exception {
        ProviderProbe.main(args);
        Class<?> endpoint = null;
        try {
            endpoint = Class.forName("OptionalJmxServer");
        } catch (ClassNotFoundException absent) {
            // The host checks the expected selection independently.
        }
        Map<Thread, StackTraceElement[]> threads = Thread.getAllStackTraces();
        for (Thread t : threads.keySet()) {
            if (t != Thread.currentThread()) throw new AssertionError(t.getName());
        }
        System.out.println(endpoint == null ? "local" : "linked");
        System.out.flush();
        // Give the host a stable point to inspect sockets before opt-in.
        if (System.in.read() != 'x') throw new AssertionError("missing start signal");
        if (endpoint != null) {
            endpoint.getMethod("main", String[].class).invoke(null, (Object)new String[0]);
        }
    }
}
