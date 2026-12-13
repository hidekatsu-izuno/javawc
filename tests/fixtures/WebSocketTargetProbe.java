import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.WebSocket;
import java.net.http.WebSocketHandshakeException;
import java.util.concurrent.CompletionException;

public class WebSocketTargetProbe {
    public static void main(String[] args) {
        HttpClient client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY).build();
        String host = "127.0.0.1:" + args[0];
        for (String address : new String[] {
                "ws://" + host + "/cafe\u0301?q=e\u0301",
                "ws://name:part@" + host + "/x%2Fy?a=%2B",
                "ws://" + host + "?a=b"
        }) {
            WebSocket.Builder builder = client.newWebSocketBuilder()
                .header("X-WS-Test", "  café  ").subprotocols("demo", "DEMO");
            if (System.getProperty("jdk.httpclient.allowRestrictedHeaders") != null) {
                builder.header("Host", "example.test");
            }
            try {
                builder.buildAsync(URI.create(address), new WebSocket.Listener() {}).join();
                throw new AssertionError("expected a rejected handshake");
            } catch (CompletionException ex) {
                if (!(ex.getCause() instanceof WebSocketHandshakeException)) throw ex;
                WebSocketHandshakeException failure = (WebSocketHandshakeException) ex.getCause();
                System.out.println(failure.getResponse().statusCode());
                System.out.println(failure.getResponse().headers().firstValue("X-Observed").get());
            }
        }
    }
}
