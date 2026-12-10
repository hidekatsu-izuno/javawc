import java.io.FileNotFoundException;
import java.io.InputStream;
import java.net.MalformedURLException;
import java.net.URI;
import java.net.URL;

public final class UrlStreamProbe {
    public static void main(String[] args) throws Exception {
        if (args.length != 0) {
            if (args[0].equals("http")) {
                System.out.println("body=" + data(new URL(args[1] + "/direct").openStream()));
                System.out.println("redirect=" + data(new URL(args[1] + "/redirect").openStream()));
                failure(args[1] + "/missing");
                failure(args[1] + "/error");
            } else {
                URL file = new URL(args[1]);
                System.out.println("file=" + data(file.openStream()) + "/" + (file.getQuery() == null));
                failure(args[1] + ".missing");
            }
            return;
        }
        URL url = new URL(" URL:HTTP://user:pw@Example.Test:80/a/../x p?q#ref ");
        System.out.println("components=" + url + "/" + url.getProtocol() + "/" + url.getAuthority()
            + "/" + url.getHost() + "/" + url.getPort() + "/" + url.getDefaultPort() + "/" + url.getUserInfo());
        System.out.println("paths=" + url.getPath() + "/" + url.getFile() + "/" + url.getQuery() + "/" + url.getRef());
        URL file = new URL("file:///some/a%20b");
        System.out.println("file-components=" + file + "/" + file.getAuthority().isEmpty() + "/" + file.getDefaultPort());
        URL converted = URI.create("https://[::1]:321/a%20b?q#ref").toURL();
        System.out.println("uri=" + converted.getHost() + "/" + converted.getPort() + "/" + converted.getDefaultPort()
            + "/" + converted.toURI());
        malformed("relative/path");
        malformed("bad://host");
        malformed("http://[bad]/path");
        malformed("http://host:bad/path");
        malformed("jar:file:/tmp/x.jar");
        malformed(null);
        URL resource = UrlStreamProbe.class.getResource("/url-probe.txt");
        System.out.println("embedded=" + data(resource.openStream()) + "/"
            + data(resource.toURI().toURL().openStream()) + "/"
            + data(new URL(resource.toString()).openStream()));
    }

    private static void malformed(String value) throws Exception {
        try {
            new URL(value);
            System.out.println("valid");
        } catch (MalformedURLException error) {
            System.out.println("invalid=" + error.getMessage());
        }
    }

    private static void failure(String name) throws Exception {
        try {
            data(new URL(name).openStream());
            System.out.println("open=success");
        } catch (FileNotFoundException error) {
            System.out.println("open=FileNotFoundException");
        } catch (java.io.IOException error) {
            System.out.println("open=" + error.getClass().getSimpleName() + "/" + error.getMessage());
        }
    }

    private static String data(InputStream stream) throws Exception {
        try (InputStream body = stream) {
            StringBuilder text = new StringBuilder();
            for (int ch; (ch = body.read()) >= 0; ) {
                text.append((char) ch);
            }
            return text.toString();
        }
    }
}
