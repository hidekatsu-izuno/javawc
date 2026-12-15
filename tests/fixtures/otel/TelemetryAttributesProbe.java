import io.opentelemetry.api.OpenTelemetry;
import io.opentelemetry.api.common.AttributeKey;
import io.opentelemetry.api.common.AttributeType;
import io.opentelemetry.api.common.Attributes;
import io.opentelemetry.api.common.AttributesBuilder;
import io.opentelemetry.context.Context;

public class TelemetryAttributesProbe {
    public static void main(String[] args) {
        for (AttributeType t : AttributeType.values()) {
            System.out.println(t + "/" + AttributeType.valueOf(t.name()).ordinal());
        }
        AttributeKey<String> text = AttributeKey.stringKey("x");
        AttributeKey<Long> number = AttributeKey.longKey("x");
        System.out.println(text + "/" + text.equals(number) + "/" + text.equals(AttributeKey.stringKey("x")));
        AttributesBuilder builder = Attributes.builder().put(number, 2).put("z", "last");
        Attributes first = builder.build();
        Attributes attrs = builder.put("x", 2.5).put(text, "hello").put("a", true)
                .put("", "ignored").put(text, (String) null).build();
        System.out.println(first.size() + "/" + first.get(number) + "/" + first.get(text));
        System.out.println(attrs.size() + "/" + attrs.get(number) + "/" + attrs.get(text));
        attrs.forEach((k, v) -> System.out.println(k.getKey() + "/" + k.getType() + "=" + v));
        System.out.println(Attributes.of(text, "one", text, "two").get(text));
        Attributes copy = Attributes.builder().putAll(attrs).build();
        System.out.println(attrs.equals(copy) + "/" + (attrs.hashCode() == copy.hashCode()));
        System.out.println(copy.toBuilder().remove(text).removeIf(k -> k.getKey().equals("z")).build().size());
        System.out.println(Attributes.empty().isEmpty() + "/" + Attributes.empty().equals(Attributes.builder().build()));
        try {
            attrs.asMap().clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        Attributes arrays = Attributes.builder().put("long", 1L, -2L).put("double", 1.5, 2.5)
                .put("bool", true, false).put("str", "a", "b").put(AttributeKey.longArrayKey("ints"), 3L, 4L).build();
        arrays.forEach((k, v) -> System.out.println(k + "/" + k.getType() + "=" + v));
        String[] strings = {"one"};
        long[] longs = {1L};
        Attributes values = Attributes.builder().put("s", strings).put("l", longs).build();
        strings[0] = "two";
        longs[0] = 2L;
        System.out.println(values.get(AttributeKey.stringArrayKey("s")).set(0, "three") + "/" + strings[0]);
        System.out.println(values.get(AttributeKey.longArrayKey("l")).set(0, 3L) + "/" + longs[0]);
        OpenTelemetry api = OpenTelemetry.noop();
        api.getTracer("test").spanBuilder("work").setAttribute(number, 2).setAllAttributes(first)
                .startSpan().setAttribute(text, "ok").setAllAttributes(attrs).addEvent("event", attrs).end();
        api.getMeter("test").counterBuilder("requests").build().add(1, attrs, Context.current());
        api.getLogsBridge().get("test").logRecordBuilder().setAllAttributes(attrs).setAttribute(text, "ok").emit();
    }
}
