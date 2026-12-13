import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;

public class HttpTargetProbe {
    static void show(HttpResponse<String> response, URI original) {
        System.out.println(response.statusCode() + "|" + response.body());
        System.out.println(response.uri().equals(original) + "|"
                + response.uri().getRawUserInfo() + "|" + response.uri().getRawPath()
                + "|" + response.uri().getRawQuery() + "|" + response.uri().getRawFragment());
        if (response.previousResponse().isPresent()) {
            System.out.println(response.previousResponse().get().uri().equals(original));
        }
    }

    public static void main(String[] args) throws Exception {
        String host = "127.0.0.1:" + args[0];
        HttpClient client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
                .version(HttpClient.Version.HTTP_1_1).followRedirects(HttpClient.Redirect.ALWAYS).build();
        URI base = new URI("http", host, "/api/", null, null).parseServerAuthority();
        URI target = base.resolve("old/../key:part/%2F?x=%2B#client");
        URI relative = base.relativize(target);
        System.out.println(relative + "|" + relative.isAbsolute() + "|" + relative.isOpaque());
        URI rebuilt = base.resolve(relative);
        HttpRequest roundTrip = HttpRequest.newBuilder(rebuilt).header("X-Target", "echo").build();
        HttpResponse<String> reply = client.send(roundTrip, HttpResponse.BodyHandlers.ofString());
        System.out.println(target.compareTo(reply.uri()));
        show(reply, target);
        show(client.sendAsync(roundTrip, HttpResponse.BodyHandlers.ofString()).join(), target);
        for (String suffix : new String[] {
                host + "/cafe\u0301?q=e\u0301", host + "/empty?#fragment",
                "name:part@" + host + "/x%2Fy?a=%2B#ignored", "@" + host + "?x=y",
                "user%40name@" + host + "/cafe%CC%81?x=1?", host + "/x@y?a=@b",
                "first@" + host + "/target-relative", "first@" + host + "/target-other"
        }) {
            URI address = URI.create("http://" + suffix);
            HttpRequest.Builder builder = HttpRequest.newBuilder(address).header("X-Target", "echo");
            if (address.getPath().startsWith("/target-")) builder.header("Cookie", "test=value");
            HttpRequest request = builder.build();
            show(client.send(request, HttpResponse.BodyHandlers.ofString()), address);
            show(client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join(), address);
        }
    }
}
