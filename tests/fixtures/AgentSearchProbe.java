import java.io.InputStream;
import java.lang.instrument.Instrumentation;
import java.net.URL;
import java.util.Enumeration;
import java.util.jar.JarFile;

public class AgentSearchProbe {
    public static void agentmain(String args, Instrumentation inst) throws Exception {
        System.out.println(ClassLoader.getSystemResource("only-system") == null);
        try (JarFile system = new JarFile(System.getProperty("base") + "/sys #.jar");
             JarFile boot = new JarFile(System.getProperty("base") + "/boot.jar")) {
            inst.appendToSystemClassLoaderSearch(system);
            inst.appendToSystemClassLoaderSearch(system);
            dump(ClassLoader.getSystemClassLoader());
            inst.appendToBootstrapClassLoaderSearch(boot);
        }
    }

    private static int read(InputStream input) throws Exception {
        if (input == null) return -1;
        try (input) { return input.read(); }
    }

    private static void dump(ClassLoader loader) throws Exception {
        System.out.println(read(loader.getResourceAsStream("shared")));
        Enumeration<URL> all = loader.getResources("shared");
        while (all.hasMoreElements()) System.out.println(read(all.nextElement().openStream()));
        System.out.println(loader.getResource("only-system") != null);
        System.out.println(loader.getResource("only-boot") != null);
    }

    public static void main(String[] args) throws Exception {
        dump(ClassLoader.getSystemClassLoader());
        dump(ClassLoader.getPlatformClassLoader());
        dump(new ClassLoader(null) {});
        System.out.println(read(ClassLoader.getSystemResourceAsStream("only-system")));
        System.out.println(read(AgentSearchProbe.class.getResourceAsStream("/only-boot")));
        System.out.println(read(AgentSearchProbe.class.getResource("only-system").openStream()));
        System.out.println(read(AgentSearchProbe.class.getModule().getResourceAsStream("only-system")));
        System.out.println(ClassLoader.getSystemResource("absent") == null);
        ClassLoader system = ClassLoader.getSystemClassLoader();
        String late = System.getProperty("late.type", "agentappend.LateType");
        try { Class.forName(late, false, null); }
        catch (ClassNotFoundException expected) { System.out.println("system only"); }
        Class<?> type = Class.forName("agentappend.LateType");
        System.out.println(type.getClassLoader() == system);
        System.out.println(type == system.loadClass(late));
        System.out.println(type.getMethod("compute", int.class).invoke(null, 6));
        String boot = System.getProperty("boot.type", "agentappend.BootType");
        Class<?> parent = Class.forName(boot, false, null);
        System.out.println(parent.getClassLoader() == null);
        System.out.println(parent == system.loadClass(boot));
        System.out.println(parent == Class.forName(boot, true, null));
        System.out.println(parent.getMethod("compute", int.class).invoke(null, 6));
    }
}
