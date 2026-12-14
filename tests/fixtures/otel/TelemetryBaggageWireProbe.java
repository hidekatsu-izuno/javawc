import io.opentelemetry.api.baggage.*;
import io.opentelemetry.api.baggage.propagation.W3CBaggagePropagator;
import io.opentelemetry.context.*;
import io.opentelemetry.context.propagation.*;
import java.util.*;

@SuppressWarnings("deprecation")
public final class TelemetryBaggageWireProbe {
    static final TextMapPropagator WIRE = W3CBaggagePropagator.getInstance();
    static final TextMapGetter<String> SINGLE = new TextMapGetter<String>() {
        public String get(String value, String key) { return "baggage".equals(key) ? value : null; }
        public Iterable<String> keys(String value) { return Collections.singletonList("baggage"); }
    };
    static final TextMapGetter<List<String>> MULTIPLE = new TextMapGetter<List<String>>() {
        public String get(List<String> values, String key) { return values.get(0); }
        public Iterator<String> getAll(List<String> values, String key) { return values.iterator(); }
        public Iterable<String> keys(List<String> values) { return Collections.singletonList("baggage"); }
    };

    static String inject(Context context) {
        Map<String,String> output = new HashMap<>();
        WIRE.inject(context, output, Map::put);
        return output.get("baggage");
    }

    static String repeat(int n) {
        char[] chars = new char[n];
        Arrays.fill(chars, 'x');
        return new String(chars);
    }

    public static void main(String[] args) {
        System.out.println(WIRE.fields().contains("baggage") + "/" + WIRE.fields().size());
        Context root = Context.root();
        System.out.println(inject(root));
        Baggage source = Baggage.builder().put("z", " +%;=,:/!?&'()*~")
            .put("a", "猫 😀", BaggageEntryMetadata.create("k=v;private")).build();
        Context parent = root.with(source);
        String wire = inject(parent);
        System.out.println(wire);
        for (String s : new String[]{wire, "a=b+c", "a=1; x = y ;more,b=2", " a = 1 ",
                "a=first,a=last", "a=,b=2", "bad,a=valid", "a=%GG,b=good", "a=%FF",
                "a=hello world", "a=1=b", "bad", "a=1,,b=2", "a=1;test", "x;y=ok", "", null}) {
            Context out = WIRE.extract(parent, s, SINGLE);
            Baggage b = Baggage.fromContext(out);
            System.out.println((out == parent) + "/" + b.size() + "/" + b.getEntryValue("a") + "/" + inject(out));
        }
        Context many = WIRE.extract(parent, Arrays.asList("x=0,y=1", "", "z=2,y=3"), MULTIPLE);
        System.out.println(inject(many));
        for (int n : new int[]{8190,8191}) {
            Context out = WIRE.extract(parent, "k=" + repeat(n), SINGLE);
            System.out.println((out == parent) + "/" + inject(out).length());
            String sent = inject(root.with(Baggage.builder().put("k",repeat(n)).build()));
            System.out.println(sent == null ? -1 : sent.length());
        }
        BaggageBuilder builder = Baggage.builder();
        List<String> lines = new ArrayList<>();
        for (int i = 0; i < 66; i++) {
            builder.put("k" + i, "v");
            lines.add("k" + i + "=v");
        }
        System.out.println(Baggage.fromContext(WIRE.extract(parent, lines, MULTIPLE)).size());
        System.out.println(Baggage.fromContext(WIRE.extract(root, inject(root.with(builder.build())), SINGLE)).size());
    }
}
