import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.net.URLClassLoader;

public class LoaderFileCloseProbe {
    static class Local extends URLClassLoader {
        Local(URL root) { super(new URL[] {root}, null); }
        public URL getResource(String name) {
            try {
                if (name.equals("live")) return new URL("file:live.txt");
            } catch (IOException e) {
                throw new AssertionError(e);
            }
            return super.getResource(name);
        }
    }

    static void read(InputStream stream) {
        try {
            System.out.println(stream.read());
        } catch (IOException e) {
            System.out.println("closed");
        }
    }

    public static void main(String[] args) throws Exception {
        URL root = ClassLoader.getSystemResource("config/");
        Local loader = new Local(root);
        try (InputStream file = loader.getResourceAsStream("value.txt");
             InputStream live = loader.getResourceAsStream("live");
             InputStream external = loader.getResource("value.txt").openStream();
             InputStream sibling = ClassLoader.getSystemResourceAsStream("config/value.txt")) {
            for (InputStream stream : new InputStream[]{file, live, external, sibling}) {
                System.out.println(stream.markSupported());
                stream.mark(8);
                read(stream);
                stream.reset();
                System.out.println(stream.available());
            }
            loader.close();
            read(file);
            read(live);
            read(external);
            read(sibling);
            loader.close();
        }
    }
}
