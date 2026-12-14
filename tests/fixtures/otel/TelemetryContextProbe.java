import io.opentelemetry.api.GlobalOpenTelemetry;
import io.opentelemetry.api.OpenTelemetry;
import io.opentelemetry.context.*;

public final class TelemetryContextProbe {
    public static void main(String[] args) throws Exception {
        GlobalOpenTelemetry.getOrNoop();
        System.out.println("after getOrNoop=" + GlobalOpenTelemetry.isSet());
        GlobalOpenTelemetry.get();
        System.out.println("after get=" + GlobalOpenTelemetry.isSet());
        try { GlobalOpenTelemetry.set(OpenTelemetry.noop()); }
        catch (IllegalStateException expected) { System.out.println("late set rejected"); }
        GlobalOpenTelemetry.resetForTest();
        System.out.println("reset=" + GlobalOpenTelemetry.isSet());
        GlobalOpenTelemetry.set(OpenTelemetry.noop());
        System.out.println("set=" + GlobalOpenTelemetry.isSet());
        ContextKey<String> key = ContextKey.<String>named("id");
        ContextKey<String> other = ContextKey.<String>named("id");
        Context parent = Context.current();
        Context ctx = parent.with(key,"one").with(other,"two");
        try (Scope scope = ctx.makeCurrent()) {
            System.out.println("same-name keys=" + Context.current().get(key) + "," + Context.current().get(other));
            try (Scope nested = ctx.with(key, "nested").makeCurrent()) {
                System.out.println("nested=" + Context.current().get(key));
            }
            System.out.println("outer=" + Context.current().get(key));
            Thread plain = new Thread(() -> System.out.println("plain=" + Context.current().get(key)));
            plain.start();
            plain.join();
            Thread t = new Thread(ctx.wrap((Runnable) () -> System.out.println("wrapped=" + Context.current().get(key))));
            t.start();
            t.join();
        }
        try {
            ctx.wrap((Runnable) () -> {
                System.out.println("throwing=" + Context.current().get(key));
                throw new IllegalArgumentException();
            }).run();
        } catch (IllegalArgumentException expected) {
            System.out.println("propagated");
        }
        System.out.println("restored=" + (parent == Context.current()));
    }
}
