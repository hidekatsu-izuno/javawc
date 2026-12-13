import java.io.*;
import java.net.*;
import java.util.Enumeration;

public class SelfLoaderProbe {
    public static class Sibling {}
    public static class Payload {
        static {
            ClassLoader loader = Payload.class.getClassLoader();
            System.out.println(loader.getClass().getName());
            try (InputStream stream = loader.getResourceAsStream("marker.txt")) {
                System.out.println(stream == null ? -1 : stream.read());
                Enumeration<URL> resources = loader.getResources("marker.txt");
                System.out.println(resources.hasMoreElements());
                URL resource = resources.nextElement();
                System.out.println(resource.getProtocol());
                System.out.println(resource.getPath().endsWith("!/marker.txt"));
                System.out.println(resource.getFile().endsWith("!/marker.txt"));
                System.out.println(resource.toExternalForm().endsWith("!/marker.txt"));
                System.out.println(resource.toString().endsWith("!/marker.txt"));
                try (InputStream input = resource.openStream()) {
                    System.out.println(input.read());
                }
                URL direct = loader.getResource("marker.txt");
                URLConnection connection = direct.openConnection();
                connection.connect();
                System.out.println(connection.getURL() == direct);
                System.out.println(connection.getContentLength());
                System.out.println(connection.getContentLengthLong());
                try (InputStream input = connection.getInputStream()) {
                    System.out.println(input.read());
                }
                System.out.println(resources.hasMoreElements());
                System.out.println(loader.loadClass("SelfLoaderProbe$Sibling").getClassLoader() == loader);
            } catch (Exception e) { throw new ExceptionInInitializerError(e); }
            System.out.println(Payload.class.getResource("marker.txt") != null);
        }
    }

    public static void main(String[] args) throws Exception {
        URL root = new URL(SelfLoaderProbe.class.getResource("SelfLoaderProbe.class"), "./");
        try (URLClassLoader loader = new URLClassLoader(new URL[] {root}, null)) {
            Class<?> type = Class.forName("SelfLoaderProbe$Payload", true, loader);
            System.out.println(type.getClassLoader() == loader);
        }
    }
}
