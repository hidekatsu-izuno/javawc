import java.io.InputStream;
import java.net.URL;
import java.net.JarURLConnection;
import java.util.jar.JarFile;
import java.util.jar.JarEntry;
import java.util.Enumeration;

public class ResourceOrderProbe {
    static int read(URL url) throws Exception {
        try (InputStream input = url.openStream()) {
            return input.read();
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println("class=" + Shadow.value());
        ClassLoader loader = ResourceOrderProbe.class.getClassLoader();
        for (String key : new String[]{"marker.txt", "shared.txt", "only.txt", "folder", "folder/", "folder/file.txt"}) {
            URL first = loader.getResource(key);
            System.out.println(key + "=" + (first == null ? -2 : read(first)));
            Enumeration<URL> resources = loader.getResources(key);
            while (resources.hasMoreElements()) {
                URL url = resources.nextElement();
                System.out.println("entry=" + read(url));
                if (key.equals("shared.txt")) {
                    JarURLConnection connection = (JarURLConnection) url.openConnection();
                    JarFile jar = connection.getJarFile();
                    JarEntry entry = jar.getJarEntry(key);
                    try (InputStream stream = jar.getInputStream(entry)) {
                        System.out.println("jar=" + entry.getMethod() + "/" + stream.read());
                    }
                    System.out.println("url=" + connection.getJarEntry().getMethod());
                    JarEntry[] saved = new JarEntry[2];
                    int count = 0;
                    Enumeration<JarEntry> all = jar.entries();
                    while (all.hasMoreElements()) {
                        JarEntry item = all.nextElement();
                        if (key.equals(item.getName())) {
                            saved[count++] = item;
                            try (InputStream stream = jar.getInputStream(item)) {
                                System.out.println("physical=" + item.getMethod() + "/" + stream.read());
                            }
                        }
                    }
                    for (JarEntry item : saved) {
                        try (InputStream stream = jar.getInputStream(item)) {
                            System.out.println("saved=" + item.getMethod() + "/" + stream.read());
                        }
                        try (InputStream stream = jar.getInputStream(new JarEntry(item))) {
                            System.out.println("copy=" + stream.read());
                        }
                    }
                }
            }
            System.out.println("count=" + loader.resources(key).count());
        }
    }
}
