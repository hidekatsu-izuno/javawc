import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.util.Optional;

public class HttpResponseViewsProbe {
    private static HttpResponse.ResponseInfo info;

    private static void describe(Object value) {
        System.out.println(value.getClass().getName() + " " + value.getClass().getModifiers());
    }

    public static void main(String[] args) throws Exception {
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .followRedirects(HttpClient.Redirect.ALWAYS).build();
        var request = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + args[0] + "/history")).build();
        HttpResponse.BodyHandler<String> handler = details -> {
            info = details;
            return HttpResponse.BodySubscribers.ofString(StandardCharsets.UTF_8);
        };
        var response = client.send(request, handler);
        describe(info);
        System.out.println(info.statusCode() + " " + info.version() + " "
                + (info.headers() == response.headers()));
        while (true) {
            describe(response);
            System.out.println(response.statusCode() + " " + response.uri().getPath()
                    + " " + response.version() + " " + response.body());
            var previous = response.previousResponse();
            System.out.println((previous == response.previousResponse()) + " "
                    + (response.sslSession() == response.sslSession()) + " "
                    + (response.sslSession() == Optional.<javax.net.ssl.SSLSession>empty()));
            if (previous.isEmpty()) {
                System.out.println(previous == Optional.<HttpResponse<String>>empty());
                break;
            }
            response = previous.get();
        }
    }
}
