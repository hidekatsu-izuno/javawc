import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpRequest.BodyPublishers;
import java.net.http.HttpResponse.BodyHandlers;

public class HttpRequestHeaderPolicyProbe {
    private static final String PROPERTY = "jdk.httpclient.allowRestrictedHeaders";

    private static HttpRequest.Builder request(String location) {
        return HttpRequest.newBuilder(URI.create(location));
    }

    private static HttpClient client(HttpClient.Version version) {
        return HttpClient.newBuilder().version(version).proxy(HttpClient.Builder.NO_PROXY)
                .followRedirects(HttpClient.Redirect.NORMAL).build();
    }

    private static void tryHeader(HttpRequest.Builder builder, String name, String value) {
        try {
            builder.header(name, value);
            System.out.println("accepted " + name);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getClass().getSimpleName() + " " + e.getMessage());
        }
    }

    private static void wire(String name, HttpClient client, HttpRequest request) throws Exception {
        var response = client.send(request, BodyHandlers.ofString());
        System.out.println(name + " " + response.version() + " " + response.body());
    }

    public static void main(String[] args) throws Exception {
        System.setProperty("java.version", "header-fixture");
        String mode = args[0];
        if (mode.equals("early")) {
            request("http://127.0.0.1/");
            System.setProperty(PROPERTY, "host");
        }
        if (mode.equals("late")) {
            client(HttpClient.Version.HTTP_1_1);
            System.setProperty(PROPERTY, "host");
        }
        String http = "http://127.0.0.1:" + args[1];
        String https = "https://127.0.0.1:" + args[2];
        var builder = request(http + "/echo");
        tryHeader(builder, "Host", "alias.example");
        tryHeader(builder, "Connection", "close");
        tryHeader(builder, "Content-Length", "7");
        tryHeader(builder, "Expect", "fixture-continue");
        tryHeader(builder, "Upgrade", "fixture-upgrade");
        tryHeader(builder, "Bad Name", "test");
        tryHeader(builder, "x-invalid", "snow ☃");
        tryHeader(builder, "X-Trim", "\t  value \t");
        tryHeader(builder, "X-Latin", "café");
        tryHeader(builder, "X-Empty", " \t ");
        builder.header("X-Case", "old").setHeader("x-case", "first").headers("x-Case", "second");
        var sample = builder.POST(BodyPublishers.ofString("request")).build();
        System.out.println("logical trim " + sample.headers().firstValue("X-Trim").get());
        System.out.println("logical empty " + sample.headers().allValues("X-Empty").size()
                + " " + sample.headers().firstValue("X-Empty").get().length());
        System.out.println("logical case " + sample.headers().allValues("x-case"));
        System.out.println("logical UA absent " + !sample.headers().firstValue("User-Agent").isPresent());

        System.setProperty(PROPERTY, "");
        tryHeader(builder, "Host", "second.example");

        var h1 = client(HttpClient.Version.HTTP_1_1);
        wire("wire", h1, sample);
        wire("explicit UA", h1, request(http + "/echo").header("User-Agent", "fixture/explicit").build());
        wire("empty UA", h1, request(http + "/echo").header("User-Agent", "").build());

        boolean allowHost = sample.headers().firstValue("Host").isPresent();
        var redirect = request(http + "/redirect");
        var tls = request(https + "/echo").header("X-Latin", "café");
        if (allowHost) {
            redirect.header("Host", "alias.example");
            tls.header("Host", "alias.example");
        }
        wire("redirect", h1, redirect.build());
        wire("h2c fallback", client(HttpClient.Version.HTTP_2), request(http + "/h2c").build());
        wire("tls h2", client(HttpClient.Version.HTTP_2), tls.build());
    }
}
