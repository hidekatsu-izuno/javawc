import java.net.URI;

public class UriResolutionProbe {
    static String describe(URI u) {
        return u.toString() + " | " + u.getRawAuthority() + " | " + u.getRawPath()
            + " | " + u.getRawQuery() + " | " + u.getRawFragment()
            + " | " + u.getRawSchemeSpecificPart() + " | " + u.isOpaque()
            + " | " + u.toASCIIString();
    }
    static void normalize(String source) {
        URI original = URI.create(source);
        URI norm = original.normalize();
        System.out.println("N " + source + " = " + (original == norm) + " | " + describe(norm));
    }
    static void resolve(String base, String child) {
        URI original = URI.create(base);
        URI input = URI.create(child);
        URI object = original.resolve(input);
        URI string = original.resolve(child);
        System.out.println("R " + base + " + " + child + " = " + (original == object)
            + "," + (input == object) + "," + object.equals(string) + " | " + describe(object));
    }
    public static void main(String[] args) {
        for (String x : new String[] {
            "./", ".", "..", "../", "../x/..", "a/..", "a/b/..", "a/b/../.", "/a/b/../.", "/../..",
            "./a:b", "x/../a:b", "x/../a:b/c/..", "a//b/", "http://h:080/a//b", "http://h:/a//b",
            "file:///a/../b", "file:///a/%2e/b", "a/./%2e/%2E%2e?q=%2F#ğ", "mailto:a/./b?opaque",
            "/a//../x", "///a//x", "////a", "//[fe80::1%25en0]/a/../b"
        }) normalize(x);
        resolve("http://h/a/b?old#same", "#same");
        resolve("http://h/a/b?old#same", "#new");
        resolve("http://h/a/b?old#same", "?new");
        resolve("http://h/a/b?old#same", "");
        resolve("http://h/a/b?old#same", "../c/%2E/d?x=%2F#ç");
        resolve("http://h/a/b", "/m/../n");
        resolve("http://h/a/b", "//other/m/../n");
        resolve("http://h/a/b", "https://other/m/../n");
        resolve("mailto:a/./b", "#frag");
        resolve("http://h/a/b", "mailto:me");
        resolve("http://h", "next");
        resolve("http://h", "?new");
        resolve("http://h:080/a/b", "../c");
        resolve("http://h:/a/b", "#fragment");
        resolve("file:///a/b", "next");
        resolve("a", "b");
        resolve("a", "a");
        resolve("a/b", "../a:b");
        resolve("x?before#old", "#new");
        resolve("http://h/a/b", "//?");
        resolve("http://[::1]", "next");
        URI normal = URI.create("http://h:080/a/../b").normalize();
        URI explicit = URI.create("http://h:80/b");
        System.out.println("equality " + normal.equals(explicit) + ":" + explicit.equals(normal)
            + ":" + (normal.hashCode() == explicit.hashCode()));
        URI chain = URI.create("http://h:080").resolve("next").resolve("#end");
        System.out.println("chain " + describe(chain));
        URI u = URI.create("http://h/");
        try { u.resolve((URI) null); } catch (Exception e) {
            System.out.println("null URI: " + e.getClass().getSimpleName() + ": " + e.getMessage());
        }
        try { u.resolve((String) null); } catch (Exception e) {
            System.out.println("null string: " + e.getClass().getSimpleName() + ": " + e.getMessage());
        }
        try { u.resolve("bad path"); } catch (Exception e) {
            System.out.println("bad string: " + e.getClass().getSimpleName() + ": " + e.getMessage()
                + ": " + e.getCause().getClass().getSimpleName());
        }
    }
}
