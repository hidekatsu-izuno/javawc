import io.opentelemetry.api.OpenTelemetry;
import io.opentelemetry.api.common.*;
import java.nio.ByteBuffer;
import java.util.*;

public final class TelemetryValueProbe {
    private static void reject(Runnable action) {
        try {
            action.run();
            throw new AssertionError("null accepted");
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }
    }

    public static void main(String[] args) {
        for (ValueType kind : ValueType.values()) {
            System.out.println(kind + "/" + ValueType.valueOf(kind.name()).ordinal());
        }
        byte[] source = {0, -1, 2, 3, 4};
        Value<ByteBuffer> bytes = Value.of(source);
        source[0] = 42;
        ByteBuffer data = bytes.getValue();
        System.out.println(data.isReadOnly() + "/" + data.get() + "/" + bytes.getValue().position());
        System.out.println(bytes.equals(Value.of(new byte[] {0, -1, 2, 3, 4})) + "/" + bytes.hashCode());
        Value<?> text = Value.of("q\"/\\\b\f\r\n\t\u001a日本");
        Value<?>[] input = {text, Value.empty(), Value.of(false), Value.of(3.5), Value.of(-4L),
                bytes, Value.of(Double.NEGATIVE_INFINITY), Value.of(Double.NaN)};
        Value<List<Value<?>>> array = Value.of(input);
        input[0] = Value.empty();
        for (Value<?> v : array.getValue()) {
            System.out.println(v.getType() + "/" + v.asString() + "/" + v);
        }
        System.out.println(array);
        System.out.println(Value.empty() == Value.empty());
        System.out.println(Empty.getInstance() == Value.empty().getValue());
        System.out.println(Empty.getInstance() + "/" + Empty.getInstance().hashCode());
        try {
            array.getValue().clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("unmodifiable");
        }
        List<Value<?>> list = new ArrayList<>();
        Value<?> view = Value.of(list);
        list.add(Value.of(1L));
        System.out.println(view + "/" + view.equals(Value.of(Value.of(1L))));
        KeyValue k = KeyValue.of("repeat", view);
        System.out.println(k + "/" + k.equals(KeyValue.of("repeat", view)));
        System.out.println(Value.of(k, k, KeyValue.of("q\"\n", array)).asString());
        Map<String, Value<?>> map = new LinkedHashMap<>();
        map.put("z", Value.of(new Value<?>[0]));
        map.put("a", Value.of(new KeyValue[0]));
        Value<List<KeyValue>> body = Value.of(map);
        map.clear();
        System.out.println(body + "/" + body.getValue().get(1).getKey());
        System.out.println(Value.of(3L).equals(Value.of(3.0)) + "/" + Value.of("ok").hashCode());
        Attributes attrs = Attributes.builder().put("body", body).build();
        System.out.println(attrs.get(AttributeKey.valueKey("body")) == body);
        OpenTelemetry.noop().getTracer("test").spanBuilder("work").startSpan().setAttribute("body", body).end();
        OpenTelemetry.noop().getLogsBridge().get("test").logRecordBuilder()
                .setBody(body).setAttribute("items", array).setAllAttributes(attrs).emit();
        reject(() -> Value.of((String) null));
        reject(() -> Value.of((byte[]) null));
        reject(() -> KeyValue.of(null, text));
        reject(() -> KeyValue.of("k", null));
    }
}
