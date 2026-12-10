import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.net.Authenticator;
import java.net.PasswordAuthentication;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpRequest.BodyPublishers;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletionException;

public class HttpBasicAuthenticationProbe {
    private static final class Credentials extends Authenticator {
        final List<String> events = new ArrayList<>();
        final String password;

        Credentials(String password) {
            this.password = password;
        }

        @Override
        protected PasswordAuthentication getPasswordAuthentication() {
            var url = getRequestingURL();
            events.add(getRequestorType().name() + " " + getRequestingHost() + " " + getRequestingPort()
                    + " " + getRequestingProtocol() + " " + getRequestingScheme() + " " + getRequestingPrompt()
                    + " " + (getRequestingSite() == null) + " " + url.toExternalForm() + " " + url.getPath()
                    + " " + url.getHost() + " " + url.getPort() + " " + url.getDefaultPort());
            return password == null ? null : new PasswordAuthentication("jörn", password.toCharArray());
        }
    }

    private static HttpRequest.Builder request(String base, String path) {
        return HttpRequest.newBuilder(URI.create(base + path)).timeout(Duration.ofSeconds(5));
    }

    private static HttpClient.Builder client() {
        return HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .followRedirects(HttpClient.Redirect.NORMAL).proxy(HttpClient.Builder.NO_PROXY);
    }

    private static void show(String label, HttpResponse<String> response, Credentials credentials) {
        var previous = response.previousResponse();
        System.out.println(label + " " + response.statusCode() + " " + response.body()
                + " prior=" + (previous.isPresent() ? previous.get().statusCode() : 0)
                + " calls=" + credentials.events.size());
    }

    private static void send(HttpClient client, String base, String path, String label, Credentials credentials)
            throws Exception {
        show(label, client.send(request(base, path).build(), BodyHandlers.ofString()), credentials);
    }

    private static void failure(String base, String path, Credentials credentials, boolean async) throws Exception {
        var client = client().authenticator(credentials).build();
        var request = request(base, path).build();
        try {
            if (async) {
                client.sendAsync(request, BodyHandlers.ofString()).join();
            } else {
                client.send(request, BodyHandlers.ofString());
            }
        } catch (IOException expected) {
            System.out.println("failure " + path + " " + expected.getMessage() + " calls=" + credentials.events.size());
        } catch (CompletionException expected) {
            var cause = expected.getCause();
            System.out.println("failure " + path + " " + cause.getClass().getSimpleName() + " " + cause.getMessage()
                    + " calls=" + credentials.events.size());
        }
    }

    public static void main(String[] args) throws Exception {
        char[] password = {'x', 'y'};
        var value = new PasswordAuthentication("user", password);
        password[0] = 'z';
        value.getPassword()[1] = '!';
        System.out.println("password " + value.getUserName() + " " + value.getPassword()[0] + value.getPassword()[1]
                + " " + Authenticator.RequestorType.valueOf("SERVER").ordinal());
        var credentials = new Credentials("sëcret");
        var builder = client();
        var unconfigured = builder.build();
        System.out.println("builder " + (builder.authenticator(credentials) == builder));
        var client = builder.build();
        System.out.println("authenticator " + unconfigured.authenticator().isEmpty()
                + " " + (client.authenticator().get() == credentials));
        try {
            builder.authenticator(null);
        } catch (NullPointerException expected) {
            System.out.println("null authenticator rejected");
        }
        if (args.length == 0) return;
        String base = "http://127.0.0.1:" + args[0];
        send(unconfigured, base, "/area/first", "unconfigured", credentials);
        send(client, base, "/area/first", "challenge", credentials);
        send(client, base, "/area/second", "cached", credentials);
        send(client, base, "/outside/inspect", "outside path", credentials);
        send(client, base, "/area/cross", "cross origin", credentials);
        send(client, base, "/area/leave", "different path redirect", credentials);
        send(client, base, "/area/same", "same path redirect", credentials);
        var manual = request(base, "/manual/check").header("Authorization", "Basic ZmFrZTp2YWx1ZQ==").build();
        try {
            show("manual", client.send(manual, BodyHandlers.ofString()), credentials);
        } catch (IOException expected) {
            System.out.println("manual " + expected.getMessage() + " calls=" + credentials.events.size());
        }
        var utf = request(base, "/utf/check?query=1").build();
        show("async UTF-8", client.sendAsync(utf, BodyHandlers.ofString()).join(), credentials);
        send(client, base, "/digest/check", "unsupported challenge", credentials);
        int[] opens = {0};
        var upload = request(base, "/body/check").POST(BodyPublishers.ofInputStream(() -> {
            opens[0]++;
            return new ByteArrayInputStream(new byte[] {97, 98, 99});
        })).build();
        show("body retry", client.send(upload, BodyHandlers.ofString()), credentials);
        System.out.println("body publisher opens " + opens[0]);
        for (String event : credentials.events) System.out.println("callback " + event);
        failure(base, "/null/check", new Credentials(null), true);
        failure(base, "/retry/check", new Credentials("wrong"), false);
        failure(base, "/missing/check", new Credentials("wrong"), false);
        if (args.length > 1) {
            var tlsCredentials = new Credentials("s\u00ebcret");
            var secure = client().version(HttpClient.Version.HTTP_2).authenticator(tlsCredentials).build();
            var endpoint = request("https://127.0.0.1:" + args[1], "/secure/check").build();
            var response = secure.sendAsync(endpoint, BodyHandlers.ofString()).join();
            show("TLS " + response.version() + " " + response.sslSession().isPresent(), response, tlsCredentials);
            System.out.println("TLS callback " + tlsCredentials.events.get(0));
        }
    }
}
