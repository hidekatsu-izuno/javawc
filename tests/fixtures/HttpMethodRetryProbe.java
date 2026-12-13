import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.concurrent.CompletionException;

public class HttpMethodRetryProbe {
    private static final String PROPERTY = "jdk.httpclient.enableAllMethodRetry";

    private static HttpClient client() {
        return HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .followRedirects(HttpClient.Redirect.ALWAYS).proxy(HttpClient.Builder.NO_PROXY).build();
    }

    private static void send(HttpClient client, String base, boolean async, String method, String scenario)
            throws Exception {
        String path = (async ? "/async/" : "/sync/") + scenario + "/" + method;
        HttpRequest.BodyPublisher body = method.equals("GET") || method.equals("HEAD")
                ? HttpRequest.BodyPublishers.noBody()
                : HttpRequest.BodyPublishers.ofString("payload-" + method);
        HttpRequest request = HttpRequest.newBuilder(URI.create(base + path)).method(method, body).build();
        HttpResponse.BodyHandler<String> handler = HttpResponse.BodyHandlers.ofString();
        try {
            HttpResponse<String> result = async ? client.sendAsync(request, handler).join()
                    : client.send(request, handler);
            System.out.println(path + " " + result.statusCode() + " " + result.body());
        } catch (IOException e) {
            System.out.println(path + " " + e.getClass().getName());
        } catch (CompletionException e) {
            System.out.println(path + " " + e.getCause().getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        String base = "http://127.0.0.1:" + args[0];
        HttpClient client = client();
        for (boolean async : new boolean[]{false, true}) {
            for (String method : new String[]{"GET", "HEAD", "POST", "PUT", "DELETE", "PATCH"}) {
                send(client, base, async, method, "once");
            }
            send(client, base, async, "POST", "redirect");
            send(client, base, async, "POST", "always");
            send(client, base, async, "POST", "partial");
        }
        String value = System.getProperty(PROPERTY);
        boolean enabled = value != null && (value.isEmpty() || value.equalsIgnoreCase("true"));
        System.setProperty(PROPERTY, enabled ? "false" : "true");
        send(client(), base, true, "POST", "snapshot");
    }
}
