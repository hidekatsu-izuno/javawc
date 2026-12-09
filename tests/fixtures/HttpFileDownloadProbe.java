import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.nio.file.OpenOption;
import java.nio.file.Path;
import java.time.Duration;
import java.util.concurrent.CompletionException;

import static java.nio.file.StandardOpenOption.*;

public class HttpFileDownloadProbe {
    private static HttpRequest request(String server, String endpoint) {
        return HttpRequest.newBuilder(URI.create(server + "/" + endpoint))
                .timeout(Duration.ofSeconds(6)).build();
    }

    private static String reason(Throwable error) {
        while (error.getCause() != null) {
            error = error.getCause();
        }
        return error.getClass().getSimpleName() + " " + error.getMessage();
    }

    public static void main(String[] args) throws Exception {
        var server = "http://127.0.0.1:" + args[0];
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .followRedirects(HttpClient.Redirect.NORMAL).build();
        var directory = Path.of("downloads");
        OpenOption[] options = {CREATE_NEW, READ, WRITE};
        var handler = BodyHandlers.ofFileDownload(directory, options);
        options[0] = DELETE_ON_CLOSE;

        var response = client.send(request(server, "redirect"), handler);
        System.out.println("redirect " + response.statusCode() + " "
                + response.previousResponse().get().statusCode() + " " + response.body());
        var quoted = client.sendAsync(request(server, "quoted"), handler).join();
        System.out.println("quoted " + quoted.body());
        var windows = client.send(request(server, "windows"), handler);
        System.out.println("windows " + windows.body());
        var fallback = client.send(request(server, "fallback"), handler);
        System.out.println("fallback " + fallback.body());
        var first = client.send(request(server, "duplicate"), handler);
        System.out.println("duplicate " + first.body());

        for (String name : new String[]{"missing", "inline", "extended", "prohibited",
                "malformed", "token", "space"}) {
            try {
                client.sendAsync(request(server, name), handler).join();
                System.out.println(name + " unexpectedly accepted");
            } catch (CompletionException error) {
                System.out.println(name + " " + reason(error));
            }
        }
        try {
            client.send(request(server, "plain"), BodyHandlers.ofFileDownload(Path.of(""), WRITE));
            System.out.println("empty unexpectedly accepted");
        } catch (IOException | IllegalArgumentException error) {
            System.out.println("empty " + reason(error));
        }

        for (String name : new String[]{"absent", "downloads/plain.txt"}) {
            try {
                BodyHandlers.ofFileDownload(Path.of(name), WRITE);
                System.out.println(name + " unexpectedly accepted");
            } catch (IllegalArgumentException error) {
                System.out.println(name + " " + reason(error));
            }
        }
        try {
            BodyHandlers.ofFileDownload(directory, DELETE_ON_CLOSE);
            System.out.println("delete unexpectedly accepted");
        } catch (IllegalArgumentException error) {
            System.out.println("delete " + reason(error));
        }
    }
}
