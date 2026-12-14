import io.opentelemetry.api.trace.*;
import io.opentelemetry.api.trace.propagation.W3CTraceContextPropagator;
import io.opentelemetry.context.*;
import io.opentelemetry.context.propagation.*;
import java.util.*;

@SuppressWarnings("deprecation")
public final class TelemetryTraceProbe {
    private static final String TRACE = "0123456789abcdef0123456789abcdef";
    private static final String SPAN = "0123456789abcdef";
    private static final TextMapGetter<Map<String,String>> GETTER = new TextMapGetter<Map<String,String>>() {
        public String get(Map<String,String> carrier, String name) { return carrier.get(name); }
        public Iterable<String> keys(Map<String,String> carrier) { return carrier.keySet(); }
    };

    static void describe(SpanContext sc) {
        System.out.println(sc.getTraceId() + "/" + sc.getSpanId() + "/" + sc.isValid()
            + "/" + sc.isRemote() + "/" + sc.isSampled() + "/" + sc.getTraceFlags().asHex());
    }

    public static void main(String[] args) {
        System.out.println(TraceId.getLength() + "/" + SpanId.getLength() + "/" + TraceFlags.getLength());
        System.out.println(TraceId.isValid(TRACE) + "/" + SpanId.isValid(SPAN));
        System.out.println(TraceId.isValid(TraceId.getInvalid()) + "/" + SpanId.isValid(SpanId.getInvalid()));
        for (byte b : new byte[] {0, 1, 2, 3, 16, -1, -128}) {
            TraceFlags f = TraceFlags.fromByte(b);
            System.out.println(f == TraceFlags.fromByte(b));
            System.out.println(f.asByte() + "/" + f.isSampled() + "/" + f.isTraceIdRandom() + "/" + f.asHex());
        }
        System.out.println(TraceFlags.getDefault() == TraceFlags.fromByte((byte)0));
        System.out.println(TraceFlags.getSampled() == TraceFlags.fromByte((byte)1));
        Context root = Context.root();
        System.out.println(Span.fromContextOrNull(root) == null);
        describe(Span.current().getSpanContext());
        SpanContext remote = SpanContext.createFromRemoteParent(TRACE, SPAN,
            TraceFlags.getSampled(), TraceState.getDefault());
        Span span = Span.wrap(remote);
        span.end();
        Context bound = root.with(span);
        try (Scope scope = span.makeCurrent()) {
            System.out.println(Span.current() == span);
            System.out.println(Span.current().isRecording());
            describe(Span.current().getSpanContext());
        }
        System.out.println(Span.current() == Span.getInvalid());
        describe(SpanContext.create("bad", SPAN, TraceFlags.getDefault(), TraceState.getDefault()));
        describe(SpanContext.create(TRACE, "0000000000000000", TraceFlags.getSampled(), TraceState.getDefault()));
        TextMapPropagator codec = W3CTraceContextPropagator.getInstance();
        System.out.println(codec.fields().size() + "/" + codec.fields().contains("traceparent")
            + "/" + codec.fields().contains("tracestate"));
        Map<String,String> headers = new HashMap<>();
        codec.inject(root, headers, Map::put);
        System.out.println(headers.isEmpty());
        codec.inject(bound, headers, Map::put);
        String value = headers.get("traceparent");
        System.out.println(value);
        headers.put("traceparent", "bad");
        System.out.println(codec.extract(bound, headers, GETTER) == bound);
        System.out.println(codec.extract(null, headers, GETTER) == root);
        System.out.println(codec.extract(bound, headers, null) == bound);
        System.out.println(TraceState.getDefault().get("absent"));
        for (String header : new String[] {value, "bad", "", null, value + "-ext",
                "ff" + value.substring(2), "fe" + value.substring(2) + "-",
                "01" + value.substring(2) + "x", "01" + value.substring(2) + "-ext",
                value.replace(SPAN, "0000000000000000"), value.toUpperCase(Locale.ROOT),
                value.substring(0,53) + "ab", value.substring(0,53) + "02"}) {
            headers.put("traceparent", header);
            Context extracted = codec.extract(root, headers, GETTER);
            System.out.println(extracted == root);
            describe(Span.fromContext(extracted).getSpanContext());
            headers.clear();
            codec.inject(extracted, headers, Map::put);
            System.out.println(headers.get("traceparent"));
        }

        for (String text : new String[] {"a=1,b=2", "1tenant@vendor= a b, key=value",
                "a=first,a=second", "A=x", "x=y,,a=1,", "a=,b=1", "a=b=c", "a=1,wrong"}) {
            headers.clear();
            headers.put("traceparent", value);
            headers.put("tracestate", text);
            Context extracted = codec.extract(root, headers, GETTER);
            TraceState state = Span.fromContext(extracted).getSpanContext().getTraceState();
            System.out.println(state.size() + "/" + state.get("a") + "/" + state.isEmpty());
            headers.clear();
            codec.inject(extracted, headers, Map::put);
            System.out.println(headers.get("tracestate"));
        }
        TraceStateBuilder full = TraceState.builder();
        for (int i = 0; i < 33; i++) full.put("k" + i, "v" + i);
        TraceState limit = full.put("k0", "changed").build();
        System.out.println(limit.size() + "/" + limit.get("k0") + "/" + limit.get("k32"));
        TraceState named = TraceState.builder().put("a@1", "v").put("1a", "v").put("1@foo", "x").build();
        System.out.println(named.size() + "/" + named.get("a@1") + "/" + named.get("1a"));
        TraceStateBuilder builder = TraceState.builder().put("a", "one").put("b", "two");
        TraceState before = builder.build();
        TraceState after = builder.put("a", "three").remove("b").put("Bad", "v").build();
        System.out.println(before.size() + "/" + before.get("a") + "/" + before.get("b"));
        System.out.println(after.size() + "/" + after.get("a") + "/" + after.get("b"));
        TraceState finalState = before.toBuilder().put("c", "three").build();
        headers.clear();
        SpanContext local = SpanContext.create(TRACE, SPAN, TraceFlags.getDefault(), finalState);
        codec.inject(root.with(Span.wrap(local)), headers, Map::put);
        System.out.println(headers.get("tracestate"));
    }
}
