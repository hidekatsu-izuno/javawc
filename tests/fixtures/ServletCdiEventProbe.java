package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.*;
import jakarta.enterprise.event.Startup;
import jakarta.enterprise.event.Shutdown;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.util.Nonbinding;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiEventProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Route {
        String value();
        @Nonbinding String comment() default "";
    }

    public static class West implements Route {
        public String value() { return "west"; }
        public String comment() { return "chosen at runtime"; }
        public Class<Route> annotationType() { return Route.class; }
    }

    public static class Message { String trace = ""; }
    public static class Special extends Message {}
    public static class Broken {}
    public static class Envelope<T> { String trace = ""; }

    @Dependent
    public static class Stamp {
        static int starts;
        public static void start(@Observes Startup event) { starts++; }
        public static void stop(@Observes Shutdown event) { System.out.println("cdi-events-shutdown"); }
        String text() { return "I"; }
    }

    @ApplicationScoped
    public static class Listener {
        public void conditional(@Observes(notifyObserver = Reception.IF_EXISTS) @Priority(5) Message m) {
            m.trace += "C";
        }

        public void normal(@Observes @Priority(10) Message m) { m.trace += "N"; }
        public void defaults(@Observes @Default @Priority(20) Message m) { m.trace += "D"; }
        public void east(Stamp stamp, @Observes @Route("east") @Priority(30) Message m) {
            m.trace += stamp.text() + "E";
        }
        public void west(@Observes @Route("west") Message m) { m.trace += "W"; }
        private void special(@Observes @Priority(40) Special m) { m.trace += "S"; }
        public void async(@ObservesAsync Message m) { m.trace += "A"; }
        public void failureAsync(@ObservesAsync Broken event) { throw new IllegalStateException(); }
        public void failure(@Observes Broken event) throws IOException { throw new IOException("failed"); }
        public void envelope(@Observes Envelope<String> e) { e.trace += "G"; }
        public void array(@Observes int[] e) { e[0]++; }
        public void number(@Observes Envelope<Integer> e) { e.trace += "X"; }
    }

    @Inject Event<Message> ordinary;
    @Inject @Route("east") Event<Message> eastern;
    @Inject @Any Event<Object> any;
    @Inject Event<Envelope<String>> generic;
    @Inject Event<int[]> array;

    public String result() {
        Message first = new Message();
        ordinary.fire(first);
        Message second = new Special();
        eastern.fire(second);
        Message third = new Special();
        any.select(Message.class).fire(third);
        Message fourth = new Message();
        any.select(new West()).fire(fourth);
        Envelope<String> envelope = new Envelope<>();
        generic.fire(envelope);
        int[] payload = new int[1];
        array.fire(payload);
        String cause = "";
        try { any.fire(new Broken()); }
        catch (ObserverException ex) { cause = ex.getCause().getMessage(); }
        NotificationOptions.Builder builder = NotificationOptions.builder().setExecutor(Runnable::run).set("key", "before");
        NotificationOptions options = builder.build();
        builder.set("key", "after");
        Message async = ordinary.fireAsync(new Message(), options).toCompletableFuture().join();
        Message standard = ordinary.fireAsync(new Message()).toCompletableFuture().join();
        boolean rejected = false;
        try { any.fireAsync(new Broken(), options).toCompletableFuture().join(); }
        catch (java.util.concurrent.CompletionException failure) { rejected = true; }
        return Stamp.starts + "/" + first.trace + "/" + second.trace + "/" + third.trace + "/" + fourth.trace + "/" + envelope.trace + payload[0] +
            "/" + async.trace + standard.trace + "/" + rejected + "/" + options.get("key") + "/" + cause;
    }

    protected void doGet(HttpServletRequest req, HttpServletResponse resp) throws IOException {
        resp.getWriter().println(result());
    }
}
