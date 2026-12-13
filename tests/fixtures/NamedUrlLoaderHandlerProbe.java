import java.net.*;

public class NamedUrlLoaderHandlerProbe {
    public static void main(String[] args) throws Exception {
        URL self = NamedUrlLoaderHandlerProbe.class.getResource("NamedUrlLoaderHandlerProbe.class");
        URL root = ((JarURLConnection) self.openConnection()).getJarFileURL();
        URL[] urls = {root};
        try (URLClassLoader loader = new URLClassLoader("library", urls, null, protocol -> {
            System.out.println(protocol);
            return null;
        })) {
            System.out.println(loader.getName());
            System.out.println(loader.getParent() == null);
            urls[0] = null;
            System.out.println(loader.getURLs()[0] == root);
            System.out.println(loader.findResource("META-INF/MANIFEST.MF").getProtocol());
        }
        try {
            new URLClassLoader("invalid", urls, null, protocol -> {
                throw new AssertionError("factory ran before URL validation");
            });
        } catch (NullPointerException expected) {
            System.out.println("null entry");
        }
        try {
            new URLClassLoader("empty", new URL[0], null, protocol -> {
                throw new IllegalStateException(protocol);
            });
        } catch (IllegalStateException expected) {
            System.out.println("failure " + expected.getMessage());
        }
    }
}
