import java.io.IOException;
import java.io.InputStream;
import java.net.URL;

public class ManifestFragmentProbe {
    public static void main(String[] args) throws Exception {
        try {
            System.out.println(Class.forName("FragmentLibrary").getName());
        } catch (ClassNotFoundException ex) {
            System.out.println(ex.getClass().getName());
        }
        ClassLoader loader = ManifestFragmentProbe.class.getClassLoader();
        for (String name : new String[] {"library.txt", "directory.txt", "plain.txt"}) {
            URL url = loader.getResource(name);
            System.out.println(name + " found=" + (url != null));
            if (url != null) {
                try (InputStream in = url.openStream()) {
                    System.out.println(in.read());
                } catch (IOException ex) {
                    System.out.println(ex.getClass().getName());
                }
            }
            try (InputStream in = loader.getResourceAsStream(name)) {
                System.out.println(in == null ? -1 : in.read());
            }
        }
    }
}

class FragmentLibrary {}
