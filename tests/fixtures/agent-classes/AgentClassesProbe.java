class ParentType {}
class Delayed extends ParentType {
    static { InventoryAgent.initialized++; }
}
class Unused {}
class RuntimeOnly {}
class DelegatingLoader extends ClassLoader {
    DelegatingLoader(ClassLoader parent) { super(parent); }
    Class<?> define(byte[] bytes) {
        return defineClass(null, bytes, 0, bytes.length);
    }
}

public class AgentClassesProbe extends InventoryAgent {
    public static void main(String[] args) throws Exception {
        ClassLoader app = AgentClassesProbe.class.getClassLoader();
        DelegatingLoader child = new DelegatingLoader(app);
        Class<?>[] before = inst.getAllLoadedClasses();
        show("main", before);
        Class<?> c = Class.forName("Delayed", false, app);
        show("loaded", inst.getAllLoadedClasses());
        show("previous", before);
        show("application", inst.getInitiatedClasses(app));
        show("child-before", inst.getInitiatedClasses(child));
        System.out.println("delegated " + (Class.forName("Delayed", false, child) == c));
        show("child-after", inst.getInitiatedClasses(child));
        Class<?>[] bootstrap = inst.getInitiatedClasses(null);
        show("bootstrap", bootstrap);
        System.out.println("bootstrap classes " + count(bootstrap, "java.lang.Object")
                + " " + count(bootstrap, "java.lang.String") + " " + count(bootstrap, "int"));
        System.out.println("before init " + initialized);
        Class.forName("Delayed");
        System.out.println("after init " + initialized);
        Class<?> array = Class.forName("[LDelayed;", false, app);
        Class<?>[] loaded = inst.getAllLoadedClasses();
        System.out.println("arrays " + count(loaded, array.getName()));
        for (int i = 0; i < loaded.length; i++) loaded[i] = null;
        show("fresh", inst.getAllLoadedClasses());
        try (java.io.InputStream in = app.getResourceAsStream("runtime.bin")) {
            byte[] bytes = in.readAllBytes();
            Class<?> runtime = child.define(bytes);
            Class<?> other = new DelegatingLoader(app).define(bytes);
            System.out.println("runtime " + (runtime != other) + " "
                    + count(inst.getAllLoadedClasses(), "RuntimeOnly") + " "
                    + count(inst.getInitiatedClasses(child), "RuntimeOnly") + " "
                    + count(inst.getInitiatedClasses(app), "RuntimeOnly"));
        }
    }
}
