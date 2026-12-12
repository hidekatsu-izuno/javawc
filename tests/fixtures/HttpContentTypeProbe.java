import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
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
            HttpRequest request = HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + args[0] + "/charset"))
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
    }
}
