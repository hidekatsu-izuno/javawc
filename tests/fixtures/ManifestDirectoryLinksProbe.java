import java.io.InputStream;
import java.net.URL;

public class ManifestDirectoryLinksProbe {
    public static void main(String[] args) throws Exception {
        System.out.println(LinkedLibrary.value());
        ClassLoader loader = ManifestDirectoryLinksProbe.class.getClassLoader();
        // A deployment must not include files outside the directory root
        // or expand an alias that points back to an ancestor.
        if (args.length != 0 && (loader.getResource("external.txt") != null
                || loader.getResource("alias/back/data/value.txt") != null)) {
            throw new AssertionError("unexpected resource outside the deployment");
        }
        for (String name : new String[] {
            "data/value.txt", "alias/value.txt", "second/value.txt", "chain.txt",
            "alias/next.txt", "alias/missing", "alias/"
        }) {
            URL url = loader.getResource(name);
            System.out.println(name);
            if (url != null) {
                System.out.println(url.getPath().endsWith("/" + name));
                try (InputStream stream = url.openStream()) {
                    for (int c; (c = stream.read()) != -1;) System.out.print((char)c);
                    System.out.println();
                }
            }
        }
    }
}

final class LinkedLibrary {
    static int value() { return 42; }
}
