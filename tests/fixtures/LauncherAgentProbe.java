import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.Instrumentation;
import java.security.ProtectionDomain;

public class LauncherAgentProbe {
    static { System.out.println("main init " + System.getProperty("agent.ran")); }
    public static void main(String[] args) {
        System.out.println("main " + args[0] + " " + System.getProperty("agent.ran"));
    }
}

class SimpleAgent {
    static { System.out.println("simple init"); }
    public static int agentmain(String args) {
        System.out.println("simple " + args.length());
        System.setProperty("agent.ran", "simple");
        return 42;
    }
}
class FullAgent {
    static { System.out.println("full init"); }
    public static void agentmain(String args) { throw new AssertionError("wrong overload"); }
    public static void agentmain(String args, Instrumentation inst) {
        System.out.println("agent " + args.length() + " " + Thread.currentThread().getName());
        System.out.println(inst.isRetransformClassesSupported() + "/" + inst.isRedefineClassesSupported()
                + "/" + inst.isNativeMethodPrefixSupported());
        System.out.println(inst.isModifiableClass(LauncherAgentProbe.class) + "/"
                + inst.isModifiableClass(int.class) + "/" + inst.isModifiableClass(int[].class));
        ClassFileTransformer t = new ClassFileTransformer() {
            public byte[] transform(ClassLoader loader, String name, Class<?> type,
                    ProtectionDomain domain, byte[] bytes) { return null; }
        };
        inst.addTransformer(t);
        inst.addTransformer(t, false);
        System.out.println(inst.removeTransformer(t) + "/" + inst.removeTransformer(t)
                + "/" + inst.removeTransformer(t));
        try { inst.addTransformer(t, true); throw new AssertionError(); }
        catch (UnsupportedOperationException expected) { System.out.println("no retransformation"); }
        try { inst.removeTransformer(null); throw new AssertionError(); }
        catch (NullPointerException expected) { System.out.println("null"); }
        System.setProperty("agent.ran", "full");
    }
}
class InheritedAgent extends SimpleAgent {}
class FailedAgent {
    public static void agentmain(String args) {
        System.out.println("failed agent");
        throw new IllegalStateException("agent stopped");
    }
}
class NoMain {}
class PrivateAgent {
    public static void agentmain(String args) { throw new AssertionError("fallback"); }
    private static void agentmain(String args, Instrumentation inst) {}
}
class InstanceAgent {
    static { System.out.println("instance init"); }
    public void agentmain(String args) { throw new AssertionError("instance"); }
}
class InitializerAgent {
    static {
        System.out.println("agent init");
        if (Boolean.parseBoolean("true")) throw new RuntimeException("init failure");
    }
    public static void agentmain(String args) { throw new AssertionError("initializer failed"); }
}
