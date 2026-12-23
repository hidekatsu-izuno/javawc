import java.net.ProxySelector;
import java.net.URI;
import java.net.http.*;
import java.time.Duration;

public class HttpRedirectViewsProbe {
    static void inspect(HttpResponse<String> response) {
        HttpRequest sent = response.request();
        HttpHeaders headers = sent.headers();
        System.out.println(response.statusCode() + " " + sent.method() + " " + sent.uri().getPath()
                + " " + sent.bodyPublisher().isPresent() + " " + sent.timeout()
                + " " + headers.allValues("X-Probe"));
        for (String name : new String[]{"Cookie", "Cookie2", "Origin", "Referer",
                "Authorization", "Proxy-Authorization", "Content-Type"}) {
            System.out.println(name + " " + headers.firstValue(name));
        }
    }

    public static void main(String[] args) throws Exception {
        HttpClient client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .proxy(HttpClient.Builder.NO_PROXY).followRedirects(HttpClient.Redirect.ALWAYS).build();
        for (int status : new int[]{301, 302, 303, 307, 308}) {
            var body = HttpRequest.BodyPublishers.ofString("payload");
            var original = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + args[0] + "/start/" + status))
                    .timeout(Duration.ofSeconds(15))
                    .method(status == 303 ? "GET" : "POST", body)
                    .header("X-Probe", "one").header("x-probe", "two")
                    .header("Cookie", "id=test").header("Cookie2", "id=test")
                    .header("Origin", "local").header("Referer", "local")
                    .header("Authorization", "example").header("Proxy-Authorization", "example")
                    .header("Content-Type", "text/plain").build();
            var handler = HttpResponse.BodyHandlers.ofString();
            var finalResponse = status % 2 == 0 ? client.send(original, handler)
                    : client.sendAsync(original, handler).join();
            var middle = finalResponse.previousResponse().get();
            var first = middle.previousResponse().get();
            inspect(first);
            inspect(middle);
            inspect(finalResponse);
            System.out.println((first.request().headers() == middle.request().headers()) + " "
                    + (middle.request().headers() == finalResponse.request().headers()));
            var source = original.headers().allValues("X-Probe");
            var initial = first.request().headers().allValues("X-Probe");
            var next = middle.request().headers().allValues("X-Probe");
            var last = finalResponse.request().headers().allValues("X-Probe");
            System.out.println("forwarded " + (source.get(0) == initial.get(0)) + "/"
                    + (initial == next) + "/" + (initial.get(1) == next.get(1))
                    + "/" + (next == last) + "/" + (source.get(1) == last.get(1)));
            System.out.println(finalResponse.body());
        }
    }
}
