import java.io.UncheckedIOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpHeaders;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.WebSocket;
import java.nio.file.FileSystems;
import java.nio.file.Path;
import java.nio.file.attribute.UserPrincipalNotFoundException;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletionException;

public class HttpExceptionDetailProbe {
    private static void request(String text) {
        try {
            HttpRequest.newBuilder(URI.create(text));
            throw new AssertionError("accepted invalid URI");
        } catch (IllegalArgumentException invalid) {
            System.out.println(invalid.getMessage());
        }
    }

    private static void socket(HttpClient client, String text) {
        try {
            client.newWebSocketBuilder().buildAsync(URI.create(text), new WebSocket.Listener() {}).join();
            throw new AssertionError("accepted invalid WebSocket URI");
        } catch (CompletionException failure) {
            if (!(failure.getCause() instanceof IllegalArgumentException)) throw failure;
            System.out.println(failure.getCause().getMessage());
        }
    }

    private static void download() {
        HttpResponse.ResponseInfo info = new HttpResponse.ResponseInfo() {
            public int statusCode() { return 200; }
            public HttpClient.Version version() { return HttpClient.Version.HTTP_1_1; }
            public HttpHeaders headers() {
                return HttpHeaders.of(Map.of("X-Probe", List.of("detail-value")), (k, v) -> true);
            }
        };
        try {
            HttpResponse.BodyHandlers.ofFileDownload(Path.of("downloads")).apply(info);
            throw new AssertionError("accepted missing Content-Disposition");
        } catch (UncheckedIOException invalid) {
            String message = invalid.getCause().getMessage();
            System.out.println("download " + message.contains("200") + " " + message.contains("detail-value"));
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 0) System.setProperty("jdk.includeInExceptions", args[0]);
        request("https:/missing-host?query=first");
        System.setProperty("jdk.includeInExceptions", "userInfo");
        request("http://bad_host/path?query=second");
        request("ftp://example.org");
        var client = HttpClient.newHttpClient();
        socket(client, "ws:/missing-host?query=third");
        socket(client, "wss://example.org/path#fragment");
        socket(client, "https://example.org");
        download();
        try {
            FileSystems.getDefault().getUserPrincipalLookupService()
                    .lookupPrincipalByName("javawc-missing-account-82d1");
            throw new AssertionError("unexpected account");
        } catch (UserPrincipalNotFoundException missing) {
            System.out.println("account=" + missing.getName());
        }
    }
}
