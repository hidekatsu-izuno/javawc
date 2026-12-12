public class HttpApiAvailabilityProbe {
    public static void main(String[] args) {
        for (String name : new String[] {
                "java.net.HttpURLConnection", "java.net.http.HttpClient",
                "java.net.http.HttpRequest$Builder", "java.net.http.HttpResponse",
                "java.net.http.HttpHeaders", "java.net.http.WebSocket"
        }) {
            try {
                System.out.println(Class.forName(name).getName());
            } catch (ClassNotFoundException missing) {
                System.out.println("missing " + name);
            }
        }
    }
}
