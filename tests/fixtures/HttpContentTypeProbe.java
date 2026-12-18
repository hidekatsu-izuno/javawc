import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpHeaders;
import java.util.List;
import java.util.Map;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;

public class HttpContentTypeProbe {
    private static String units(String text) {
        StringBuilder result = new StringBuilder();
        for (int i = 0; i < text.length(); i++) {
            if (i != 0) result.append(',');
            result.append((int) text.charAt(i));
        }
        return result.toString();
    }

    public static void main(String[] args) throws Exception {
        HttpClient client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .proxy(HttpClient.Builder.NO_PROXY).build();
        URI uri = URI.create("http://127.0.0.1:" + args[0] + "/charset");
        for (String[] sample : new String[][]{
                {"utf8", ""}, {"utf8", "UTF-8"}, {"utf8", "unknown"},
                {"utf16", "UTF-16BE"}, {"bom", "UTF-8"}, {"cesu", "CESU-8"}}) {
            HttpRequest.Builder builder = HttpRequest.newBuilder(uri).header("X-Sample", sample[0]);
            if (!sample[1].isEmpty()) builder.header("X-Parameters", "charset=" + sample[1]);
            HttpRequest request = builder.build();
            String text = client.send(request, HttpResponse.BodyHandlers.ofString()).body();
            String async = client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join().body();
            try (var lines = client.send(request, HttpResponse.BodyHandlers.ofLines()).body()) {
                System.out.println(sample[0] + "/" + sample[1] + " " + units(text)
                        + " " + units(async) + " " + units(lines.findFirst().get()));
            }
        }
        String[] parameters = {
            "charset=ISO-8859-1", "CHARSET=\"ISO-8859-1\"", "charset = ISO-8859-1",
            "charset= ISO-8859-1", "charset =ISO-8859-1", "charset=ISO-8859-1; format=flowed",
            "format=flowed;charset=ISO-8859-1", "format=flowed; charset=ISO-8859-1",
            "format=\"a;b\";charset=ISO-8859-1", "charset=\"ISO-8859-1\";format=x",
            "charset=ISO-8859-1,format=x", "charset=unknown", "charset=ISO-8859-1; charset=UTF-8",
            "charset=\"ISO-8859-1", "charset=ISO-8859-1;", "charset=ISO-8859-1 format=x",
            "format=flowed, charset=ISO-8859-1", "format=x;\tcharset=ISO-8859-1",
            "charset=UTF-8; charset=ISO-8859-1", "charset=ISO-8859-1;format=x",
            "format=\"a; charset=UTF-8\"; charset=ISO-8859-1", "charset=\" ISO-8859-1 \"",
            "charset=cp819", "charset=IBM819", "charset=ISO_8859_1", "charset=latin1",
            "charset=windows-1252", "charset=iso8859_1", "charset=ascii", "charset=x-user-defined",
            "charset=default", "charset=ISO_8859-1:1987"
        };
        for (String value : parameters) {
            HttpRequest request = HttpRequest.newBuilder(uri)
                    .header("X-Parameters", value).build();
            String text = client.send(request, HttpResponse.BodyHandlers.ofString()).body();
            String async = client.sendAsync(request, HttpResponse.BodyHandlers.ofString()).join().body();
            String line;
            try (var lines = client.send(request, HttpResponse.BodyHandlers.ofLines()).body()) {
                line = lines.findFirst().get();
            }
            String fixed = client.send(request, HttpResponse.BodyHandlers.ofString(StandardCharsets.UTF_8)).body();
            System.out.println(value + " " + units(text) + " " + units(async)
                    + " " + units(line) + " " + units(fixed));
        }
        // Preserve raw parameter text in the callback too. The HTTP/1.1
        // parser can normalize tabs before handing headers to HttpClient.
        String[] unusual = {
            "\"quoted\", charset=ISO-8859-1",
            "name=\"one, two\", charset=ISO-8859-1",
            "name=one, \"two\", charset=ISO-8859-1",
            "name=one;\tcharset=ISO-8859-1",
            "charset=ISO-8859-1\tformat=flowed",
            "charset=\"ISO-8859-1\"\tformat=flowed",
            "name=\"charset=ascii\",charset=ISO-8859-1",
            "charset=, charset=ISO-8859-1",
            "charset=\"\", charset=ISO-8859-1",
            "name=foo=bar, charset=ISO-8859-1",
            "name=\"foo\",, charset=ISO-8859-1"
        };
        for (String value : unusual) {
            HttpRequest request = HttpRequest.newBuilder(uri).header("X-Parameters", value).build();
            HttpResponse<String> wire = client.send(request, HttpResponse.BodyHandlers.ofString());
            HttpResponse.BodyHandler<String> wrapped = response ->
                HttpResponse.BodyHandlers.ofString().apply(new HttpResponse.ResponseInfo() {
                    public int statusCode() { return response.statusCode(); }
                    public HttpClient.Version version() { return response.version(); }
                    public HttpHeaders headers() {
                        return HttpHeaders.of(Map.of("Content-Type", List.of("text/plain; " + value)),
                                              (k, v) -> true);
                    }
                });
            String custom = client.sendAsync(request, wrapped).join().body();
            System.out.println(value + " " + wire.headers().firstValue("Content-Type").get()
                    .replace("\t", "<tab>") + " " + units(wire.body()) + " " + units(custom));
        }
    }
}
