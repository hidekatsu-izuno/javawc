import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;

public class JarEntryNameProbe {
    public static void main(String[] args) throws Exception {
        ClassLoader loader = JarEntryNameProbe.class.getClassLoader();
        for (String name : args) {
            URL u = loader.getResource(name);
            if (u == null) throw new AssertionError(name);
            String address = u.toExternalForm();
            System.out.println(address.substring(address.indexOf("!/") + 2));
            System.out.println(u.equals(JarEntryNameProbe.class.getResource("/" + name)));
            try {
                URL copy = new URL(address);
                JarURLConnection c = (JarURLConnection) copy.openConnection();
                System.out.println(c.getEntryName().equals(name) + "/" + copy.equals(u));
                try (InputStream in = copy.openStream()) { System.out.println(in.read()); }
            } catch (IllegalArgumentException e) { System.out.println(e); }
            try (InputStream in = loader.getResourceAsStream(name)) {
                System.out.println(in == null ? -1 : in.read());
            } catch (IllegalArgumentException e) { System.out.println(e); }
            try (InputStream in = JarEntryNameProbe.class.getResourceAsStream("/" + name)) {
                System.out.println(in == null ? -1 : in.read());
            } catch (IllegalArgumentException e) { System.out.println(e); }
            try (InputStream in = ClassLoader.getSystemResourceAsStream(name)) {
                System.out.println(in == null ? -1 : in.read());
            } catch (IllegalArgumentException e) { System.out.println(e); }
        }
    }
}
