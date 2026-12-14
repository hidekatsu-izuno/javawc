import java.net.CookieManager;
import java.net.CookieStore;
import java.net.HttpCookie;
import java.net.URI;
import java.util.List;

public class HttpCookieStoreProbe {
    static final URI A = URI.create("https://A.example.test:8443/a");
    static final URI B = URI.create("http://b.example.test/b");

    static HttpCookie cookie(String name, String domain) {
        HttpCookie c = new HttpCookie(name, "value");
        c.setVersion(0);
        c.setDomain(domain);
        c.setPath("/");
        return c;
    }

    public static void main(String[] args) throws Exception {
        for (String ports : new String[]{"80,8443", ",8443", "80,,8443", "bad,8443", "８４４３"}) {
            CookieManager manager = new CookieManager();
            HttpCookie restricted = cookie("restricted", null);
            restricted.setPortlist(ports);
            manager.getCookieStore().add(A, restricted);
            System.out.println(manager.get(A, java.util.Collections.emptyMap()));
        }
        System.out.println(HttpCookie.domainMatches("foo..", "foo.."));
        System.out.println(HttpCookie.domainMatches("..test", "..test"));
        CookieStore store = new CookieManager().getCookieStore();
        HttpCookie local = cookie("local", null);
        HttpCookie shared = cookie("shared", ".example.test");
        HttpCookie secure = cookie("secure", ".example.test");
        secure.setSecure(true);
        store.add(A, local);
        store.add(B, shared);
        store.add(null, secure);
        System.out.println(store.get(A));
        System.out.println(store.get(B));
        System.out.println(store.get(URI.create("http://a.example.test")));
        System.out.println(store.getURIs());
        System.out.println(store.getURIs().get(0) == store.getURIs().get(0));
        List<HttpCookie> live = store.getCookies();
        List<HttpCookie> snapshot = store.get(A);
        System.out.println(store.remove(B, local));
        System.out.println(live + " " + snapshot + " " + store.getURIs());
        System.out.println(store.get(A) + " " + store.getURIs());
        shared.setMaxAge(0);
        System.out.println(store.getCookies() + " " + store.getURIs());
        System.out.println(store.get(B) + " " + store.getURIs());
        System.out.println(store.removeAll() + " " + live);

        HttpCookie original = cookie("token", null);
        store.add(A, original);
        store.add(URI.create("http://a.example.test/path"), cookie("second", null));
        HttpCookie replacement = cookie("TOKEN", null);
        replacement.setValue("new");
        store.add(A, replacement);
        System.out.println(store.get(A) + " " + store.getURIs());
        System.out.println(store.get(A).get(1) == replacement);
        replacement.setMaxAge(0);
        store.add(A, replacement);
        System.out.println(store.get(A));
        System.out.println(store.removeAll());

        HttpCookie mutable = cookie("one", ".example.test");
        HttpCookie other = cookie("one", ".other.test");
        store.add(null, mutable);
        store.add(null, other);
        other.setDomain(".example.test");
        System.out.println(store.getCookies().size() + " " + store.remove(null, other));
        System.out.println(store.getCookies().size() + " " + (store.getCookies().get(0) == other));

        // Exercise origin grouping and the first resize of the Java backing map.
        store.removeAll();
        for (int i = 0; i < 20; i++) {
            URI origin = URI.create("https://site" + i + ".example.test:8443/page?x=1");
            store.add(origin, cookie("entry" + i, null));
        }
        System.out.println(store.getURIs());
        for (int i = 0; i < 20; i += 2) {
            URI origin = URI.create("http://SITE" + i + ".example.test/");
            store.remove(origin, cookie("entry" + i, null));
            if (!store.get(origin).isEmpty()) throw new AssertionError();
        }
        System.out.println(store.getURIs());
    }
}
