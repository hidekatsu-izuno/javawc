import java.net.CookieHandler;
import java.net.CookieManager;
import java.net.CookiePolicy;
import java.net.CookieStore;
import java.net.HttpCookie;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.util.ConcurrentModificationException;
import java.util.List;
import java.util.Map;

public class HttpCookieManagerProbe {
    private static final class CountingStore implements CookieStore {
        private final CookieStore delegate = new CookieManager().getCookieStore();
        private int writes;
        private int reads;

        public void add(URI uri, HttpCookie cookie) {
            writes++;
            delegate.add(uri, cookie);
        }

        public List<HttpCookie> get(URI uri) {
            reads++;
            return delegate.get(uri);
        }

        public List<HttpCookie> getCookies() {
            return delegate.getCookies();
        }

        public List<URI> getURIs() {
            return delegate.getURIs();
        }

        public boolean remove(URI uri, HttpCookie cookie) {
            return delegate.remove(uri, cookie);
        }

        public boolean removeAll() {
            return delegate.removeAll();
        }
    }

    private static void values() {
        var cookie = HttpCookie.parse("Set-Cookie2: Name=original").get(0);
        cookie.setValue("value");
        cookie.setDomain(".Example.COM");
        cookie.setPath("/a");
        cookie.setPortlist("80");
        cookie.setSecure(true);
        cookie.setHttpOnly(true);
        cookie.setComment("comment");
        var copy = (HttpCookie) cookie.clone();
        System.out.println(cookie + " " + cookie.getSecure() + " " + cookie.isHttpOnly());
        System.out.println(copy.equals(cookie) + " " + copy.hashCode() + " " + copy.getComment());
        copy.setMaxAge(0);
        System.out.println(copy.hasExpired() + " " + cookie.hasExpired());
        System.out.println(HttpCookie.domainMatches(".example.com", "a.example.com") + " " +
                HttpCookie.domainMatches(".example.com", "a.b.example.com"));
        System.out.println(HttpCookie.parse("Set-Cookie: a=b; Path=/; Secure; HttpOnly"));
        System.out.println(HttpCookie.parse("Set-Cookie2: a=1; Version=1, b=2; Max-Age=100"));
        try {
            HttpCookie.parse("bad");
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }

    private static void store() throws Exception {
        URI install = URI.create("https://example.test/folder/start");
        URI next = URI.create("https://example.test/folder/next");
        URI outside = URI.create("http://example.test/outside");
        CookieManager manager = new CookieManager();
        CookieStore store = manager.getCookieStore();
        manager.put(install, Map.of("sEt-CoOkIe", List.of(
                "ordinary=one", "private=two; Secure; HttpOnly", "wrong=ignored; Domain=.invalid.test")));
        System.out.println("inside " + manager.get(next, Map.of()).get("Cookie"));
        System.out.println("outside " + manager.get(outside, Map.of()).get("Cookie"));
        System.out.println("origins " + store.getURIs());
        HttpCookie sameCookie = store.getCookies().get(0);
        System.out.println("identity " + (store.get(next).get(0) == sameCookie));
        sameCookie.setValue("edited");
        System.out.println("edited " + manager.get(next, Map.of()).get("Cookie"));
        manager.put(install, Map.of("Set-Cookie", List.of("ordinary=gone; Max-Age=0")));
        System.out.println("remaining " + store.getCookies().size());
        try {
            store.getCookies().clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable store list");
        }
        System.out.println("removed " + store.remove(next, store.getCookies().get(0)) + " " + store.removeAll());

        CookieHandler.setDefault(manager);
        System.out.println("global " + (CookieHandler.getDefault() == manager)
                + " " + HttpClient.newHttpClient().cookieHandler().isEmpty());
        CookieHandler.setDefault(null);
        System.out.println("reset " + (CookieHandler.getDefault() == null));
    }

    private static void liveMembership() throws Exception {
        URI current = URI.create("https://example.test/path");
        URI unrelated = URI.create("https://other.test/path");
        CookieStore store = new CookieManager().getCookieStore();
        List<HttpCookie> view = store.getCookies();
        HttpCookie first = HttpCookie.parse("first=one").get(0);
        store.add(current, first);
        List<HttpCookie> snapshot = store.get(current);
        var beforeReplacement = view.iterator();
        HttpCookie replacement = HttpCookie.parse("first=two").get(0);
        store.add(current, replacement);
        System.out.println("replaced " + (view.get(0) == replacement) + " " + (snapshot.get(0) == first));
        try {
            beforeReplacement.next();
        } catch (ConcurrentModificationException expected) {
            System.out.println("retained iterator invalidated");
        }

        var unchanged = view.iterator();
        store.remove(current, HttpCookie.parse("absent=none").get(0));
        System.out.println("unchanged iterator " + (unchanged.next() == replacement));
        replacement.setMaxAge(0);
        store.getURIs();
        store.get(unrelated);
        System.out.println("untouched expired membership " + view.size());
        store.get(current);
        System.out.println("lookup purged " + view.isEmpty());

        store.add(current, first);
        first.setMaxAge(0);
        store.getCookies();
        System.out.println("listing purged " + view.isEmpty());
        store.add(current, replacement);
        replacement.setMaxAge(-1);
        store.add(current, replacement);
        System.out.println("cleared live view " + store.removeAll() + " " + view.isEmpty());
    }

    private static boolean expiresAt(String date, long epochSeconds) {
        long before = System.currentTimeMillis() / 1000;
        long lifetime = HttpCookie.parse("future=yes; Expires=" + date).get(0).getMaxAge();
        long after = System.currentTimeMillis() / 1000;
        return lifetime > 0 && epochSeconds - after - 1 <= lifetime && lifetime <= epochSeconds - before;
    }

    private static void expiryDates() {
        long utc = 2209033845L;
        System.out.println("expiry dates "
                + expiresAt("Sun, 01 Jan 2040 12:30:45 GMT", utc) + " "
                + expiresAt("Sunday, 01-Jan-2040 12:30:45 GMT trailing", utc) + " "
                + expiresAt("Sun, 01-Jan-40 12:30:45 GMT", utc) + " "
                + expiresAt("Sun Jan 01 40 12:30:45 GMT-0500", 2209051845L) + " "
                + expiresAt("Tue, 01 Jan 69 12:30:45 GMT", 3124269045L));
        // JDK-8380549. Ignore an invalid Expires attribute.
        boolean reference = Boolean.getBoolean("unjw.reference");
        System.out.println("expired invalid dates "
                + HttpCookie.parse(reference ? "bad=day" : "bad=day; Expires=Fri, 01-Jan-2040 12:30:45 GMT").get(0).hasExpired() + " "
                + HttpCookie.parse(reference ? "bad=date" : "bad=date; Expires=Sun, 32-Jan-2040 12:30:45 GMT").get(0).hasExpired());
        HttpCookie session = HttpCookie.parse("session=value; Max-Age=-2").get(0);
        System.out.println("negative age " + session.getMaxAge() + " " + session.hasExpired());
    }

    private static void policies() throws Exception {
        URI target = URI.create("http://example.test/folder/start");
        CountingStore supplied = new CountingStore();
        CookieManager manager = new CookieManager(supplied, CookiePolicy.ACCEPT_NONE);
        var headers = Map.of("Set-Cookie", List.of("ok=2", "drop=3", "failure=4"));
        manager.put(target, headers);
        System.out.println("accept none " + supplied.getCookies().size());
        manager.setCookiePolicy((uri, cookie) -> {
            if (cookie.getName().equals("failure")) {
                throw new IllegalStateException("discard me");
            }
            return uri.getHost().equals("example.test") && cookie.getName().equals("ok");
        });
        manager.setCookiePolicy(null);
        manager.put(target, headers);
        System.out.println("custom " + (manager.getCookieStore() == supplied) + " "
                + manager.get(target, Map.of()).get("Cookie"));
        manager.setCookiePolicy(CookiePolicy.ACCEPT_ALL);
        manager.put(target, headers);
        System.out.println("accept all " + supplied.getCookies().size());
        System.out.println("store callbacks " + supplied.writes + " " + supplied.reads);
    }

    public static void main(String[] args) throws Exception {
        values();
        store();
        liveMembership();
        expiryDates();
        policies();
        if (args.length == 0) {
            return;
        }
        String server = "http://127.0.0.1:" + args[0];
        var manager = new CookieManager();
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .followRedirects(HttpClient.Redirect.NORMAL).cookieHandler(manager).build();
        var start = HttpRequest.newBuilder(URI.create(server + "/start")).build();
        var response = client.send(start, BodyHandlers.ofString());
        System.out.println("redirect " + response.previousResponse().get().statusCode() + " " + response.body());
        var again = HttpRequest.newBuilder(URI.create(server + "/async")).build();
        System.out.println("async " + client.sendAsync(again, BodyHandlers.ofString()).join().body());
        System.out.println("stored " + manager.getCookieStore().getCookies());

        // Distinct paths avoid replacement in the default cookie store.
        CookieStore jar = manager.getCookieStore();
        jar.removeAll();
        String path = "/" + "x".repeat(864);
        URI target = URI.create(server + path);
        int state = 1;
        for (int i = 0; i < 32; i++) {
            state = state * 1664525 + 1013904223;
            HttpCookie cookie = new HttpCookie("c" + ((state >>> 8) % 2), "" + i);
            cookie.setVersion(0);
            cookie.setPath(path.substring(0, 1 + (state >>> 16) % 27 * 32 + i));
            jar.add(target, cookie);
        }
        var bulk = HttpRequest.newBuilder(target).build();
        System.out.println("bulk " + client.send(bulk, BodyHandlers.ofString()).body());
    }
}
