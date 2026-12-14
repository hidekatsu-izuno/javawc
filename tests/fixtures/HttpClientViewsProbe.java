import java.net.Authenticator;
import java.net.CookieManager;
import java.net.http.HttpClient;
import java.time.Duration;
import java.util.Optional;
import java.util.concurrent.Executor;

public class HttpClientViewsProbe {
    private static void describe(Object value) {
        Class<?> type = value.getClass();
        System.out.println(type.getName() + " " + type.getModifiers() + " "
                + type.getSuperclass().getName());
    }

    private static void setting(Optional<?> first, Optional<?> second, Object expected) {
        System.out.println(first.isPresent() + " " + (first.orElse(null) == expected) + " "
                + (first == second) + " " + (first == Optional.empty()));
    }

    private static void inspect(HttpClient client, Duration timeout, CookieManager cookies,
                                Authenticator auth, Executor executor) {
        describe(client);
        System.out.println(client.version() + " " + client.followRedirects());
        setting(client.connectTimeout(), client.connectTimeout(), timeout);
        setting(client.cookieHandler(), client.cookieHandler(), cookies);
        setting(client.authenticator(), client.authenticator(), auth);
        setting(client.executor(), client.executor(), executor);
        setting(client.proxy(), client.proxy(), cookies == null ? null : HttpClient.Builder.NO_PROXY);
    }

    public static void main(String[] args) {
        var builder = HttpClient.newBuilder();
        describe(builder);
        var defaults = builder.build();
        inspect(HttpClient.newHttpClient(), null, null, null, null);
        var timeout = Duration.ofMillis(500);
        var cookies = new CookieManager();
        var auth = new Authenticator() {};
        Executor direct = Runnable::run;
        var first = builder.connectTimeout(timeout).cookieHandler(cookies).executor(direct)
                .proxy(HttpClient.Builder.NO_PROXY).authenticator(auth)
                .version(HttpClient.Version.HTTP_1_1).followRedirects(HttpClient.Redirect.NORMAL)
                .build();
        var updated = Duration.ofSeconds(2);
        var second = builder.connectTimeout(updated).followRedirects(HttpClient.Redirect.ALWAYS)
                .version(HttpClient.Version.HTTP_2).build();
        inspect(first, timeout, cookies, auth, direct);
        inspect(second, updated, cookies, auth, direct);
        inspect(defaults, null, null, null, null);
    }
}
