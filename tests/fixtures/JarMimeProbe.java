import java.io.InputStream;
import java.net.FileNameMap;
import java.net.URL;
import java.net.URLConnection;

public class JarMimeProbe {
    static class Types implements FileNameMap {
        public String getContentTypeFor(String name) {
            System.out.println("lookup=" + name);
            return name == null ? "null-name" : name.endsWith(".bin") ? "application/probe" : null;
        }
    }

    static URL resource(String name) {
        return JarMimeProbe.class.getResource("/data/" + name);
    }

    public static void main(String[] args) throws Exception {
        FileNameMap defaults = URLConnection.getFileNameMap();
        System.out.println(defaults.getClass().getName());
        System.out.println(defaults == URLConnection.getFileNameMap());
        System.out.println(defaults.getContentTypeFor("hello.TXT#anchor"));
        URLConnection before = resource("probe.bin").openConnection();
        System.out.println(before.getContentType());
        Types types = new Types();
        URLConnection.setFileNameMap(types);
        System.out.println(types == URLConnection.getFileNameMap());
        System.out.println(URLConnection.guessContentTypeFromName(null));
        System.out.println(URLConnection.guessContentTypeFromName("hello.bin"));
        System.out.println(before.getContentType());
        for (String name : new String[]{"probe.bin", "image.bin", "page.bin", "unknown.xyzabc"}) {
            URLConnection c = resource(name).openConnection();
            c.setUseCaches(false);
            String type = c.getContentType();
            System.out.println(type + " " + (type == c.getContentType()));
            try (InputStream in = c.getInputStream()) {
                System.out.println(in.read());
            }
        }
        URL missing = new URL(resource("probe.bin"), "missing.bin");
        System.out.println(missing.openConnection().getContentType());
        URLConnection.setFileNameMap(null);
        try { System.out.println(URLConnection.guessContentTypeFromName("hello.txt")); }
        catch (NullPointerException e) { System.out.println("no map"); }
        System.out.println(URLConnection.getFileNameMap() == defaults);
        URLConnection.setFileNameMap(name -> name.endsWith(".spec")
                ? "application/spec" : defaults.getContentTypeFor(name));
        System.out.println(URLConnection.guessContentTypeFromName("data.spec"));
        System.out.println(URLConnection.guessContentTypeFromName("data.txt"));
        URLConnection.setFileNameMap(defaults);
        System.out.println(URLConnection.guessContentTypeFromName("hello.bin"));
    }
}
