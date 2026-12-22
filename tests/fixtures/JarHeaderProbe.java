import java.net.JarURLConnection;
import java.net.URL;

public class JarHeaderProbe {
    private static void dates(JarURLConnection connection) {
        System.out.println("date " + connection.getHeaderField("LaSt-MoDiFiEd") + " "
                + connection.getLastModified() + " "
                + connection.getHeaderFieldDate("last-modified", -1));
    }

    private static void check(URL member) throws Exception {
        URL root = new URL(member, "/");
        long size = root.openConnection().getContentLengthLong();
        if (size <= 3) throw new AssertionError("invalid archive length");
        for (URL url : new URL[]{member, root, new URL(member, "missing.txt")}) {
            JarURLConnection connection = (JarURLConnection) url.openConnection();
            dates(connection);
            String length = connection.getHeaderField("ConTent-Length");
            if (!Long.toString(size).equals(length)) throw new AssertionError("archive length=" + length);
            System.out.println(connection.getEntryName() + " " + connection.getHeaderField("Content-Type")
                    + " " + connection.getHeaderField("no-such-header")
                    + " " + connection.getHeaderField(null));
            System.out.println(connection.getHeaderFieldLong("content-length", -1) == size);
            if (url == member) {
                System.out.println(connection.getContentType() + " " + connection.getContentLengthLong());
                try (java.io.InputStream input = connection.getInputStream()) {
                    System.out.println(input.read());
                }
            }
        }
    }

    public static void main(String[] args) throws Exception {
        check(ClassLoader.getSystemResource("data/message.txt"));
        check(new URL("jar:" + args[0] + "!/data/message.txt"));
        check(new URL("jar:" + args[1] + "!/data/message.txt"));
        java.util.Enumeration<URL> resources = ClassLoader.getSystemResources("shared.txt");
        int count = 0;
        while (resources.hasMoreElements()) {
            dates((JarURLConnection) resources.nextElement().openConnection());
            count++;
        }
        if (count != 2) throw new AssertionError("expected two library origins");
    }
}
