import java.net.JarURLConnection;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.ByteBuffer;

public class JakartaLoaderProbe extends URLClassLoader {
    JakartaLoaderProbe(URL root) {
        super(new URL[] {root}, null);
    }

    void verify(String name, Class<?> type) throws Exception {
        System.out.println(type.getName());
        System.out.println(type.getClassLoader() == this);
        System.out.println(findLoadedClass(name) == type);
        System.out.println(findLoadedClass(type.getName()) == type);
        System.out.println(loadClass(name) == type);
        System.out.println(loadClass(type.getName()) == type);
    }

    public static void main(String[] args) throws Exception {
        URL self = JakartaLoaderProbe.class.getResource("JakartaLoaderProbe.class");
        URL root = ((JarURLConnection) self.openConnection()).getJarFileURL();
        String name = args[0];
        String path = name.replace('.', '/') + ".class";
        byte[] bytes;
        try (JakartaLoaderProbe child = new JakartaLoaderProbe(root)) {
            System.out.println(child.findResource(path) != null);
            System.out.println(child.findResources(path).hasMoreElements());
            try (var stream = child.getResourceAsStream("jakarta/example/extension/Widget.class")) {
                bytes = stream.readAllBytes();
            }
            try {
                child.verify(name, child.findClass(name));
            } catch (ClassNotFoundException expected) {
                System.out.println("missing");
            }
        }
        try (JakartaLoaderProbe child = new JakartaLoaderProbe(root)) {
            try {
                child.verify(name, child.defineClass(name, bytes, 0, bytes.length));
            } catch (NoClassDefFoundError expected) {
                System.out.println("wrong name");
            }
        }
        try (JakartaLoaderProbe child = new JakartaLoaderProbe(root)) {
            try {
                child.verify(name, child.defineClass(name, ByteBuffer.wrap(bytes), (java.security.ProtectionDomain) null));
            } catch (NoClassDefFoundError expected) {
                System.out.println("wrong name");
            }
        }
    }
}
