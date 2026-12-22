import java.io.IOException;

public final class AlternateAgentLoader extends ClassLoader {
    public AlternateAgentLoader(ClassLoader parent) { super(parent); }

    @Override
    public Class<?> loadClass(String name) throws ClassNotFoundException {
        if (!"Agent".equals(name)) return super.loadClass(name);
        Class<?> loaded = findLoadedClass(name);
        if (loaded != null) return loaded;
        try (var in = getParent().getResourceAsStream("agent.bin")) {
            byte[] bytes = in.readAllBytes();
            return defineClass(name, bytes, 0, bytes.length);
        } catch (IOException e) {
            throw new ClassNotFoundException(name, e);
        }
    }
}

class Entry {
    static { System.out.println("main initialized " + System.getProperty("agent.value")); }
    public static void main(String[] args) { System.out.println("main " + args[0]); }
}

class Agent {
    static { System.out.println("unexpected linked agent initialization"); }
    public static void agentmain(String args) { throw new AssertionError("linked agent"); }
}
