import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Enumeration;

public class MountedManifestProbe {
    public static void main(String[] args) throws Exception {
        // FileURLConnection ignores the query, URLJarFile includes it.
        try (InputStream plain = new URL(args[0] + "plain.txt?v=1").openStream();
             InputStream jar = new URL("jar:" + args[0] + "lib/rev.jar?v=1+2%20a!/shared.txt").openStream()) {
            System.out.println(plain.read());
            System.out.println(jar.read());
        }
        URL[] roots = { new URL(args[0] + "app.jar"), new URL(args[0] + "last.jar") };
        try (URLClassLoader loader = new URLClassLoader(roots, null)) {
            Enumeration<URL> matches = loader.findResources("shared.txt");
            while (matches.hasMoreElements()) {
                try (InputStream in = matches.nextElement().openStream()) {
                    System.out.print((char) in.read());
                }
            }
            System.out.println();
            System.out.println(loader.findResource("missing.txt") == null);
            try (InputStream in = loader.getResourceAsStream("unique.txt")) {
                System.out.println(in == null ? -1 : in.read());
            }
            Class<?> type = Class.forName("plugin.Message", true, loader);
            System.out.println(type.getClassLoader() == loader);
            Class<?> versioned = Class.forName("plugin.Versioned", true, loader);
            System.out.println(versioned.getClassLoader() == loader);
            URL directory = new URL(args[0] + "loose%20classes/");
            checkDirectory(loader, directory);
            System.out.println(loader.getURLs().length);
            try (URLClassLoader direct = new URLClassLoader(new URL[]{directory}, null)) {
                checkDirectory(direct, directory);
                System.out.println(direct.findResource("../outside.txt") == null);
                System.out.println(direct.findResource("/shared.txt") == null);
                System.out.println(direct.findResource("missing.txt") == null);
                try (InputStream owned = direct.getResourceAsStream("shared.txt");
                     InputStream independent = direct.findResource("shared.txt").openStream()) {
                    direct.close();
                    try {
                        System.out.println(owned.read());
                    } catch (IOException expected) {
                        System.out.println("closed");
                    }
                    System.out.println(independent.read());
                    System.out.println(direct.findResource("shared.txt") == null);
                }
            }
        }
    }

    private static void checkDirectory(URLClassLoader loader, URL directory) throws Exception {
        URL resource = loader.findResource("loose/../data %20#?.txt");
        System.out.println(resource == null ? "missing" : resource.getProtocol());
        if (resource != null) {
            try (InputStream in = resource.openStream()) {
                System.out.println(in.read());
            }
        }
        Class<?> entry = Class.forName("loose.Entry", true, loader);
        System.out.println(entry.getClassLoader() == loader);
        System.out.println(entry.getProtectionDomain().getCodeSource().getLocation().equals(directory));
        try (InputStream in = loader.getResourceAsStream("loose/Entry.class")) {
            System.out.println(in.read());
        }
    }
}
