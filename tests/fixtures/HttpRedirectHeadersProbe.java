import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public class HttpRedirectHeadersProbe {
    public static void main(String[] args) throws Exception {
        UrlRedirectHeadersProbe.main(args);
        String base = "http://127.0.0.1:" + args[1];
        HttpClient client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
                .version(HttpClient.Version.HTTP_1_1).followRedirects(HttpClient.Redirect.NORMAL).build();
        String[] names = {"X-Test", "Referer", "Origin", "Authorization", "Cookie", "Cookie2"};
        for (String destination : new String[]{"same", "other"}) {
            for (int status : new int[]{302, 307}) {
                URI uri = URI.create(base + "/" + destination + "/" + status);
                HttpRequest.Builder builder = HttpRequest.newBuilder(uri)
                        .POST(HttpRequest.BodyPublishers.ofString("data"));
                for (String name : names) builder.header(name, "probe");
                HttpRequest request = builder.build();
                HttpResponse<String> response = status == 307
                        ? client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join()
                        : client.send(request, HttpResponse.BodyHandlers.ofString());
                System.out.println("client " + destination + status + " " + response.body());
            }
        }
    }
}
