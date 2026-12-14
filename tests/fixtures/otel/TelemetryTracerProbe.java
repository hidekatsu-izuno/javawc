import io.opentelemetry.api.GlobalOpenTelemetry;
import io.opentelemetry.api.OpenTelemetry;
import io.opentelemetry.api.trace.*;
import io.opentelemetry.context.*;

public final class TelemetryTracerProbe {
    public static void main(String[] args) {
        Tracer direct = OpenTelemetry.noop().getTracer("test");
        System.out.println(direct.isEnabled() + "/" + GlobalOpenTelemetry.isSet());
        Tracer global = GlobalOpenTelemetry.getTracer("test", "1.0");
        System.out.println(global.isEnabled() + "/" + GlobalOpenTelemetry.isSet());
        Tracer built = GlobalOpenTelemetry.tracerBuilder("test")
            .setInstrumentationVersion("1.1").setSchemaUrl("https://example.org/").build();
        SpanContext remote = SpanContext.createFromRemoteParent(
            "11111111111111111111111111111111", "2222222222222222",
            TraceFlags.getSampled(), TraceState.getDefault());
        Context parent = Context.root().with(Span.wrap(remote));
        SpanBuilder implicit = global.spanBuilder("operation");
        SpanBuilder explicit = direct.spanBuilder("explicit").setParent(parent);
        System.out.println(explicit.startSpan().getSpanContext() == remote);
        try (Scope ignored = parent.makeCurrent()) {
            Span span = implicit.setAttribute("key", "value").startSpan();
            System.out.println(span.getSpanContext() == remote);
            System.out.println(span.isRecording());
            System.out.println(span.setAttribute("n", 42L).addEvent("tick") == span);
            span.end();
            System.out.println(built.spanBuilder("new").setNoParent().startSpan().getSpanContext().isValid());
            System.out.println(explicit.setParent(Context.root()).startSpan().getSpanContext().isValid());
        }
        System.out.println(implicit.startSpan().getSpanContext() == remote);
        System.out.println(global.spanBuilder("new").startSpan().getSpanContext().isValid());
    }
}
