import java.io.File;
import java.io.InputStream;
import java.lang.instrument.Instrumentation;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.jar.JarFile;

public class SystemLoaderAppendProbe {
    public static class Loader extends URLClassLoader {
        public Loader(ClassLoader parent) { super(new URL[0], parent); }
        private void appendToClassPathForInstrumentation(String path) throws Exception {
            System.out.println("append=" + new File(path).getName());
            addURL(new File(path).toURI().toURL());
        }
    }

    public static class Agent {
        public static void agentmain(String args, Instrumentation inst) throws Exception {
            System.out.println(ClassLoader.getSystemResource("late.txt") == null);
            try (JarFile file = new JarFile(System.getProperty("probe.path"))) {
                inst.appendToSystemClassLoaderSearch(file);
            }
            System.out.println(ClassLoader.getSystemResource("late.txt") != null);
            try { inst.appendToSystemClassLoaderSearch(null); }
            catch (NullPointerException expected) { System.out.println("null"); }
        }
    }

    public static void main(String[] args) throws Exception {
        ClassLoader system = ClassLoader.getSystemClassLoader();
        System.out.println(((Loader)system).getURLs().length);
        System.out.println(system.getParent().getResource("late.txt") == null);
        try (InputStream in = ClassLoader.getSystemResourceAsStream("late.txt")) {
            System.out.println(in.read());
        }
        System.out.println(system.getResource("absent.txt") == null);
        java.util.Enumeration<URL> matches = system.getResources("名前 %#.txt");
        try (InputStream in = matches.nextElement().openStream()) {
            System.out.println(in.read());
        }
        System.out.println(matches.hasMoreElements());
        String binary = System.getProperty("probe.type", "agentappend.LateType");
        Class<?> late = system.loadClass(binary);
        System.out.println(late.getClassLoader() == system);
        System.out.println(late == Class.forName(binary, true, system));
        System.out.println(late.getMethod("compute", int.class).invoke(null, 6));
        ((Loader)system).close();
        System.out.println(late == system.loadClass(binary));
        System.out.println(system.getResource("late.txt") == null);
    }
}
