import java.net.http.HttpClient;
import java.net.http.HttpResponse;
import java.util.concurrent.TimeUnit;

public class Http2InterruptProbe extends Http2CancelProbe {
    static void interrupt(HttpClient control, String origin, String phase, boolean custom)
            throws Exception {
        String key = phase + "-interrupt-" + custom;
        String base = origin + "/" + key + "/";
        boolean initial = phase.equals("head-initial");
        var client = initial ? prepare(control, base) : connect(control, base);
        var handler = HttpResponse.BodyHandlers.ofString();
        // Keep stream 3 open while interrupting the sender on stream 5.
        var sibling = phase.equals("mux-5") ? client.sendAsync(request(base, "first"), handler) : null;
        if (sibling != null && !control.send(request(base, "first-started"), handler).body().equals("ready"))
            throw new AssertionError("missing sibling");
        HttpResponse.BodyHandler<String> body = custom ? info -> handler.apply(info) : handler;
        var caller = Thread.currentThread();
        var helper = new Thread(() -> {
            try {
                if (!control.send(request(base, "started"), handler).body().equals("ready"))
                    throw new AssertionError("missing target stream");
                caller.interrupt();
            } catch (Exception failure) {
                throw new AssertionError(failure);
            }
        });
        helper.start();
        try {
            client.send(request(base, initial ? "connect" : "wait"), body);
            throw new AssertionError("interrupted request completed");
        } catch (InterruptedException expected) {
            if (Thread.interrupted()) throw new AssertionError("interrupt flag not cleared");
        }
        helper.join();
        String reset = control.send(request(base, "check"), handler).body();
        var again = client.send(request(base, "again"), handler);
        if (again.version() != HttpClient.Version.HTTP_2 || !again.body().equals("reused"))
            throw new AssertionError("connection not reused");
        if (sibling != null && !sibling.get(5, TimeUnit.SECONDS).body()
                .equals("prefix-" + "x".repeat(8192) + "-suffix"))
            throw new AssertionError("sibling body corrupted");
        System.out.println(key + " " + reset + " " + again.body());
    }

    public static void main(String[] args) throws Exception {
        var control = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        String origin = (args.length > 1 ? "https" : "http") + "://127.0.0.1:" + args[0];
        for (String phase : new String[]{"head", "body", "mux-5", "head-initial"}) {
            interrupt(control, origin, phase, false);
            interrupt(control, origin, phase, true);
        }
    }
}
