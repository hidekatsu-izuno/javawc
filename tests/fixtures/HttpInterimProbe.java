import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.CompletionException;

public class HttpInterimProbe {
    static int handlers;
    public static void main(String[] args) throws Exception {
        var builder = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .proxy(HttpClient.Builder.NO_PROXY);
        var ordinary = builder.build();
        HttpResponse.BodyHandler<String> handler = info -> {
            handlers++;
            return HttpResponse.BodySubscribers.ofString(StandardCharsets.UTF_8);
        };
        for (boolean async : new boolean[]{false, true}) {
            for (boolean expect : new boolean[]{false, true}) {
                for (String test : new String[]{"1", "2", "3", "switch", "early", "switch-empty", "early-empty"}) {
                    if (!expect && test.startsWith("early")) continue;
                    // A 101 leaves HTTP/1.1. Do not reuse its connection for the next case.
                    var client = test.length() == 1 ? ordinary : builder.build();
                    String path = "/" + test;
                    var request = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + args[0] + path))
                            .expectContinue(expect).POST(test.endsWith("-empty")
                                    ? HttpRequest.BodyPublishers.noBody()
                                    : HttpRequest.BodyPublishers.ofString("sent")).build();
                    String key = async + " " + expect + " " + test + " ";
                    try {
                        var reply = async ? client.sendAsync(request, handler).join()
                                : client.send(request, handler);
                        System.out.println(key + reply.statusCode() + " " + reply.body());
                    } catch (Exception ex) {
                        Throwable error = ex instanceof CompletionException ? ex.getCause() : ex;
                        System.out.println(key + error.getClass().getName() + " " + error.getMessage());
                    }
                }
            }
        }
        System.out.println("handlers=" + handlers);
    }
}
