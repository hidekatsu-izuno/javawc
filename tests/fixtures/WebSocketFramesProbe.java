import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.WebSocket;
import java.nio.ByteBuffer;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;

public class WebSocketFramesProbe implements WebSocket.Listener {
    final CompletableFuture<String> closed = new CompletableFuture<>();
    final StringBuilder events = new StringBuilder();
    final StringBuilder text = new StringBuilder();
    final boolean failClose;

    WebSocketFramesProbe(boolean failClose) {
        this.failClose = failClose;
    }

    public void onOpen(WebSocket ws) {
        events.append(ws.getSubprotocol());
        ws.request(1);
    }

    public CompletionStage<?> onText(WebSocket ws, CharSequence part, boolean last) {
        text.append(part);
        if (last) events.append("|text=").append(text.toString());
        ws.request(1);
        return null;
    }

    public CompletionStage<?> onBinary(WebSocket ws, ByteBuffer part, boolean last) {
        while (part.hasRemaining()) events.append('|').append(part.get() & 255);
        if (last) events.append("|end");
        ws.request(1);
        return CompletableFuture.completedFuture(null);
    }

    public CompletionStage<?> onPing(WebSocket ws, ByteBuffer data) {
        events.append("|ping=").append(data.get());
        ws.request(1);
        return null;
    }

    public CompletionStage<?> onPong(WebSocket ws, ByteBuffer data) {
        events.append("|pong=").append(data.get());
        ws.request(1);
        return null;
    }

    public CompletionStage<?> onClose(WebSocket ws, int code, String reason) {
        closed.complete(events + "|close=" + code + ":" + reason + ":" + ws.isInputClosed());
        if (failClose) return CompletableFuture.failedFuture(new IllegalStateException("done"));
        return null;
    }

    public void onError(WebSocket ws, Throwable error) {
        if (error instanceof java.net.ProtocolException) {
            closed.complete(error.getClass().getName() + ":" + error.getMessage()
                + ":" + error.getCause().getClass().getName() + ":" + error.getCause().getMessage());
        } else if (!closed.completeExceptionally(error)) {
            System.out.println("unexpected error " + error);
        }
    }

    public static void main(String[] args) {
        HttpClient client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY).build();
        String base = (args.length == 1 ? "ws" : "wss") + "://127.0.0.1:" + args[0];
        if (args.length > 1 && args[1].equals("--untrusted")) {
            try {
                client.newWebSocketBuilder().buildAsync(URI.create(base),
                        new WebSocketFramesProbe(false)).join();
                throw new AssertionError("unexpected TLS connection");
            } catch (java.util.concurrent.CompletionException error) {
                if (!(error.getCause() instanceof javax.net.ssl.SSLHandshakeException)) throw error;
                System.out.println(error.getCause().getClass().getName());
            }
            return;
        }
        for (String path : new String[] {"/frames", "/failed", "/invalid", "/utf8", "/client"}) {
            WebSocketFramesProbe listener = new WebSocketFramesProbe(path.equals("/failed"));
            WebSocket ws = client.newWebSocketBuilder().subprotocols("probe")
                .buildAsync(URI.create(base + path), listener).join();
            if (path.equals("/frames")) {
                ws.sendText("abc", false).join();
                ws.sendText("日本", true).join();
                ByteBuffer bytes = ByteBuffer.wrap(new byte[] {9, 10, 11, 12}, 1, 2);
                ws.sendBinary(bytes, false).join();
                System.out.println(bytes.position());
                ws.sendBinary(ByteBuffer.wrap(new byte[] {13}), true).join();
                ByteBuffer extended = ByteBuffer.allocateDirect(256);
                for (int i = 0; i < 256; i++) extended.put((byte)i);
                extended.flip();
                ws.sendBinary(extended, true).join();
                System.out.println(extended.position());
                ws.sendPing(ByteBuffer.wrap(new byte[] {42})).join();
            } else if (path.equals("/client")) {
                ws.sendClose(1000, "bye").join();
                System.out.println(ws.isOutputClosed());
            }
            System.out.println(listener.closed.join());
        }
    }
}
