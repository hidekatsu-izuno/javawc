import java.net.URI;
import java.net.URISyntaxException;
import java.nio.file.*;
import java.util.Collections;

public final class FileUriProbe {
    static void print(URI uri) {
        System.out.println(uri.getScheme() + " " + uri.getRawAuthority()
            + " " + uri.getUserInfo() + " " + uri.getHost() + " " + uri.getPort());
        System.out.println(uri.isAbsolute() + " " + uri.isOpaque()
            + " " + uri.getRawPath() + " " + uri.getPath() + " " + uri.getQuery()
            + " " + uri.getFragment() + " " + uri.getSchemeSpecificPart());
    }

    public static void main(String[] args) throws URISyntaxException {
        print(new URI("https://user%20one@example.com:8080/a%20b?q=x%2Fy#hi%20you"));
        print(URI.create("../data/%CE%BB?q=x#fragment"));
        print(new URI("urn:example:a%20b"));
        URI plain = new URI("http://example.com/café");
        System.out.println(plain.toString() + " " + plain.toASCIIString());
        try { new URI("file:///bad name"); }
        catch (URISyntaxException ex) {
            System.out.println(ex.getReason() + " " + ex.getIndex() + " " + ex.getInput());
        }
        try { URI.create("file:///bad%q0"); }
        catch (IllegalArgumentException ex) {
            System.out.println(ex.getCause().getClass().getName() + " " + ex.getMessage());
        }
        System.out.println(FileSystems.getFileSystem(URI.create("FILE:///")) == FileSystems.getDefault());
        System.out.println(FileSystems.getFileSystem(URI.create("javawc-test:any")) == FileSystems.getDefault());
        System.out.println(Paths.get(URI.create("javawc-test:any")));
        Path path = Paths.get(URI.create("file:///__javawc_probe__/hello%20%C3%A9"));
        System.out.println(path + " " + path.toUri());
        System.out.println(Paths.get("file % literal").toUri().getRawPath().endsWith("/file%20%25%20literal"));
        try { Paths.get(URI.create("a/relative")); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        try { Paths.get(URI.create("file://remote/path")); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        try { Paths.get(URI.create("file:///path?q=1")); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        try { FileSystems.getFileSystem(URI.create("file:///path")); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        try { FileSystems.getFileSystem(URI.create("a/relative")); }
        catch (RuntimeException ex) { System.out.println(ex.getClass().getName() + " " + ex.getMessage()); }
        try { FileSystems.getFileSystem(URI.create("unavailable:any")); }
        catch (ProviderNotFoundException ex) { System.out.println(ex.getMessage()); }
        try { FileSystems.newFileSystem(URI.create("file:///"), Collections.emptyMap()); }
        catch (FileSystemAlreadyExistsException ex) { System.out.println(ex.getClass().getName()); }
        catch (java.io.IOException ex) { throw new AssertionError(ex); }
        try { FileSystems.newFileSystem(URI.create("javawc-test:any"), Collections.emptyMap()); }
        catch (ProviderNotFoundException | UnsupportedOperationException ex) { System.out.println(ex.getClass().getName() + " " + ex.getMessage()); }
        catch (java.io.IOException ex) { throw new AssertionError(ex); }
    }
}
