import java.io.IOException;
import java.io.InputStream;

public class ModuleLoaderProbe extends ClassLoader {
    private final Object lock = new Object();
    int lookups;
    int locks;

    @Override
    protected Object getClassLoadingLock(String name) {
        locks++;
        return lock;
    }

    @Override
    protected Class<?> findClass(String module, String name) {
        lookups++;
        System.out.println("module " + module + " " + name + " " + Thread.holdsLock(lock));
        if ("foreign".equals(name)) return String.class;
        if ("error".equals(name)) throw new IllegalStateException("lookup failed");
        return super.findClass(module, name);
    }

    @Override
    protected Class<?> findClass(String name) throws ClassNotFoundException {
        System.out.println("find " + name + " " + Thread.holdsLock(lock));
        if (!"ModuleLoaderTarget".equals(name)) throw new ClassNotFoundException(name);
        try (InputStream in = ModuleLoaderProbe.class.getResourceAsStream("/ModuleLoaderTarget.class")) {
            byte[] bytes = in.readAllBytes();
            return defineClass(name, bytes, 0, bytes.length);
        } catch (IOException ex) {
            throw new ClassNotFoundException(name, ex);
        }
    }

    public static void main(String[] args) throws Exception {
        ModuleLoaderProbe loader = new ModuleLoaderProbe();
        Module module = loader.getUnnamedModule();
        for (String name : new String[]{"missing", "foreign", "error", "java.lang.String", "[I"}) {
            try {
                System.out.println(Class.forName(module, name) == null);
            } catch (IllegalStateException e) {
                System.out.println(e.getMessage());
            }
            System.out.println(Thread.holdsLock(loader.lock));
        }
        Class.forName("java.lang.String", false, loader);
        int before = loader.lookups;
        System.out.println(Class.forName(module, "java.lang.String") == null);
        System.out.println(before == loader.lookups);
        Class<?> target = Class.forName(module, "ModuleLoaderTarget");
        System.out.println(target != null);
        if (target == null) return;
        System.out.println(target.getClassLoader() == loader);
        System.out.println(target.getModule() == module);
        before = loader.lookups;
        int locks = loader.locks;
        System.out.println(Class.forName(module, target.getName()) == target);
        System.out.println(before == loader.lookups);
        System.out.println(loader.locks - locks);
        System.out.println("initializing");
        System.out.println(Class.forName(target.getName(), true, loader) == target);
    }
}

class ModuleLoaderTarget {
    static { System.out.println("initialized"); }
}
