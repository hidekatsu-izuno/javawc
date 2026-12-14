import java.net.http.HttpClient;
import java.net.http.HttpResponse;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public class Http2CancelProbe extends HttpInflightCancelProbe {
    static HttpClient prepare(HttpClient control, String base) throws Exception {
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_2).build();
        var handler = HttpResponse.BodyHandlers.ofString();
        // TLS has no HTTP/1.1 upgrade path to identify the case. Supply it
        // on the control channel before opening the HTTP/2 connection.
        if (base.startsWith("https:") &&
                !control.send(request(base, "prepare"), handler).body().equals("ready"))
            throw new AssertionError("no TLS control channel");
        return client;
    }

    static HttpClient connect(HttpClient control, String base) throws Exception {
        var client = prepare(control, base);
        var first = client.send(request(base, "connect"), HttpResponse.BodyHandlers.ofString());
        if (first.version() != HttpClient.Version.HTTP_2) throw new AssertionError("expected HTTP/2");
        return client;
    }

    static void check(HttpClient control, String base, boolean headers, boolean custom,
                      boolean dependent, boolean interrupt) throws Exception {
        String key = (headers ? "body" : "head") + "-" + custom + "-" + dependent + "-" + interrupt;
        base += "/" + key + "/";
        var client = connect(control, base);
        var handler = HttpResponse.BodyHandlers.ofString();
        var req = request(base, "wait");
        var root = custom ? client.sendAsync(req, info -> handler.apply(info))
                          : client.sendAsync(req, handler);
        var target = dependent ? root.copy() : root;
        if (!control.send(request(base, "started"), handler).body().equals("ready"))
            throw new AssertionError("no HTTP/2 request");
        try {
            root.get(120, TimeUnit.MILLISECONDS);
            throw new AssertionError("server completed early");
        } catch (TimeoutException expected) {}
        boolean cancelled = target.cancel(interrupt);
        String reset = control.send(request(base, "check"), handler).body();
        String again = client.send(request(base, "again"), handler).body();
        System.out.println(key + " " + cancelled + " " + reset + " " + again
                + " " + state(root) + " " + state(target));
    }

    static void multiplex(HttpClient control, String base, boolean later, boolean custom,
                          boolean interrupt) throws Exception {
        String key = "mux-" + (later ? "5" : "3") + "-" + custom + "-" + interrupt;
        base += "/" + key + "/";
        var client = connect(control, base);
        var handler = HttpResponse.BodyHandlers.ofString();
        var first = client.sendAsync(request(base, "first"), handler);
        // Confirm that stream 3 is on the wire before assigning stream 5.
        if (!control.send(request(base, "first-started"), handler).body().equals("ready"))
            throw new AssertionError("stream 3 did not start");
        var req = request(base, "second");
        var second = custom ? client.sendAsync(req, info -> handler.apply(info))
                            : client.sendAsync(req, handler);
        if (!control.send(request(base, "started"), handler).body().equals("ready"))
            throw new AssertionError("stream 5 did not start");
        var target = later ? second : first;
        var sibling = later ? first : second;
        if (target.isDone() || sibling.isDone()) throw new AssertionError("early completion");
        boolean cancelled = target.cancel(interrupt);
        String reset = control.send(request(base, "check"), handler).body();
        // Stream 7 must be admitted before the peer sends the sibling's tail.
        String again = client.send(request(base, "again"), handler).body();
        var kept = sibling.get(5, TimeUnit.SECONDS);
        if (kept.version() != HttpClient.Version.HTTP_2
                || !kept.body().equals("prefix-" + "x".repeat(8192) + "-suffix"))
            throw new AssertionError("sibling body corrupted");
        System.out.println(key + " " + cancelled + " " + reset + " " + again
                + " " + kept.body().length() + " " + state(target));
    }

    public static void main(String[] args) throws Exception {
        var control = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        boolean[] choices = {false, true};
        String base = (args.length > 1 ? "https" : "http") + "://127.0.0.1:" + args[0];
        for (boolean later : choices)
            for (boolean custom : choices)
                for (boolean interrupt : choices)
                    multiplex(control, base, later, custom, interrupt);
        for (boolean headers : choices)
            for (boolean custom : choices)
                for (boolean dependent : choices)
                    for (boolean interrupt : choices)
                        check(control, base, headers, custom, dependent, interrupt);
    }
}
