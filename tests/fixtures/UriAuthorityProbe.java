import java.net.URI;
import java.net.URISyntaxException;

public class UriAuthorityProbe {
    static void failure(URISyntaxException e) {
        System.out.println(e.getInput() + "|" + e.getReason() + "|" + e.getIndex());
    }

    static void check(URI uri) {
        System.out.println(uri + "|" + uri.getRawAuthority() + "|" + uri.getAuthority()
                + "|" + uri.getHost() + "|" + uri.getPort() + "|" + uri.getUserInfo());
        try {
            System.out.println(uri.parseServerAuthority() == uri);
        } catch (URISyntaxException e) {
            failure(e);
        }
    }

    public static void main(String[] args) throws Exception {
        for (String authority : new String[] {
                null, "", "host", "name:pass@host:0080", "[::1]:443", "[fe80::1%eth0]",
                "bad_host", "a b", "a/b?c#d", "a%2Fb", "h:xyz", "h:999999999999",
                "host:", "user@", "a..b", "host-", "a.123", "127.0.0.1", "é@bad_host",
                "😀@host:notaport", "user@@host", "bad[", "[::1", "[::1]:abc"
        }) {
            try {
                check(new URI("https", authority, "/a b/é%2F", "q=?/#", "x y"));
            } catch (URISyntaxException e) {
                failure(e);
            }
        }
        for (String text : new String[] {
                "https://bad[/", "https://[::1", "http://user@[::1]:x/",
                "https://bad host/", "https://[fe80::1%]/"
        }) {
            try {
                check(new URI(text));
            } catch (URISyntaxException e) {
                failure(e);
            }
            try {
                check(URI.create(text));
            } catch (IllegalArgumentException e) {
                failure((URISyntaxException) e.getCause());
            }
        }
        check(new URI(null, "host", "/x", null, null));
        check(new URI(null, null, "relative", null, null));
        check(URI.create("mailto:a@b"));
        check(URI.create("https://user@bad_name/a/../b").normalize());
        check(URI.create("https://host/path").resolve("//bad_name/q"));
        try {
            check(new URI("https", "host", "relative", null, null));
        } catch (URISyntaxException e) {
            failure(e);
        }
        System.out.println(URI.class.getMethod("parseServerAuthority").getExceptionTypes()[0].getName());
        System.out.println(URI.class.getConstructor(String.class, String.class, String.class,
                String.class, String.class).getExceptionTypes()[0].getName());
    }
}
