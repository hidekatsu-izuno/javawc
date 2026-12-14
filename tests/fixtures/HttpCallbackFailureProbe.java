import java.io.IOException;
import java.net.*;
import java.net.http.*;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletionException;

public class HttpCallbackFailureProbe {
    static class Cookies extends CookieHandler {
        final Exception failure;
        final boolean onResponse;

        Cookies(Exception failure, boolean onResponse) {
            this.failure = failure;
            this.onResponse = onResponse;
        }

        private void fail() throws IOException {
            if (failure instanceof IOException) throw (IOException) failure;
            throw (RuntimeException) failure;
        }

        public Map<String, List<String>> get(URI uri, Map<String, List<String>> headers)
                throws IOException {
            if (!onResponse) fail();
            return Map.of();
        }

        public void put(URI uri, Map<String, List<String>> headers) throws IOException {
            if (onResponse) fail();
        }
    }

    static class Credentials extends Authenticator {
        final RuntimeException failure;

        Credentials(RuntimeException failure) {
            this.failure = failure;
        }

        protected PasswordAuthentication getPasswordAuthentication() {
            throw failure;
        }
    }

    static void check(HttpClient client, HttpRequest request, Exception failure) throws Exception {
        HttpResponse.BodyHandler<String> basic = HttpResponse.BodyHandlers.ofString();
        for (int mode = 0; mode < 3; mode++) {
            try {
                if (mode == 0) client.send(request, basic);
                if (mode == 1) client.send(request, info -> basic.apply(info));
                if (mode == 2) client.sendAsync(request, basic).join();
                throw new AssertionError();
            } catch (Exception e) {
                Throwable cause = e.getCause();
                if (e instanceof CompletionException) {
                    System.out.println("async/" + cause.getClass().getName() + "/" + cause.getMessage()
                            + "/" + (cause == failure) + "/" + (cause.getCause() == failure));
                } else {
                    System.out.println(mode + "/" + e.getClass().getName() + "/" + e.getMessage()
                            + "/" + (e == failure) + "/" + (cause == failure)
                            + "/" + (cause != null && cause.getCause() == failure));
                }
            }
        }
    }

    public static void main(String[] args) throws Exception {
        String base = "http://127.0.0.1:" + args[0];
        HttpRequest request = HttpRequest.newBuilder(URI.create(base + "/body")).build();
        HttpRequest challenge = HttpRequest.newBuilder(URI.create(base + "/auth-failure")).build();
        for (Exception failure : new Exception[]{new IOException("io"),
                new IllegalStateException("state"), new SecurityException("denied")}) {
            for (boolean response : new boolean[]{false, true}) {
                HttpClient client = HttpClient.newBuilder().cookieHandler(new Cookies(failure, response)).build();
                check(client, request, failure);
            }
            if (failure instanceof RuntimeException) {
                HttpClient client = HttpClient.newBuilder()
                        .authenticator(new Credentials((RuntimeException) failure)).build();
                check(client, challenge, failure);
            }
        }
    }
}
