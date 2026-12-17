import java.lang.instrument.Instrumentation;
import java.util.jar.JarFile;

public class AgentPackageProbe {
    public static void agentmain(String args, Instrumentation inst) throws Exception {
        for (String file : new String[]{"first.jar", "second.jar"}) {
            try (JarFile jar = new JarFile(System.getProperty("base") + "/" + file)) {
                inst.appendToSystemClassLoaderSearch(jar);
            }
        }
    }

    static void check(Class<?> type) {
        Package p = type.getPackage();
        System.out.println(type.getName() + " " + p.getImplementationTitle() + " " + p.isSealed());
        System.out.println(p == ClassLoader.getSystemClassLoader().getDefinedPackage(type.getPackageName()));
        System.out.println(p.isSealed(type.getProtectionDomain().getCodeSource().getLocation()));
    }

    static void load(String name) throws Exception {
        try {
            check(Class.forName(name));
        } catch (SecurityException denied) {
            System.out.println(denied.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(locked.Base.origin());
        check(locked.Base.class);
        check(open.Base.class);
        load("locked.Extra");
        load("open.Extra");
        load("fresh.One");
        load("fresh.Two");
        load("fresh.Conflict");
        load("common.One");
        load("common.Two");
        load("fresh.Archive");
        load("common.Archive");
        load("reverse.One");
        load("reverse.Archive");
    }
}
