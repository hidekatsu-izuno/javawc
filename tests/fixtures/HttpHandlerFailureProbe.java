import java.io.IOException;
import java.net.ProtocolException;
import java.net.URI;
import java.net.http.*;
import java.util.concurrent.CompletionException;
import javax.net.ssl.*;

public class HttpHandlerFailureProbe {
    static void check(HttpClient client, HttpRequest request, Exception failure) throws Exception {
        HttpResponse.BodyHandler<String> handler = info -> {
            throw new CompletionException(failure);
        };
        try {
            client.send(request, handler);
            throw new AssertionError();
        } catch (Exception e) {
            Throwable cause = e.getCause();
            System.out.println(e.getClass().getName() + "/" + e.getMessage() + "/"
                    + (cause == null ? "-" : cause.getClass().getName())
                    + "/" + (e == failure) + "/" + (cause == failure));
        }
        try {
            client.sendAsync(request, handler).join();
            throw new AssertionError();
        } catch (CompletionException e) {
            System.out.println("async/" + (e.getCause() == failure));
        }
    }

    static void tls(HttpClient client, HttpRequest request, HttpResponse.BodyHandler<String> handler) throws Exception {
        try {
            client.send(request, handler);
            throw new AssertionError();
        } catch (Exception e) {
            Throwable cause = e.getCause();
            System.out.println(e.getClass().getName() + "/" + (cause == null ? "-" : cause.getClass().getName()));
        }
        try {
            client.sendAsync(request, handler).join();
            throw new AssertionError();
        } catch (CompletionException e) {
            System.out.println("async/" + e.getCause().getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        HttpClient client = HttpClient.newHttpClient();
        if (args.length == 2) {
            HttpRequest untrusted = HttpRequest.newBuilder(
                    URI.create("https://127.0.0.1:" + args[0] + "/reject")).build();
            HttpResponse.BodyHandler<String> basic = HttpResponse.BodyHandlers.ofString();
            tls(client, untrusted, basic);
            tls(client, untrusted, info -> basic.apply(info));
            return;
        }
        HttpRequest request = HttpRequest.newBuilder(
                URI.create("http://127.0.0.1:" + args[0] + "/body")).build();
        check(client, request, new IllegalArgumentException("arg"));
        check(client, request, new SecurityException("denied"));
        check(client, request, new SSLHandshakeException("handshake"));
        check(client, request, new SSLException("ssl"));
        check(client, request, new SSLPeerUnverifiedException("peer"));
        check(client, request, new HttpTimeoutException("timeout"));
        check(client, request, new HttpConnectTimeoutException("connect"));
        check(client, request, new java.net.ConnectException("connection"));
        check(client, request, new ProtocolException("protocol"));
        check(client, request, new IOException("io"));
        check(client, request, new IllegalStateException("state"));
        check(client, request, new InterruptedException("interrupted"));
    }
}
