import java.net.*;
import java.util.*;

public class HttpCookieMergeProbe {
    static final class Store implements CookieStore {
        final List<HttpCookie> entries = new ArrayList<>();
        public List<HttpCookie> get(URI uri) { return entries; }
        public List<HttpCookie> getCookies() { return entries; }
        public List<URI> getURIs() { return Collections.emptyList(); }
        public void add(URI uri, HttpCookie cookie) { entries.add(cookie); }
        public boolean remove(URI uri, HttpCookie cookie) { return entries.remove(cookie); }
        public boolean removeAll() { entries.clear(); return true; }
    }

    public static void main(String[] args) throws Exception {
        String path = "/abcdefghijklmnopqrstuvwxyz";
        URI uri = URI.create("http://example.test" + path);
        Store store = new Store();
        CookieManager manager = new CookieManager(store, CookiePolicy.ACCEPT_ALL);
        for (int size : new int[]{ 31, 32, 33, 48, 63, 64, 65, 100, 127, 256, 513 }) {
            for (int seed = 1; seed <= 8; seed++) {
                store.removeAll();
                int state = seed;
                for (int i = 0; i < size; i++) {
                    state = state * 1664525 + 1013904223;
                    HttpCookie cookie = new HttpCookie("c" + ((state >>> 8) % (1 + seed % 4)), "" + i);
                    cookie.setVersion(0);
                    cookie.setPath(path.substring(0, 1 + (state >>> 16) % path.length()));
                    store.add(uri, cookie);
                    // Modern JDKs use millisecond creation time to break ties.
                    // Give the reused cookie an unambiguously earlier timestamp.
                    if (seed == 8 && i == 0) {
                        long created = System.currentTimeMillis();
                        while (System.currentTimeMillis() == created) Thread.sleep(1);
                    }
                }
                if (seed == 8) {
                    store.entries.set(3, store.entries.get(0));
                    store.entries.set(size - 1, store.entries.get(0));
                }
                System.out.print(size + "/" + seed + " ");
                try {
                    System.out.println(manager.get(uri, Collections.emptyMap()).get("Cookie"));
                } catch (IllegalArgumentException ex) {
                    System.out.println(ex.getMessage());
                }
            }
        }
    }
}
