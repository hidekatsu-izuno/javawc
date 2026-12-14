import io.opentelemetry.api.baggage.*;
import io.opentelemetry.api.trace.*;
import io.opentelemetry.context.*;
import java.util.Map;

public final class TelemetryBaggageProbe {
    static void show(Baggage baggage) {
        System.out.println(baggage.size() + "/" + baggage.isEmpty());
        baggage.forEach((k,v) -> System.out.println(k + "=" + v.getValue() + ";" + v.getMetadata().getValue()));
    }

    public static void main(String[] args) {
        System.out.println(Baggage.fromContextOrNull(Context.root()) == null);
        System.out.println(Baggage.current() == Baggage.empty());
        show(Baggage.empty());
        BaggageBuilder initial = Baggage.builder().put("z", "last").put("b", "before");
        Baggage first = initial.build();
        BaggageEntryMetadata meta = BaggageEntryMetadata.create("source=app;private");
        Baggage second = initial.put("a", "猫 + 😀", meta).put("b", "after")
            .put("empty", "").put("", "ignored").remove("z").build();
        show(first);
        show(second);
        System.out.println(second.getEntry("a").getMetadata().getValue());
        System.out.println(second.getEntryValue("a") + "/" + second.getEntryValue("missing"));
        System.out.println(second.getEntry("missing") == null);
        Baggage copy = second.toBuilder().build();
        System.out.println(second.equals(copy) + "/" + (second.hashCode() == copy.hashCode()));
        System.out.println(second.equals(first));
        System.out.println(second.hashCode() + "/" + Baggage.empty().hashCode() + "/"
            + second.getEntry("a").hashCode() + "/" + meta.hashCode());
        Baggage edited = second.toBuilder().remove("b").put("x", "new").build();
        System.out.println(second.getEntryValue("b") + "/" + edited.getEntryValue("x"));
        Map<String,BaggageEntry> entries = second.asMap();
        System.out.println(entries.get("b").getValue());
        try {
            entries.remove("b");
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        Span span = Span.wrap(SpanContext.create("11111111111111111111111111111111",
            "2222222222222222", TraceFlags.getSampled(), TraceState.getDefault()));
        Context context = Context.root().with(span).with(first);
        try (Scope outer = context.makeCurrent()) {
            System.out.println(Baggage.current() == first);
            try (Scope inner = edited.makeCurrent()) {
                System.out.println(Span.current() == span);
                System.out.println(Baggage.current() == edited);
                System.out.println(Baggage.fromContext(context) == first);
            }
            System.out.println(Baggage.current() == first);
        }
        System.out.println(Baggage.current().isEmpty());
    }
}
