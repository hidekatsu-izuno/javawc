import java.io.IOException;
import java.net.*;

public class UrlLoaderClassHandlerProbe {
    public static class Payload {}

    static class Handler extends URLStreamHandler {
        protected void parseURL(URL url, String spec, int start, int end) {
            System.out.println("parse " + spec.substring(start, end));
            super.parseURL(url, spec, start, end);
        }
        protected URLConnection openConnection(URL url) throws IOException {
            throw new AssertionError("class definition reopened the resource URL");
        }
    }

    static class Child extends URLClassLoader {
        Child(URL root) {
            super(new URL[] {root}, null, name -> new Handler());
        }
        Class<?> read() throws ClassNotFoundException {
            return findClass("UrlLoaderClassHandlerProbe$Payload");
        }
    }

    public static void main(String[] args) throws Exception {
        URL self = UrlLoaderClassHandlerProbe.class.getResource("UrlLoaderClassHandlerProbe.class");
        URL root = ((JarURLConnection) self.openConnection()).getJarFileURL();
        try (Child child = new Child(root)) {
            Class<?> type = child.read();
            System.out.println(type.getName());
            System.out.println(type.getClassLoader() == child);
            System.out.println(type != Payload.class);
        }
    }
}
