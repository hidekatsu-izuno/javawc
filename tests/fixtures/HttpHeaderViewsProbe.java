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

    private static void manyHeaders() {
        HttpRequest.Builder builder = HttpRequest.newBuilder(URI.create("http://localhost/"));
        for (int i = 64; i >= 0; i--) {
            builder.header("X-Item-" + i, "v" + i);
            builder.header("x-item-" + i, "second");
        }
        HttpHeaders headers = builder.build().headers();
        for (int i = 0; i <= 64; i++) {
            if (!headers.allValues("X-ITEM-" + i).equals(List.of("v" + i, "second")))
                throw new AssertionError(i);
        }
        System.out.println(headers.map().size() + "/" + headers.map().containsKey("A")
                + "/" + headers.firstValue("X-Item-35a") + "/" + headers.allValues("Z"));
    }

    public static void main(String[] args) {
        manyHeaders();
        HttpHeaders empty = HttpHeaders.of(Map.of(), (k, v) -> true);
        System.out.println("empty " + (empty.map() == Map.<String, List<String>>of()) + " "
                + (empty.map() == HttpRequest.newBuilder(URI.create("http://localhost/")).build().headers().map()));
        HttpHeaders ordered = HttpHeaders.of(Map.of("z", List.of("z"), "Abc", List.of("a"),
                "key", List.of("k"), "B", List.of("b")), (k, v) -> true);
        Map<String, List<String>> map = ordered.map();
        System.out.println(map.keySet() + " " + map.get("KEY") + " " + map.containsKey("abc"));
        System.out.println(map.entrySet().contains(Map.entry("ABC", List.of("a"))) + " "
                + map.keySet().contains("KEY") + " " + map.getOrDefault("Z", List.of()));
        try { map.entrySet().iterator().next().setValue(List.of()); }
        catch (UnsupportedOperationException e) { System.out.println("entry immutable"); }
        try { map.computeIfAbsent("abc", k -> List.of()); }
        catch (UnsupportedOperationException e) { System.out.println("map immutable"); }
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
