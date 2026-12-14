import java.io.IOException;
import java.net.CookieHandler;
import java.net.CookieManager;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.WebSocket;
import java.net.http.WebSocketHandshakeException;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletionException;

public class WebSocketCookieProbe {
    static final class Trace extends CookieHandler {
        public Map<String, List<String>> get(URI uri, Map<String, List<String>> headers)
                throws IOException {
            System.out.println("get " + uri.getScheme() + " " + uri.getPath()
                    + " " + headers.get("Cookie") + " " + headers.containsKey("Sec-WebSocket-Key")
                    + " " + headers.containsKey("Sec-WebSocket-Version")
                    + " " + headers.containsKey("Sec-WebSocket-Protocol")
                    + " " + headers.containsKey("Upgrade"));
            if (uri.getPath().equals("/fail-get")) throw new IOException("get failed");
            return Map.of("Cookie", List.of("a=alpha", "b=beta"));
        }

        public void put(URI uri, Map<String, List<String>> headers) throws IOException {
            System.out.println("put " + uri.getScheme() + " " + uri.getPath()
                    + " " + headers.get("Set-Cookie"));
            if (uri.getPath().equals("/fail-put")) throw new IOException("put failed");
        }
    }

    static void connect(HttpClient client, String base, String path) {
        var builder = client.newWebSocketBuilder().subprotocols("probe");
        if (path.equals("/trace")) builder.header("Cookie", "user=1");
        try {
            var socket = builder.buildAsync(URI.create(base + path), new WebSocket.Listener() {}).join();
            System.out.println("open " + socket.getSubprotocol());
            socket.abort();
        } catch (CompletionException ex) {
            var error = ex.getCause();
            if (error instanceof WebSocketHandshakeException) {
                System.out.println("rejected " + ((WebSocketHandshakeException) error).getResponse().statusCode());
            } else System.out.println(error);
        }
    }

    public static void main(String[] args) {
        String base = (args.length == 1 ? "ws" : "wss") + "://127.0.0.1:" + args[0];
        var client = HttpClient.newBuilder().cookieHandler(new Trace()).build();
        for (String path : new String[]{"/trace", "/reject", "/fail-get", "/fail-put"})
            connect(client, base, path);
        var manager = HttpClient.newBuilder().cookieHandler(new CookieManager()).build();
        connect(manager, base, "/seed");
        connect(manager, base, "/again");
    }
}
