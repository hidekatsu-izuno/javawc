class ParentType {}
class Delayed extends ParentType {
    static { InventoryAgent.initialized++; }
}
class Unused {}
class DelegatingLoader extends ClassLoader {
    DelegatingLoader(ClassLoader parent) { super(parent); }
    Class<?> define(byte[] bytes) {
        return defineClass(null, bytes, 0, bytes.length);
    }
}

public class AgentClassesProbe extends InventoryAgent {
    public static void main(String[] args) throws Exception {
        SizeProbe.check(inst);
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
        DelegatingLoader sibling = new DelegatingLoader(app);
        try (java.io.InputStream base = app.getResourceAsStream("base.bin");
             java.io.InputStream first = app.getResourceAsStream("runtime.bin");
             java.io.InputStream second = app.getResourceAsStream("alternate.bin")) {
            byte[] parent = base.readAllBytes();
            child.define(parent);
            sibling.define(parent);
            Class<?> runtime = child.define(first.readAllBytes());
            Class<?> other = sibling.define(second.readAllBytes());
            Object small = runtime.getConstructor().newInstance();
            Object large = other.getConstructor().newInstance();
            System.out.println("dynamic sizes " + inst.getObjectSize(small) + " "
                    + inst.getObjectSize(large) + " " + inst.getObjectSize(small));
            System.out.println("runtime " + (runtime != other) + " "
                    + count(inst.getAllLoadedClasses(), "RuntimeOnly") + " "
                    + count(inst.getInitiatedClasses(child), "RuntimeOnly") + " "
                    + count(inst.getInitiatedClasses(app), "RuntimeOnly"));
        }
    }
}
