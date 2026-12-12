import java.net.JarURLConnection;
import java.net.URL;
import java.util.Enumeration;

public class DirectoryResourceProbe {
    public static void main(String[] args) throws Exception {
        ClassLoader loader = DirectoryResourceProbe.class.getClassLoader();
        for (String name : new String[] {"pkg", "pkg/", "pkg/sub/", "pkg/sub", "missing/",
                                         "implicit", "implicit/", "both", "both/", "only", "only/",
                                         "same", "same/", "only/entry", "", "empty", "empty/",
                                         "META-INF/versions/11/only", "META-INF/versions/11/only/",
                                         "META-INF/versions/11/only/entry", "choice.txt",
                                         "META-INF/versions/11/choice.txt", "META-INF/versions/26/choice.txt",
                                         "META-INF/versions/011/choice.txt", "META-INF/versions/11/META-INF/hidden",
                                         "META-INF/hidden"}) {
            System.out.println("query [" + name + "]");
            Enumeration<URL> resources = loader.getResources(name);
            while (resources.hasMoreElements()) {
                URL url = resources.nextElement();
                JarURLConnection connection = (JarURLConnection) url.openConnection();
                System.out.println(connection.getEntryName() + " " + connection.getJarEntry().isDirectory());
                try (java.io.InputStream input = url.openStream()) {
                    System.out.println(input.read());
                }
            }
        }
    }
}
