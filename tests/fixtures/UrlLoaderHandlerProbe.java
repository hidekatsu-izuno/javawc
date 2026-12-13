import java.io.*;
import java.net.*;
import java.util.Enumeration;

public class UrlLoaderHandlerProbe {
    static boolean reject;

    static class Factory implements URLStreamHandlerFactory {
        final boolean custom;
        int calls;
        Factory(boolean custom) { this.custom = custom; }
        public URLStreamHandler createURLStreamHandler(String protocol) {
            System.out.println("factory " + protocol + " " + ++calls);
            return custom ? new Handler() : null;
        }
    }

    static class Handler extends URLStreamHandler {
        protected void parseURL(URL url, String spec, int start, int end) {
            System.out.println("parse " + spec.substring(start, end));
            if (reject) throw new IllegalArgumentException("rejected");
            super.parseURL(url, spec, start, end);
        }
        protected URLConnection openConnection(URL url) throws IOException {
            System.out.println("open " + url.getProtocol() + " " + url.getFile().endsWith("!/META-INF/MANIFEST.MF"));
            return new URL(url.toExternalForm()).openConnection();
        }
    }

    static void exercise(URLClassLoader loader) throws Exception {
        String name = "META-INF/MANIFEST.MF";
        System.out.println(loader.getParent() == null);
        System.out.println(loader.findResource("missing.txt") == null);
        URL resource = loader.findResource(name);
        System.out.println(resource.getFile().endsWith("!/" + name));
        try (InputStream in = resource.openStream()) { System.out.println(in.read()); }
        Enumeration<URL> urls = loader.findResources(name);
        System.out.println(urls.hasMoreElements());
        System.out.println(urls.nextElement().getProtocol());
        System.out.println(urls.hasMoreElements());
        try (InputStream in = loader.getResourceAsStream(name)) { System.out.println(in.read()); }
        loader.close();
        System.out.println(loader.findResource(name) == null);
    }

    public static void main(String[] args) throws Exception {
        URL self = UrlLoaderHandlerProbe.class.getResource("UrlLoaderHandlerProbe.class");
        URL root = ((JarURLConnection) self.openConnection()).getJarFileURL();
        URL[] urls = {root};
        for (boolean custom : new boolean[] {false, true}) {
            Factory factory = new Factory(custom);
            try (URLClassLoader loader = new URLClassLoader(urls, null, factory)) {
                System.out.println("constructed " + factory.calls);
                exercise(loader);
                System.out.println("done " + factory.calls);
            }
        }
        try (URLClassLoader loader = new URLClassLoader(urls, null, new Factory(true))) {
            reject = true;
            System.out.println(loader.findResource("META-INF/MANIFEST.MF") == null);
            System.out.println(!loader.findResources("META-INF/MANIFEST.MF").hasMoreElements());
            reject = false;
        }
        try (URLClassLoader loader = new URLClassLoader(urls, null, null)) {
            exercise(loader);
        }
        try {
            new URLClassLoader(null, null, new Factory(true));
        } catch (NullPointerException expected) { System.out.println("null path"); }
    }
}
