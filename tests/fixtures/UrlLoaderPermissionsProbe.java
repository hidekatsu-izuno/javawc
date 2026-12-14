import java.io.FilePermission;
import java.io.IOException;
import java.net.SocketPermission;
import java.net.URL;
import java.net.URLClassLoader;
import java.net.URLConnection;
import java.net.URLStreamHandler;
import java.security.CodeSource;
import java.security.Permission;
import java.security.PermissionCollection;
import java.security.cert.Certificate;
import java.util.Enumeration;

@SuppressWarnings("deprecation")
public class UrlLoaderPermissionsProbe extends URLClassLoader {
    private UrlLoaderPermissionsProbe() {
        super(new URL[0]);
    }

    private static CodeSource source(URL url) {
        return new CodeSource(url, (Certificate[]) null);
    }

    private void show(CodeSource source) {
        try {
            PermissionCollection grants = getPermissions(source);
            System.out.println("fresh " + (grants != getPermissions(source)) + " writable " + !grants.isReadOnly());
            Enumeration<Permission> elements = grants.elements();
            while (elements.hasMoreElements()) {
                Permission p = elements.nextElement();
                System.out.println(p.getClass().getName() + " " + p.getName() + " " + p.getActions());
                if (p instanceof FilePermission) {
                    System.out.println(grants.implies(new FilePermission("/tmp/app files+a/sub/file", "read")));
                } else if (p instanceof SocketPermission) {
                    System.out.println(grants.implies(new SocketPermission(p.getName() + ":443", "connect")));
                    System.out.println(grants.implies(new SocketPermission(p.getName() + ":443", "listen")));
                }
            }
        } catch (NullPointerException ex) {
            System.out.println("null");
        }
    }

    private static final class Handler extends URLStreamHandler {
        int opens;
        protected URLConnection openConnection(URL url) throws IOException {
            opens++;
            if (url.getPath().equals("/error")) throw new IOException("offline");
            return new URLConnection(url) {
                public void connect() { throw new AssertionError("must not connect"); }
                public Permission getPermission() { return new RuntimePermission("probe"); }
            };
        }
    }

    public static void main(String[] args) throws Exception {
        try (UrlLoaderPermissionsProbe probe = new UrlLoaderPermissionsProbe()) {
            probe.show(null);
            probe.show(source(null));
            for (String location : new String[]{
                    "file:/tmp/a.jar", "file:/tmp/app%20files+a/", "file:/abc%2F",
                    "file:/lib/demo.jar?test=x#foo", "file:/",
                    "jar:file:/tmp/example%20name.jar!/", "http://example.invalid:80/test/",
                    "https://host.invalid:9090/index", "jar:https://host.invalid/a.jar!/"
            }) {
                System.out.println(location);
                URL url = new URL(location);
                Permission direct = url.openConnection().getPermission();
                System.out.println(direct.getClass().getName() + " " + direct.getName() + " " + direct.getActions());
                probe.show(source(url));
            }
            Handler handler = new Handler();
            probe.show(source(new URL(null, "custom:/resource", handler)));
            probe.show(source(new URL(null, "custom://example.invalid/error", handler)));
            System.out.println("handler opens " + handler.opens);
        }
    }
}
