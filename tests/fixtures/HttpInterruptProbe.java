import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public class HttpInterruptProbe {
    static HttpRequest request(String base, String path) {
        return HttpRequest.newBuilder(URI.create(base + path)).build();
    }

    static void send(HttpClient client, HttpRequest request, HttpResponse.BodyHandler<String> handler) {
        try {
            System.out.println(client.send(request, handler).body() + " " + Thread.interrupted());
        } catch (Exception ex) {
            System.out.println(ex.getClass().getSimpleName() + " " + Thread.interrupted());
        }
    }

    public static void main(String[] args) throws Exception {
        String base = "http://127.0.0.1:" + args[0];
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        var handler = HttpResponse.BodyHandlers.ofString();
        var req = request(base, "/early");
        Thread.currentThread().interrupt();
        send(client, null, handler);
        Thread.currentThread().interrupt();
        send(client, req, null);
        Thread.currentThread().interrupt();
        send(client, req, handler);
        var caller = Thread.currentThread();
        for (String kind : new String[]{"standard", "custom"}) {
            String prefix = base + "/" + kind;
            Thread helper = new Thread(() -> {
                try {
                    if (!client.send(request(prefix, "/started"), handler).body().equals("ready"))
                        throw new AssertionError("request missing");
                    caller.interrupt();
                } catch (Exception ex) { throw new AssertionError(ex); }
            });
            helper.start();
            HttpResponse.BodyHandler<String> body = kind.equals("standard")
                    ? handler : info -> handler.apply(info);
            send(client, request(prefix, "/body"), body);
            helper.join();
            System.out.println(client.send(request(prefix, "/check"), handler).body());
        }
    }
}
