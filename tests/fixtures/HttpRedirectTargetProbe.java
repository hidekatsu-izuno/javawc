import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public class HttpRedirectTargetProbe {
    public static void main(String[] args) throws Exception {
        String base = "http://127.0.0.1:" + args[0] + "/redirect-target/";
        HttpClient client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
                .followRedirects(HttpClient.Redirect.NORMAL).version(HttpClient.Version.HTTP_1_1).build();
        for (String key : new String[]{"duplicate", "slashes", "query", "dots", "empty?keep"}) {
            URI uri = URI.create(base + key);
            boolean post = key.startsWith("empty");
            HttpRequest.Builder builder = HttpRequest.newBuilder(uri);
            if (post) builder.POST(HttpRequest.BodyPublishers.noBody());
            HttpRequest request = builder.build();
            System.out.println(client.send(request, HttpResponse.BodyHandlers.ofString()).body());
            System.out.println(client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join().body());
        }
        // URI.resolve preserves the raw authority but renders the numeric port.
        String padded = "127.0.0.1:0" + args[0];
        String canonical = "127.0.0.1:" + args[0];
        for (String key : new String[]{"dots", "network", "absolute", "chain", "derived"}) {
            URI source = URI.create("http://" + padded + "/redirect-target/" + key);
            if (key.equals("derived")) source = source.resolve("dots");
            HttpRequest request = HttpRequest.newBuilder(source).header("Origin", "local").build();
            for (HttpResponse<String> response : java.util.List.of(
                    client.send(request, HttpResponse.BodyHandlers.ofString()),
                    client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join())) {
                URI target = response.uri();
                System.out.println(key + " " + target.toString().replace(padded, "padded").replace(canonical, "canonical")
                        + " " + target.getRawAuthority().equals(padded)
                        + " " + target.getRawSchemeSpecificPart().startsWith("//" + canonical + "/")
                        + " " + response.request().headers().firstValue("Origin")
                        + " " + response.body());
            }
        }
        // URI.resolve returns its base object for the same fragment. An
        // absolute Location with identical text creates a new URI instead.
        for (String key : new String[]{"repeat", "loop#anchor", "reparse#anchor"}) {
            URI source = URI.create("http://" + padded + "/redirect-target/" + key);
            HttpRequest request = HttpRequest.newBuilder(source).POST(HttpRequest.BodyPublishers.noBody()).build();
            for (HttpResponse<String> response : java.util.List.of(
                    client.send(request, HttpResponse.BodyHandlers.ofString()),
                    client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join())) {
                for (HttpResponse<?> hop = response; hop.previousResponse().isPresent();
                        hop = hop.previousResponse().get()) {
                    URI target = hop.uri();
                    System.out.println(key + " " + (target == hop.previousResponse().get().uri())
                            + " " + (target == hop.request().uri()) + " " + (target == source)
                            + " " + target.getRawAuthority().equals(padded)
                            + " " + target.toString().contains(padded));
                }
            }
        }
        for (String key : new String[]{"see-other", "temporary"}) {
            var publisher = HttpRequest.BodyPublishers.ofString("payload");
            HttpRequest request = HttpRequest.newBuilder(URI.create(base + key))
                    .method("GET", publisher).build();
            for (HttpResponse<String> response : java.util.List.of(
                    client.send(request, HttpResponse.BodyHandlers.ofString()),
                    client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join())) {
                System.out.println(key + " " + response.request().method() + " "
                        + (response.request().bodyPublisher().orElse(null) == publisher) + " "
                        + (response.previousResponse().get().request().bodyPublisher().get() == publisher)
                        + " " + response.body());
            }
        }
    }
}
