import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpHeaders;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.ArrayList;
import java.util.AbstractMap;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.NoSuchElementException;
import java.util.OptionalLong;

public class HttpHeadersProbe {
    public static void main(String[] args) throws Exception {
        var uri = URI.create("http://localhost/");
        var builder = HttpRequest.newBuilder(uri)
                .header("X-Multi", "first, comma")
                .header("x-MULTI", "second")
                .header("X-Number", "-9223372036854775808")
                .header("X-Bad", "9223372036854775808")
                .header("X-Key", "");
        var headers = builder.build().headers();
        var equivalent = HttpRequest.newBuilder(uri)
                .header("x-bad", "9223372036854775808")
                .header("x-key", "")
                .header("x-number", "-9223372036854775808")
                .header("x-multi", "first, comma")
                .header("X-MULTI", "second")
                .build().headers();

        System.out.println("values " + headers.allValues("x-muLti").size() + " "
                + headers.allValues("x-muLti").get(0) + " " + headers.allValues("X-MULTI").get(1));
        System.out.println("unicode " + headers.allValues("x-\u212aey").size() + " "
                + headers.firstValue("x-\u212aey").isPresent());
        System.out.println("first " + headers.firstValue("X-MULTI") + " " + headers.firstValue("missing"));
        System.out.println("hash " + headers.hashCode() + " " + equivalent.hashCode());
        System.out.println(headers);
        System.out.println("equals " + headers.equals(equivalent) + " " + equivalent.equals(headers)
                + " " + headers.equals(null) + " " + headers.equals("not headers"));
        views(headers, equivalent);
        builder.setHeader("x-multi", "different");
        System.out.println("snapshot " + headers.allValues("x-multi").size() + " "
                + headers.equals(builder.build().headers()));
        for (var values : List.of(headers.allValues("x-multi"), headers.allValues("missing"))) {
            try {
                values.clear();
                System.out.println("mutable");
            } catch (UnsupportedOperationException expected) {
                System.out.println("immutable");
            }
        }
        try {
            headers.allValues(null);
            System.out.println("null accepted");
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }

        var number = headers.firstValueAsLong("x-number");
        var empty = headers.firstValueAsLong("missing");
        System.out.println("numeric stream " + number.stream().map(value -> value + 5).findFirst()
                + " " + empty.stream().count());
        System.out.println("numbers " + number + " " + empty + " " + number.getAsLong()
                + " " + empty.orElseGet(() -> 19) + " " + number.orElseGet(null));
        System.out.println("optional " + number.equals(OptionalLong.of(Long.MIN_VALUE))
                + " " + empty.equals(OptionalLong.empty()) + " " + empty.equals(OptionalLong.of(0))
                + " " + number.hashCode() + " " + empty.hashCode() + " " + empty.isEmpty()
                + " " + number.isPresent() + " " + empty.orElse(31));
        number.ifPresent(value -> System.out.println("supplied " + value));
        empty.ifPresentOrElse(null, () -> System.out.println("empty action"));
        try {
            empty.orElseThrow();
        } catch (NoSuchElementException expected) {
            System.out.println("missing " + expected.getMessage());
        }
        try {
            empty.orElseThrow(() -> new IllegalStateException("fallback"));
        } catch (IllegalStateException expected) {
            System.out.println("throw " + expected.getMessage());
        }
        try {
            headers.firstValueAsLong("x-bad");
            System.out.println("accepted overflow");
        } catch (NumberFormatException expected) {
            System.out.println("overflow");
        }
        factory();
        if (args.length != 0) {
            responseHeaders(args[0]);
        }
    }

    private static void views(HttpHeaders headers, HttpHeaders equivalent) {
        var map = headers.map();
        System.out.println("map " + map + " " + map.equals(equivalent.map()) + " "
                + (map == headers.map()) + " " + map.get("X-MULTI") + " " + map.get("missing"));
        System.out.println("views " + map.containsKey("x-MULTI") + " "
                + map.keySet().contains("X-MULTI") + " "
                + map.entrySet().contains(new AbstractMap.SimpleImmutableEntry<>("x-MULTI", List.of("first, comma", "second")))
                + " " + map.getOrDefault("missing", List.of("default")));
        try {
            map.put("missing", List.of("no"));
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable map");
        }
        try {
            map.entrySet().iterator().next().setValue(List.of("no"));
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable entry");
        }
        try {
            map.keySet().remove("x-number");
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable keys");
        }
        try {
            map.values().clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable values");
        }
    }

    private static void factory() {
        var source = new LinkedHashMap<String, List<String>>();
        var values = new ArrayList<>(List.of(" keep ", "skip"));
        source.put(" z-name\t", values);
        source.put("X-Number", List.of("  +17"));
        source.put("Empty", List.of());
        source.put("skipped", List.of("skip"));
        var built = HttpHeaders.of(source, (name, value) -> {
            System.out.println("filter " + name + "=[" + value + "]");
            return !value.equals("skip");
        });
        values.clear();
        source.clear();
        System.out.println("factory " + built.map() + " " + built.firstValueAsLong("x-number")
                + " " + built.allValues("Z-NAME").get(0));
        source.put("ok", List.of("v"));
        source.put(" OK\t", List.of("v"));
        try {
            HttpHeaders.of(source, (name, value) -> true);
        } catch (IllegalArgumentException expected) {
            System.out.println("duplicate " + expected.getMessage());
        }
        source.clear();
        source.put("  ", List.of("v"));
        try {
            HttpHeaders.of(source, (name, value) -> true);
        } catch (IllegalArgumentException expected) {
            System.out.println("empty key " + expected.getMessage());
        }
        source.clear();
        source.put("a", List.of());
        source.put("A", List.of("yes"));
        System.out.println("rejected then accepted " + HttpHeaders.of(source, (name, value) -> true).map());
        source.clear();
        source.put("x", null);
        try {
            HttpHeaders.of(source, (name, value) -> true);
        } catch (NullPointerException expected) {
            System.out.println("null list rejected");
        }
        System.out.println("empty map " + HttpHeaders.of(Collections.emptyMap(), (name, value) -> true).map().isEmpty());
        var fixed = HttpHeaders.of(Map.of(" X-Fixed ", List.of(" ready ")), (name, value) -> true);
        System.out.println("fixed map " + fixed.firstValue("x-fixed"));
    }

    private static void responseHeaders(String port) throws Exception {
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        var builder = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + port + "/header-views"))
                .headers("X-Item", " first ", "x-item", "second", "X-Change", "old");
        var request = builder.copy().setHeader("x-change", "new").build();
        builder.setHeader("X-Item", "later");
        var response = client.send(request, HttpResponse.BodyHandlers.discarding());
        System.out.println("wire " + response.headers().firstValue("X-Received").get()
                + "/" + response.headers().firstValue("X-Replaced").get());
        var async = client.sendAsync(request, info -> {
            System.out.println("response info " + info.headers().map().get("X-MULTI"));
            return HttpResponse.BodySubscribers.discarding();
        }).join();
        System.out.println("response " + response.headers().map().get("x-Multi") + " "
                + response.headers().firstValueAsLong("X-Number") + " "
                + response.headers().equals(async.headers()));
        System.out.println("response numeric stream "
                + async.headers().firstValueAsLong("x-number").stream().map(value -> value * 2).sum());
    }
}
