import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.WebSocket;
import java.util.concurrent.CompletionException;

public class WebSocketValidationProbe {
    private static final WebSocket.Listener LISTENER = new WebSocket.Listener() {};

    static void check(WebSocket.Builder builder, String uri) {
        try {
            builder.buildAsync(URI.create(uri), LISTENER).join();
            throw new AssertionError("expected validation failure");
        } catch (CompletionException e) {
            Throwable cause = e.getCause();
            System.out.println(cause.getClass().getName() + " " + cause.getMessage());
        }
    }

    public static void main(String[] args) {
        HttpClient client = HttpClient.newHttpClient();
        String local = "ws://127.0.0.1/";
        for (String uri : new String[] {"http://localhost/path", "/relative", "ws:/path",
                "ws://bad_host/path", "ws://localhost/path#fragment", "ws://localhost/#"}) {
            check(client.newWebSocketBuilder().subprotocols("bad token"), uri);
        }
        for (String name : new String[] {"Host", "Connection", "Upgrade", "Sec-WebSocket-Key",
                "sec-websocket-protocol", "invalid name"}) {
            check(client.newWebSocketBuilder().header(name, "value").subprotocols("bad token"), local);
        }
        for (String value : new String[] {"  café ", "日本語", "a\rb", "\nline"}) {
            check(client.newWebSocketBuilder().header("X-Test", value).subprotocols("bad token"), local);
        }
        check(client.newWebSocketBuilder().subprotocols("demo", "demo"), local);
        check(client.newWebSocketBuilder().subprotocols("demo", "DEMO", "bad token"), local);
    }
}
