import java.net.URI;
import java.net.http.HttpRequest;

public class HttpUriProbe {
    public static void main(String[] args) {
        URI uri = URI.create("https://example.com/a?q=1#part");
        System.out.println(HttpRequest.newBuilder(uri).GET().build().uri().getRawPath());
        System.out.println(HttpRequest.newBuilder().uri(uri).GET().build().uri() == uri);
        try {
            HttpRequest.newBuilder(URI.create("file:///tmp/data")).build();
        } catch (IllegalArgumentException expected) {
            System.out.println("unsupported by HTTP");
        }
        try {
            HttpRequest.newBuilder().uri(URI.create("relative")).build();
        } catch (IllegalArgumentException expected) {
            System.out.println("relative URI rejected");
        }
    }
}
