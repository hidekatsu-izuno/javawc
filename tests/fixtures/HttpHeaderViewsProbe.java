import java.net.URI;
import java.net.http.HttpHeaders;
import java.net.http.HttpRequest;
import java.util.List;
import java.util.Map;

public class HttpHeaderViewsProbe {
    private static void inspect(HttpHeaders headers) {
        String value = headers.firstValue("X-TOKEN").get();
        List<String> values = headers.allValues("x-token");
        Map<String, List<String>> map = headers.map();
        System.out.println(values + " " + (value == values.get(0)) + " "
                + (values == headers.allValues("x-Token")) + " "
                + (values == map.get("X-Token")) + " "
                + (value == headers.firstValue("X-token").get()));
        System.out.println(headers.firstValue("missing") + " "
                + (headers.allValues("missing") == List.<String>of()) + " "
                + (headers.allValues("missing") == headers.allValues("absent")));
        try {
            values.add("changed");
        } catch (UnsupportedOperationException expected) {
            System.out.println("unmodifiable " + map.get("X-token"));
        }
    }

    public static void main(String[] args) {
        HttpHeaders filtered = HttpHeaders.of(
                Map.of(" X-Token ", List.of(" first ", "skip", "second"), "drop", List.of("skip")),
                (key, value) -> !value.equals("skip"));
        inspect(filtered);
        System.out.println(filtered.allValues("DROP") == List.<String>of());
        HttpRequest.Builder builder = HttpRequest.newBuilder(URI.create("https://localhost/"))
                .header("x-token", "first").header("X-Token", "second");
        HttpHeaders snapshot = builder.build().headers();
        List<String> fromMap = snapshot.map().get("x-token");
        builder.setHeader("X-token", "changed");
        inspect(snapshot);
        System.out.println((fromMap == snapshot.allValues("X-TOKEN")) + " "
                + builder.build().headers().firstValue("x-token"));
    }
}
