import java.io.InputStream;
import java.net.URL;
import java.util.Enumeration;

public class BootAgentSearchProbe {
    public static void main(String[] args) throws Exception {
        ClassLoader application = BootAgentSearchProbe.class.getClassLoader();
        ClassLoader system = ClassLoader.getSystemClassLoader();
        System.out.println(application.getParent() == system);
        try (InputStream in = application.getResourceAsStream("only-system")) {
            System.out.println(in.read());
        }
        Enumeration<URL> entries = application.getResources("shared");
        while (entries.hasMoreElements()) {
            try (InputStream in = entries.nextElement().openStream()) {
                System.out.println(in.read());
            }
        }
        String name = System.getProperty("late.type", "agentappend.LateType");
        Class<?> late = application.loadClass(name);
        System.out.println(late.getClassLoader() == system);
        System.out.println(system.loadClass(name) == late);
        System.out.println(late.getMethod("compute", int.class).invoke(null, 8));
    }
}
