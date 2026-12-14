import java.net.JarURLConnection;
import java.net.URL;
import java.net.URLClassLoader;

public class LoaderPackageProbe {
    static void check(URL first, URL second) throws Exception {
        try (URLClassLoader loader = new URLClassLoader(new URL[]{first, second}, null)) {
            Class<?> a = Class.forName("payload.First", true, loader);
            Package p = a.getPackage();
            System.out.println(p.getImplementationTitle() + "/" + p.getSpecificationVersion());
            System.out.println(p.isSealed() + "/" + p.isSealed(first));
            System.out.println(a.getProtectionDomain().getCodeSource().getLocation().equals(first));
            try {
                Class<?> b = Class.forName("payload.Second", true, loader);
                System.out.println(p == b.getPackage());
                System.out.println(b.getProtectionDomain().getCodeSource().getLocation().equals(second));
            } catch (SecurityException ex) {
                System.out.println(ex.getMessage());
            }
        }
    }

    static void reverse(URL directory, URL jar) throws Exception {
        try (URLClassLoader loader = new URLClassLoader(new URL[]{directory, jar}, null)) {
            Class<?> b = loader.loadClass("payload.Second");
            try {
                Class<?> a = loader.loadClass("payload.First");
                System.out.println(a.getPackage() == b.getPackage());
                System.out.println(a.getPackage().isSealed());
            } catch (SecurityException ex) {
                System.out.println(ex.getMessage());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        URL marker = ClassLoader.getSystemResource("payload/First.class");
        URL archive = ((JarURLConnection) marker.openConnection()).getJarFileURL();
        URL jarRoot = new URL(marker, "/");
        URL sub = new URL(marker, "/child%20dir/");
        URL dir = ClassLoader.getSystemResource("payload/Second.class");
        URL external = new URL(dir, "../");
        check(archive, external);
        check(jarRoot, external);
        check(sub, external);
        reverse(external, archive);
        reverse(external, jarRoot);
        reverse(external, sub);
        for (URL url : new URL[]{archive, jarRoot, sub}) {
            try (URLClassLoader loader = new URLClassLoader(new URL[]{url}, null)) {
                System.out.println(loader.findResource("payload/Second.class") != null);
            }
        }
    }
}
