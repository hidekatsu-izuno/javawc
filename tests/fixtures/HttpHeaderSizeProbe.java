import java.net.URI;
import java.net.http.*;
import java.util.concurrent.CompletionException;

public class HttpHeaderSizeProbe {
    static int handlers;
    public static void main(String[] args) throws Exception {
        String key = "jdk.http.maxHeaderSize";
        System.setProperty(key, "144");
        HttpClient client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .proxy(HttpClient.Builder.NO_PROXY).followRedirects(HttpClient.Redirect.ALWAYS).build();
        HttpResponse.BodyHandler<String> handler = info -> {
            handlers++;
            return HttpResponse.BodySubscribers.ofString(java.nio.charset.StandardCharsets.UTF_8);
        };
        for (boolean async : new boolean[]{false, true}) {
            for (String path : new String[]{"exact", "over", "duplicate", "reason", "interim", "redirect", "body"}) {
                HttpRequest request = HttpRequest.newBuilder(URI.create(
                        "http://127.0.0.1:" + args[0] + "/size/" + path)).build();
                try {
                    HttpResponse<String> response = async ? client.sendAsync(request, handler).join()
                            : client.send(request, handler);
                    System.out.println(path + ":" + response.statusCode() + ":" + response.body().length());
                } catch (Exception ex) {
                    Throwable e = ex instanceof CompletionException ? ex.getCause() : ex;
                    System.out.println(path + ":" + e.getClass().getName() + ":" + e.getMessage());
                }
                System.setProperty(key, "0");
            }
        }
        System.out.println("handlers=" + handlers);
    }
}
