import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.CompletionException;

public class HttpNoContentProbe {
    static int handlers;

    static String connection(HttpClient client, String base) throws Exception {
        var request = HttpRequest.newBuilder(URI.create(base + "/id")).build();
        return client.send(request, HttpResponse.BodyHandlers.ofString()).body();
    }

    public static void main(String[] args) throws Exception {
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .proxy(HttpClient.Builder.NO_PROXY).build();
        HttpResponse.BodyHandler<String> handler = info -> {
            handlers++;
            return HttpResponse.BodySubscribers.ofString(StandardCharsets.UTF_8);
        };
        String base = "http://127.0.0.1:" + args[0];
        for (boolean async : new boolean[]{false, true}) {
            for (String field : new String[]{"absent", "zero", "nonzero", "chunked"}) {
                String before = connection(client, base);
                var uri = URI.create(base + "/204/" + field);
                var request = HttpRequest.newBuilder(uri).build();
                String key = async + " " + field + " ";
                try {
                    var response = async ? client.sendAsync(request, handler).join()
                            : client.send(request, handler);
                    System.out.println(key + response.statusCode() + " " + response.body().length());
                } catch (Exception ex) {
                    Throwable error = ex instanceof CompletionException ? ex.getCause() : ex;
                    System.out.println(key + error.getClass().getName() + " " + error.getMessage());
                }
                System.out.println(key + "reuse " + before.equals(connection(client, base)));
            }
            for (String method : new String[]{"HEAD", "head", "HeAd", "GET"}) {
                for (String field : new String[]{"length", "chunked"}) {
                    var uri = URI.create(base + (method.equals("GET") ? "/304/" : "/200/") + field);
                    var request = HttpRequest.newBuilder(uri)
                            .method(method, HttpRequest.BodyPublishers.noBody()).build();
                    String key = async + " " + method + " " + field + " ";
                    var response = async ? client.sendAsync(request, handler).join()
                            : client.send(request, handler);
                    String name = field.equals("length") ? "Content-Length" : "Transfer-Encoding";
                    System.out.println(key + response.statusCode() + " "
                            + response.headers().firstValue("X-Method").get() + " "
                            + response.headers().firstValue(name).get() + " " + response.body().length());
                    var stream = HttpResponse.BodyHandlers.ofInputStream();
                    try (var body = (async ? client.sendAsync(request, stream).join()
                            : client.send(request, stream)).body()) {
                        System.out.println(key + "stream " + body.read());
                    }
                }
            }
        }
        System.out.println("handlers=" + handlers);
    }
}
