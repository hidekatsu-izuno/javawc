import io.opentelemetry.api.GlobalOpenTelemetry;
import io.opentelemetry.api.OpenTelemetry;
import io.opentelemetry.api.trace.*;
import io.opentelemetry.api.trace.propagation.W3CTraceContextPropagator;
import io.opentelemetry.context.Context;
import io.opentelemetry.context.propagation.*;
import java.util.HashMap;
import java.util.Map;

public final class TelemetryPropagationProbe {
    public static void main(String[] args) {
        SpanContext sc = SpanContext.createFromRemoteParent(
            "11111111111111111111111111111111", "2222222222222222",
            TraceFlags.getSampled(), TraceState.getDefault());
        Context context = Context.current().with(Span.wrap(sc));
        Map<String,String> carrier = new HashMap<>();
        TextMapPropagator noop = OpenTelemetry.noop().getPropagators().getTextMapPropagator();
        System.out.println(noop == TextMapPropagator.noop());
        System.out.println(noop.fields().isEmpty());
        noop.inject(context, carrier, Map::put);
        System.out.println(carrier.isEmpty());
        System.out.println(noop.extract(context, carrier, null) == context);
        System.out.println(GlobalOpenTelemetry.isSet());
        TextMapPropagator w3c = W3CTraceContextPropagator.getInstance();
        ContextPropagators configured = ContextPropagators.create(w3c);
        GlobalOpenTelemetry.set(OpenTelemetry.propagating(configured));
        System.out.println(GlobalOpenTelemetry.getPropagators() == configured);
        TextMapPropagator global = GlobalOpenTelemetry.get().getPropagators().getTextMapPropagator();
        System.out.println(global == w3c);
        global.inject(context, carrier, Map::put);
        System.out.println(carrier.get("traceparent"));
        System.out.println(GlobalOpenTelemetry.getTracer("test").isEnabled());
    }
}
