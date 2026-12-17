import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public class Http2TargetProbe {
    public static void main(String[] args) throws Exception {
        System.setProperty("jdk.httpclient.allowRestrictedHeaders", "content-length");
        HttpClient client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
                .followRedirects(HttpClient.Redirect.ALWAYS).version(HttpClient.Version.HTTP_2).build();
        for (String port : args) {
            // JDK 11 includes user info in :authority, which the HTTP/2 server rejects.
            String info = Runtime.version().feature() == 11 ? "" : "user@";
            String base = "https://" + info + "127.0.0.1:" + port;
            for (String method : new String[]{"GET", "POST", "PUT", "DELETE", "OPTIONS"}) {
                URI uri = URI.create(base + "/framing");
                HttpRequest empty = HttpRequest.newBuilder(uri)
                        .method(method, HttpRequest.BodyPublishers.noBody()).build();
                show(client.send(empty, HttpResponse.BodyHandlers.ofString()), uri);
            }
            URI explicit = URI.create(base + "/framing");
            HttpRequest specified = HttpRequest.newBuilder(explicit).header("Content-Length", "0").GET().build();
            show(client.send(specified, HttpResponse.BodyHandlers.ofString()), explicit);
            for (String status : new String[]{"302", "303", "307", "308"}) {
                URI uri = URI.create(base + "/replay/" + status);
                HttpRequest post = HttpRequest.newBuilder(uri)
                        .POST(HttpRequest.BodyPublishers.ofString("payload")).build();
                show(client.sendAsync(post, HttpResponse.BodyHandlers.ofString()).join(), uri);
            }
            for (String path : new String[]{"", "/", "/empty?#fragment", "/cafe\u0301?q=e\u0301",
                    "/%2F?a=%2B", "/end?x=1?", "/redirect", "?x=1"}) {
                URI uri = URI.create(base + path);
                HttpRequest request = HttpRequest.newBuilder(uri).build();
                show(client.send(request, HttpResponse.BodyHandlers.ofString()), uri);
                HttpRequest options = HttpRequest.newBuilder(uri)
                        .method("OPTIONS", HttpRequest.BodyPublishers.noBody()).build();
                try {
                    show(client.sendAsync(options, HttpResponse.BodyHandlers.ofString()).join(), uri);
                } catch (java.util.concurrent.CompletionException failure) {
                    if (!path.equals("?x=1") || !(failure.getCause() instanceof java.io.IOException)) {
                        throw failure;
                    }
                    System.out.println("OPTIONS query rejected");
                }
            }
        }
    }

    static void show(HttpResponse<String> response, URI address) {
        System.out.println(response.version() + " " + response.body() + " " + response.uri().equals(address));
    }
}
