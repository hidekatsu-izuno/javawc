import java.lang.instrument.Instrumentation;

public class InventoryAgent {
    public static Instrumentation inst;
    public static int initialized;

    public static void agentmain(String args, Instrumentation instrumentation) {
        inst = instrumentation;
        Class<?>[] classes = inst.getAllLoadedClasses();
        System.out.println("agent " + count(classes, "InventoryAgent") + " "
                + count(classes, "Delayed") + " " + count(classes, "java.lang.String"));
    }

    public static int count(Class<?>[] classes, String name) {
        int n = 0;
        for (Class<?> c : classes) if (c.getName().equals(name)) n++;
        return n;
    }

    public static void show(String label, Class<?>[] classes) {
        System.out.println(label + " " + count(classes, "InventoryAgent")
                + " " + count(classes, "AgentClassesProbe")
                + " " + count(classes, "Delayed")
                + " " + count(classes, "Unused")
                + " " + count(classes, "ParentType"));
    }
}
