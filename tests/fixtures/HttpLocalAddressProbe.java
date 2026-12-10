import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ProxySelector;
import java.net.URI;
import java.net.UnknownHostException;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;
import java.util.concurrent.CompletionException;

public class HttpLocalAddressProbe {
    private static HttpClient.Builder builder(HttpClient.Version version) {
        return HttpClient.newBuilder().version(version).proxy(HttpClient.Builder.NO_PROXY)
                .connectTimeout(Duration.ofSeconds(4)).followRedirects(HttpClient.Redirect.NORMAL);
    }

    private static HttpRequest request(String address) {
        return HttpRequest.newBuilder(URI.create(address)).timeout(Duration.ofSeconds(8)).build();
    }

    private static void show(String name, HttpResponse<String> response) {
        System.out.println(name + " " + response.statusCode() + " " + response.version() + " " + response.body());
    }

    private static void failure(String name, Throwable error) {
        String result = name + " " + error.getMessage();
        while (error != null) {
            result += " " + error.getClass().getSimpleName();
            error = error.getCause();
        }
        System.out.println(result);
    }

    public static void main(String[] args) throws Exception {
        byte[] raw = {127, 0, 0, 2};
        var local = InetAddress.getByAddress("fixture", raw);
        raw[3] = 42;
        var returned = local.getAddress();
        returned[3] = 99;
        System.out.println(local + " " + local.getHostAddress() + " " + local.getAddress()[3]);
        System.out.println(InetAddress.getByName("127.2").getClass().getSimpleName()
                + " " + InetAddress.getByName("::ffff:127.0.0.2"));
        System.out.println(InetAddress.getLoopbackAddress() + " " + InetAddress.getByName("localhost"));
        try {
            InetAddress.getByAddress((byte[]) null);
        } catch (UnknownHostException expected) {
            System.out.println(expected.getMessage());
        }
        if (args.length == 0) return;

        String plain = "http://127.0.0.1:" + args[0];
        String h2c = "http://127.0.0.1:" + args[1];
        String tls = "https://127.0.0.1:" + args[2];
        var builder = builder(HttpClient.Version.HTTP_1_1);
        var original = builder.build();
        System.out.println("builder " + (builder.localAddress(local) == builder));
        var bound = builder.build();
        var defaulted = builder.localAddress(null).build();
        show("original", original.send(request(plain + "/address"), BodyHandlers.ofString()));
        show("bound", bound.sendAsync(request(plain + "/address"), BodyHandlers.ofString()).join());
        show("redirect", bound.send(request(plain + "/redirect"), BodyHandlers.ofString()));
        show("reset", defaulted.send(request(plain + "/address"), BodyHandlers.ofString()));
        var h2 = builder(HttpClient.Version.HTTP_2).localAddress(local).build();
        show("h2c", h2.send(request(h2c), BodyHandlers.ofString()));
        show("h2c pooled", h2.sendAsync(request(h2c), BodyHandlers.ofString()).join());
        show("tls", h2.send(request(tls), BodyHandlers.ofString()));

        var proxy = builder(HttpClient.Version.HTTP_1_1).localAddress(local)
                .proxy(ProxySelector.of(new InetSocketAddress("127.0.0.1", Integer.parseInt(args[3])))).build();
        show("forward", proxy.send(request("http://fixture.invalid/address"), BodyHandlers.ofString()));
        show("tunnel", proxy.send(request(tls), BodyHandlers.ofString()));
        show("tunnel source", original.send(request("http://127.0.0.1:" + args[3] + "/tunnel"), BodyHandlers.ofString()));

        var v6 = builder(HttpClient.Version.HTTP_1_1).localAddress(InetAddress.getByName("[::1]")).build();
        show("ipv6", v6.send(request("http://[::1]:" + args[4]), BodyHandlers.ofString()));

        var invalid = builder(HttpClient.Version.HTTP_1_1)
                .localAddress(InetAddress.getByName("192.0.2.15")).build();
        try {
            invalid.send(request(plain), BodyHandlers.ofString());
            throw new AssertionError("bind succeeded");
        } catch (IOException expected) {
            failure("sync bind", expected);
        }
        try {
            invalid.sendAsync(request(plain), info -> BodyHandlers.ofString().apply(info)).join();
            throw new AssertionError("bind succeeded");
        } catch (CompletionException expected) {
            failure("async bind", expected.getCause());
        }
    }
}
