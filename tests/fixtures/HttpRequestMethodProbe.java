import java.net.URI;
import java.net.http.HttpRequest;
import java.net.http.HttpRequest.BodyPublishers;

public class HttpRequestMethodProbe {
    public static void main(String[] args) {
        try {
            System.out.println("HEAD default " + HttpRequest.Builder.class.getMethod("HEAD").isDefault());
        } catch (NoSuchMethodException expected) {
            System.out.println("no HEAD");
        }
        HttpRequest.Builder builder = HttpRequest.newBuilder(URI.create("https://example.org/"));
        for (String method : new String[] { "PATCH", "CONNECT", "connect", "Connect", "GET",
                "PRI", "TRACE", "!", "#$%&'*+-.^_`|~", "", "bad method", "a:b", "a\rb\n\t", "é", null }) {
            try {
                builder.method(method, BodyPublishers.noBody());
                System.out.println("accepted " + builder.build().method());
            } catch (IllegalArgumentException e) {
                System.out.println("invalid " + e.getMessage());
            } catch (NullPointerException e) {
                System.out.println("null");
            }
        }
        System.out.println("last " + builder.build().method());
        StringBuilder accepted = new StringBuilder();
        for (int i = 0; i < 128; i++) {
            try {
                builder.method(String.valueOf((char) i), BodyPublishers.noBody());
                accepted.append((char) i);
            } catch (IllegalArgumentException ignored) {
                // Compare the full ASCII token alphabet with the reference VM.
            }
        }
        System.out.println("tokens " + accepted);
    }
}
