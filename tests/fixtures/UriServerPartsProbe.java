import java.net.URI;
import java.net.URISyntaxException;

public class UriServerPartsProbe {
    private static void verify(String scheme, String user, String host, int port,
                               String path, String query, String fragment) {
        try {
            describe(new URI(scheme, user, host, port, path, query, fragment));
        } catch (URISyntaxException error) {
            describe(error);
        }
    }

    private static void verifySpecific(String scheme, String part, String fragment) {
        try {
            describe(new URI(scheme, part, fragment));
        } catch (URISyntaxException error) {
            describe(error);
        }
    }

    private static void describe(URI uri) throws URISyntaxException {
        URI reparsed = new URI(uri.toString());
        System.out.println(uri + " | " + uri.getHost() + " | " + uri.getPort());
        System.out.println(uri.getRawUserInfo() + " | " + uri.getRawPath()
                + " | " + uri.getRawQuery() + " | " + uri.getRawFragment());
        System.out.println(uri.getAuthority() + " | " + uri.getSchemeSpecificPart()
                + " | " + uri.getQuery() + " | " + uri.getFragment());
        System.out.println(uri.equals(reparsed) + " | " + uri.hashCode() + " | "
                + uri.toASCIIString());
    }

    private static void describe(URISyntaxException error) {
        System.out.println(error.getReason() + " | " + error.getIndex() + " | "
                + error.getInput());
    }

    public static void main(String[] args) throws Exception {
        verify("https", "a@b:/?é %", "Example.COM", 443, "/a b/%2F[]😀",
                "a?=//x#[] %", "f#/[] %");
        verify("http", null, "2001:db8::1", 8080, "/中", null, null);
        verify("http", null, "[fe80::1%eth0]", 0, "/", null, null);
        verify("http", null, "fe80::1%25eth0", -1, "/", "a[x% y]", "b[x% y]");
        verify("http", null, "127.000.0.1", -1, "/", null, null);
        verify("http", null, "[::ffff:127.000.0.1]", -1, "/", null, null);
        verify(null, "ignored", null, 99, "relative p", null, null);
        verify("urn", null, null, -1, null, "a=%", null);
        verify("a", null, null, -1, "relative", null, null);
        verify("https", null, "example", -1, "relative", null, null);
        verify(null, null, "example", -1, "relative", null, null);
        verify(null, null, "", -1, "/p", null, null);
        for (String host : new String[] {"bad_host", "bad host", "éxample", "other.123",
                "-example", "example-", "", "[foobar]", "[::1", "[::1]oops",
                "[fe80::1%]", "[fe80::1%bad zone]", "127.000.0.1.", "192.0.2.257"}) {
            verify("https", null, host, 0, "/", null, null);
        }
        verify("https", null, "example", -2, "/", null, null);
        verify("https", null, "example", 65536, "/", null, null);
        verify("ht tp", null, "example", 80, "/", null, null);
        verify("https", "a b", "example", 8080, "/ü\u00a0\u0085", null, null);

        URI host = new URI("https", "Example.NET", "/a[b]/c d", "a%b");
        System.out.println(host + " | " + host.getHost() + " | " + host.getPort()
                + " | " + host.getPath() + " | " + host.getFragment());
        try {
            new URI("https", "bad_host", "/", null);
        } catch (URISyntaxException error) {
            System.out.println(error.getReason() + " | " + error.getIndex());
        }
        System.out.println(URI.class.getConstructor(String.class, String.class, String.class,
                String.class).getExceptionTypes()[0].getName());
        System.out.println(URI.class.getConstructor(String.class, String.class, String.class,
                int.class, String.class, String.class, String.class)
                .getExceptionTypes()[0].getName());

        verifySpecific("mailto", "support+qa@example.org?subject=A B#literal%", "f #");
        verifySpecific("https", "//host.example/a b?q=%text", "f");
        verifySpecific("https", "//registry:invalid/p", null);
        verifySpecific("http", "//[fe80::1%25eth0]:9/p x?q=%", null);
        verifySpecific("http", "//[::1", null);
        verifySpecific("http", "//[foo]/p", null);
        verifySpecific("http", "//[foo]/p:q", null);
        verifySpecific("https", "//host.example/p[x]", null);
        verifySpecific(null, "path with space?q=a#b", "");
        verifySpecific(null, null, null);
        verifySpecific("https", null, "#");
        verifySpecific("", "//host", null);
        verifySpecific("a b", "specific", null);
        verifySpecific("http", "//bad host/p", null);
        verifySpecific("http", "//[]:9/", "aside");
        System.out.println(URI.class.getConstructor(String.class, String.class, String.class)
                .getExceptionTypes()[0].getName());
    }
}
