import java.net.*;
import java.util.*;

public class HttpCookieOrderProbe {
    private static void request(String... values) throws Exception {
        URI uri = URI.create("http://example.test/private/details");
        CookieManager manager = new CookieManager();
        manager.put(uri, Collections.singletonMap("Set-Cookie", Arrays.asList(values)));
        System.out.println(manager.get(uri, Collections.emptyMap()).get("Cookie"));
    }
    public static void main(String[] args) throws Exception {
        request("sid=root; Path=/", "path=local; Path=/private");
        request("sid=root; Path=/", "sid=local; Path=/private");
        request("sid=local; Path=/private", "sid=root; Path=/");
        request("sid=root; Path=/", "path=other; Path=/", "sid=local; Path=/private");
        request("first=root; Path=/", "second=mid; Path=/private", "third=end; Path=/private/details");
    }
}
