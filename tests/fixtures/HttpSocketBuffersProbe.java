import java.net.InetSocketAddress;
import java.net.ProxySelector;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;

public class HttpSocketBuffersProbe {
    static HttpClient client(ProxySelector proxy) {
        return HttpClient.newBuilder().proxy(proxy).version(HttpClient.Version.HTTP_1_1)
                .connectTimeout(Duration.ofSeconds(5)).build();
    }

    static void send(HttpClient client, String target, boolean async) throws Exception {
        HttpRequest request = HttpRequest.newBuilder(URI.create(target))
                .timeout(Duration.ofSeconds(10)).build();
        HttpResponse.BodyHandler<String> handler = HttpResponse.BodyHandlers.ofString();
        String body = async ? client.sendAsync(request, handler).join().body()
                : client.send(request, handler).body();
        System.out.println(body);
    }

    public static void main(String[] args) throws Exception {
        String plain = "http://127.0.0.1:" + args[0];
        String tls = "https://127.0.0.1:" + args[1];
        HttpClient direct = client(HttpClient.Builder.NO_PROXY);
        HttpClient proxy = client(ProxySelector.of(new InetSocketAddress("127.0.0.1",
                Integer.parseInt(args[0]))));
        System.setProperty("jdk.httpclient.receiveBufferSize", "0x4000");
        System.setProperty("jdk.httpclient.sendBufferSize", "32768");
        send(direct, plain + "/direct", false);
        send(direct, tls + "/tls", true);
        send(proxy, "http://example.invalid/proxy", true);
        send(proxy, tls + "/tunnel", false);
        System.setProperty("jdk.httpclient.receiveBufferSize", "32768");
        System.setProperty("jdk.httpclient.sendBufferSize", "0x4000");
        send(direct, plain + "/changed", true);
        send(direct, tls + "/changed-tls", false);
        send(proxy, "http://example.invalid/changed-proxy", false);
        send(proxy, tls + "/changed-tunnel", true);
        System.setProperty("jdk.httpclient.receiveBufferSize", "-1");
        System.setProperty("jdk.httpclient.sendBufferSize", "0");
        send(direct, plain + "/defaults", false);
        System.setProperty("jdk.httpclient.receiveBufferSize", "not-an-int");
        System.setProperty("jdk.httpclient.sendBufferSize", "16384");
        send(direct, plain + "/send-only", true);
    }
}
