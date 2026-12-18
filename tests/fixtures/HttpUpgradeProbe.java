import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.concurrent.CompletionException;

public class HttpUpgradeProbe {
    static String base;
    static String connection(HttpClient client) throws Exception {
        return client.send(HttpRequest.newBuilder(URI.create(base + "/id")).build(),
                HttpResponse.BodyHandlers.ofString()).body();
    }
    public static void main(String[] args) throws Exception {
        base = "http://127.0.0.1:" + args[0];
        for (boolean async : new boolean[]{false, true}) {
            for (String path : new String[]{"switch", "early", "early-h2", "early-empty-h2", "continue-h2"}) {
                boolean h2 = path.endsWith("h2");
                var client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
                        .version(h2 ? HttpClient.Version.HTTP_2 : HttpClient.Version.HTTP_1_1).build();
                String before = h2 ? "" : connection(client);
                var request = HttpRequest.newBuilder(URI.create(base + "/" + path))
                        .expectContinue(!path.equals("switch"))
                        .POST(path.contains("empty") ? HttpRequest.BodyPublishers.noBody()
                                : HttpRequest.BodyPublishers.ofString("sent")).build();
                var handler = HttpResponse.BodyHandlers.ofString();
                try {
                    var response = async ? client.sendAsync(request, handler).join()
                            : client.send(request, handler);
                    System.out.println(path + " " + response.statusCode()
                            + (h2 ? " " + response.version() + " " + response.body() : ""));
                } catch (Exception ex) {
                    Throwable cause = ex instanceof CompletionException ? ex.getCause() : ex;
                    System.out.println(path + " " + cause.getClass().getName() + " " + cause.getMessage());
                }
                if (!h2) {
                    String after = connection(client);
                    System.out.println("new " + !after.equals(before));
                    System.out.println("reuse " + after.equals(connection(client)));
                }
            }
        }
    }
}
