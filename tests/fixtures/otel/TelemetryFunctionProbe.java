import io.opentelemetry.context.Context;
import io.opentelemetry.context.ContextKey;
import io.opentelemetry.context.Scope;
import java.io.IOException;
import java.util.concurrent.Callable;
import java.util.function.*;

public final class TelemetryFunctionProbe {
    private static final ContextKey<String> KEY = ContextKey.named("task");

    private static String current() {
        return Context.current().get(KEY);
    }

    public static void main(String[] args) throws Exception {
        Context captured = Context.root().with(KEY, "captured");
        Context outer = Context.root().with(KEY, "outer");
        Callable<String> task = captured.wrap((Callable<String>) TelemetryFunctionProbe::current);
        Supplier<String> supplier = captured.wrapSupplier(TelemetryFunctionProbe::current);
        Function<String, String> one = captured.wrapFunction(x -> current() + "/" + x);
        BiFunction<String, String, String> two =
                captured.wrapFunction((x, y) -> current() + "/" + x + "/" + y);
        Consumer<String> consume = captured.wrapConsumer(x -> System.out.println(current() + x));
        BiConsumer<String, String> both =
                captured.wrapConsumer((x, y) -> System.out.println(current() + x + y));
        try (Scope scope = outer.makeCurrent()) {
            System.out.println(task.call() + "/" + supplier.get() + "/" + current());
            System.out.println(one.apply(null) + "/" + two.apply("a", "b") + "/" + current());
            consume.accept("1");
            both.accept("2", "3");
            System.out.println(current());
            IOException failure = new IOException("expected");
            try {
                captured.wrap((Callable<String>) () -> {
                    System.out.println(current());
                    throw failure;
                }).call();
                throw new AssertionError();
            } catch (IOException e) {
                System.out.println((e == failure) + "/" + current());
            }
            Thread thread = new Thread(() -> System.out.println(supplier.get() + "/" + current()));
            thread.start();
            thread.join();
        }
        try {
            captured.wrapConsumer((BiConsumer<String, String>) null);
            throw new AssertionError();
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }
        System.out.println(current());
    }
}
