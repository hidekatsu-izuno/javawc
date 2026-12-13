import java.net.URI;
import java.util.Arrays;

public class UriOrderingProbe {
    static void relative(String base, String child) {
        URI target = URI.create(child);
        URI result = URI.create(base).relativize(target);
        System.out.println((result == target) + " " + result + "|" + result.getScheme() + "|"
                + result.getRawPath() + "|" + result.getRawQuery() + "|" + result.getRawFragment()
                + "|" + result.getRawSchemeSpecificPart() + "|" + result.isOpaque());
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) throws Exception {
        for (java.lang.reflect.Type type : URI.class.getGenericInterfaces()) {
            System.out.println(type.getTypeName());
        }
        System.out.println(URI.class.getDeclaredMethod("compareTo", Object.class).isBridge());
        relative("http://h", "http://h/item?a#b");
        relative("http://h/a", "HTTP://h/a/b:c?q#frag");
        relative("http://h/a", "http://H/a/b");
        relative("http://h:080/a", "http://h:80/a/b");
        relative("http://u%2f@h/a", "http://u%2F@h/a/b");
        relative("http://h/a/", "http://h/a");
        relative("http://h/a", "http://h/ab");
        relative("http://h/a?old", "http://h/a?new#same");
        relative("http://h/a", "http://h/a/x/../b//c/");
        relative("https://h/a", "http://h/a/b");
        relative("file:///a/b/..", "file:/a/b/%2F#%23");
        relative("a/.", "a/b/../../z");
        relative("a", "a/café/😀");
        relative("", "x");
        relative("", "/x");
        relative("mailto:ab", "mailto:ab");
        URI derived = URI.create("/a").relativize(URI.create("/a/b:c"));
        URI[] values = {
            URI.create("http://h:080/a/../b").normalize(), URI.create("HTTP://H:80/b"),
            URI.create("http://h/a/%2a"), URI.create("http://h/a/%2A"),
            URI.create("http://h/a/%29"), URI.create("http://h/a/café"),
            URI.create("http://h/a/😀"), URI.create("http://h/a/\ue000"),
            URI.create("http://h/a/?query"), URI.create("http://h/a/#frag"),
            URI.create("http://u@h/"), URI.create("http://u@h:90/"),
            URI.create("http://u@a/"), URI.create("http://bad_host/"),
            URI.create("http:part#frag"), URI.create("http:part#other"),
            URI.create("https://h/"), URI.create("/x"), URI.create(""), derived
        };
        for (URI a : values) {
            Comparable<URI> ordered = a;
            for (URI b : values) {
                int result = a.compareTo(b);
                if (result != ordered.compareTo(b)) throw new AssertionError();
                System.out.println(result);
            }
        }
        Arrays.sort(values);
        for (URI value : values) System.out.println(value);
        try { derived.compareTo(null); } catch (NullPointerException e) { System.out.println(e); }
        try { derived.relativize(null); } catch (NullPointerException e) { System.out.println(e); }
        try { ((Comparable) derived).compareTo("bad"); }
        catch (ClassCastException e) { System.out.println("wrong type"); }
    }
}
