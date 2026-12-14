public class HttpReleaseProbe {
    public static void main(String[] args) {
        for (String type : new String[]{
                "java.net.Authenticator", "java.net.HttpCookie",
                "java.net.http.HttpClient", "java.net.http.WebSocket",
                "jdk.internal.net.http.HttpClientFacade", "jdk.internal.net.http.HttpClientBuilderImpl",
                "jdk.internal.net.http.HttpRequestBuilderImpl", "jdk.internal.net.http.HttpResponseImpl"}) {
            try {
                System.out.println(Class.forName(type, false, HttpReleaseProbe.class.getClassLoader()).getName());
            } catch (ClassNotFoundException e) {
                System.out.println("missing " + type);
            }
        }
    }
}
