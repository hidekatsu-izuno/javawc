import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;

public class JarRangeProbe {
    public static void main(String[] args) throws Exception {
        URL resource = JarRangeProbe.class.getResource("/data.bin");
        JarURLConnection connection = (JarURLConnection) resource.openConnection();
        connection.setUseCaches(false);
        try (JarFile archive = connection.getJarFile()) {
            JarEntry entry = archive.getJarEntry("data.bin");
            long length = entry.getSize();
            System.out.println(length);
            try (InputStream first = archive.getInputStream(entry);
                 InputStream second = archive.getInputStream(entry)) {
                System.out.println(first.read());
                System.out.println(second.skip(length - 1));
                System.out.println(second.read());
                System.out.println(second.read());
                System.out.println(first.read());
            }
            try (InputStream tail = archive.getInputStream(archive.getJarEntry("tail.txt"))) {
                System.out.println(tail.read());
            }
        }
    }
}
