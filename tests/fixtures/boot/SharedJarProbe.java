import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.util.Enumeration;
import java.util.jar.JarFile;

public class SharedJarProbe {
    public static void main(String[] args) throws Exception {
        ClassLoader loader = SharedJarProbe.class.getClassLoader();
        Enumeration<URL> resources = loader.getResources("shared.bin");
        int views = 0;
        while (resources.hasMoreElements()) {
            URL url = resources.nextElement();
            JarURLConnection connection = (JarURLConnection) url.openConnection();
            connection.setUseCaches(false);
            try (JarFile jar = connection.getJarFile();
                 InputStream a = jar.getInputStream(jar.getJarEntry("shared.bin"));
                 InputStream b = jar.getInputStream(jar.getJarEntry("shared.bin"))) {
                System.out.println(a.read() + " " + a.read() + " " + b.read());
            }
            views++;
        }
        System.out.println(views);
        System.out.println(SharedCode.result());
    }
}
