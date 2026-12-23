import java.net.URI;
import java.net.http.HttpRequest;

public class HttpFilteredHeadersProbe {
    public static void main(String[] args) {
        String name = new String("X-Token");
        String first = new String("keep");
        String last = new String("keep");
        var original = HttpRequest.newBuilder(URI.create("https://example.org/"))
                .headers(name, first, "x-token", "drop", "X-TOKEN", last, "Y", "drop")
                .build();
        var copy = HttpRequest.newBuilder(original, (key, value) -> {
            System.out.println(key + "/" + value + "/" + (key == name) + "/" + (value == first));
            return !value.equals("drop");
        }).build();
        var values = copy.headers().allValues("x-token");
        System.out.println((copy.headers().map().keySet().iterator().next() == name) + "/"
                + (values.get(0) == first) + "/" + (values.get(1) == last));
        System.out.println(copy.headers().map() + "/" + original.headers().map());
        System.out.println(HttpRequest.newBuilder(original, (k, v) -> false).build().headers().map());
    }
}
