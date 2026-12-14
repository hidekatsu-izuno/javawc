import io.opentelemetry.api.baggage.Baggage;
import io.opentelemetry.api.baggage.propagation.W3CBaggagePropagator;
import io.opentelemetry.api.trace.*;
import io.opentelemetry.api.trace.propagation.W3CTraceContextPropagator;
import io.opentelemetry.context.*;
import io.opentelemetry.context.propagation.*;
import java.util.*;

@SuppressWarnings("deprecation")
public final class TelemetryCompositeProbe {
    private static final TextMapGetter<Map<String,String>> GET = new TextMapGetter<Map<String,String>>() {
        public String get(Map<String,String> values, String name) { return values.get(name); }
        public Iterable<String> keys(Map<String,String> values) { return values.keySet(); }
    };
    static final ContextKey<String> ORDER = ContextKey.named("order");

    static final class AppPropagator implements TextMapPropagator {
        private final String tag;
        AppPropagator(String tag) { this.tag = tag; }
        public Collection<String> fields() { return Collections.singletonList("application"); }
        public <C> void inject(Context ctx, C carrier, TextMapSetter<C> setter) {
            setter.set(carrier, "application", tag);
        }
        public <C> Context extract(Context ctx, C carrier, TextMapGetter<C> getter) {
            return ctx.with(ORDER, ctx.get(ORDER) + tag);
        }
    }

    public static void main(String[] args) {
        TextMapPropagator bag = W3CBaggagePropagator.getInstance();
        TextMapPropagator trace = W3CTraceContextPropagator.getInstance();
        System.out.println(TextMapPropagator.composite() == TextMapPropagator.noop());
        System.out.println(TextMapPropagator.composite(bag) == bag);
        List<TextMapPropagator> delegates = new ArrayList<>(Arrays.asList(trace, bag, trace));
        TextMapPropagator composite = TextMapPropagator.composite(delegates);
        delegates.clear();
        System.out.println(composite.fields().size());
        for (String name : composite.fields()) System.out.println(name);
        try {
            composite.fields().clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        ContextKey<String> key = ContextKey.named("local");
        Context root = Context.root().with(key, "kept");
        Map<String,String> carrier = new HashMap<>();
        carrier.put("traceparent", "00-0123456789abcdef0123456789abcdef-0123456789abcdef-01");
        carrier.put("baggage", "a=x%20y");
        Context result = composite.extract(root, carrier, GET);
        System.out.println(result.get(key) + "/" + Span.fromContext(result).getSpanContext().isRemote()
            + "/" + Baggage.fromContext(result).getEntryValue("a"));
        carrier.clear();
        TextMapPropagator.composite(bag,trace).inject(result, carrier, Map::put);
        System.out.println(carrier.get("traceparent") + "/" + carrier.get("baggage"));
        System.out.println(composite.extract(root, carrier, null) == root);
        AppPropagator one = new AppPropagator("A");
        TextMapPropagator[] array = {one, new AppPropagator("B"), one};
        TextMapPropagator app = TextMapPropagator.composite(array);
        array[1] = one;
        System.out.println(app.fields().size());
        System.out.println(app.extract(root.with(ORDER, ""), carrier, GET).get(ORDER));
        StringBuilder log = new StringBuilder();
        app.inject(root, log, (out, name, value) -> out.append(value));
        System.out.println(log);
    }
}
