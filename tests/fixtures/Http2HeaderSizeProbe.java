import java.net.URI;
import java.net.http.*;
import java.util.concurrent.CompletionException;

public class Http2HeaderSizeProbe {
    public static void main(String[] args) throws Exception {
        System.setProperty("jdk.http.maxHeaderSize", "256");
        String scheme = args.length > 1 ? args[1] : "http";
        for (boolean async : new boolean[]{false, true}) {
            HttpClient client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY).build();
            for (String name : new String[]{"exact", "over"}) {
                HttpRequest request = HttpRequest.newBuilder(URI.create(
                        scheme + "://127.0.0.1:" + args[0] + "/size/" + name)).build();
                var handler = HttpResponse.BodyHandlers.ofString();
                try {
                    var response = async ? client.sendAsync(request, handler).join() : client.send(request, handler);
                    System.out.println(response.version() + ":" + response.statusCode() + ":" + response.body());
                } catch (Exception ex) {
                    Throwable e = ex instanceof CompletionException ? ex.getCause() : ex;
                    System.out.println(e.getClass().getName() + ":" + e.getMessage());
                }
            }
        }
    }
}
