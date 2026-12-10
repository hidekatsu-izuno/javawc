import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonArrayBuilder;
import jakarta.json.JsonConfig;
import jakarta.json.JsonNumber;
import jakarta.json.JsonObject;
import jakarta.json.JsonObjectBuilder;
import jakarta.json.JsonWriter;
import jakarta.json.stream.JsonGenerator;
import java.io.StringWriter;
import java.util.Collections;

public class JsonRetainedNumberProbe {
    private static final class Mutable extends Number {
        private final String name;
        private final StringBuilder trace;
        String text;
        int calls;
        Mutable(String name, String text, StringBuilder trace) {
            this.name = name;
            this.text = text;
            this.trace = trace;
        }
        public int intValue() { throw new AssertionError(); }
        public long longValue() { throw new AssertionError(); }
        public float floatValue() { throw new AssertionError(); }
        public double doubleValue() { throw new AssertionError(); }
        public String toString() {
            ++calls;
            trace.append(name);
            return text;
        }
    }

    public static void main(String[] args) {
        StringBuilder trace = new StringBuilder();
        Mutable amount = new Mutable("a", "1", trace);
        JsonNumber leaf = Json.createValue((Number) amount);
        JsonArray list = Json.createArrayBuilder().add(42).add(leaf).build();
        JsonObject nested = Json.createObjectBuilder().add("x", list).add("y", leaf).build();
        System.out.println("identity " + amount.calls + "/" + (nested.getJsonArray("x") == list)
                + "/" + (list.getJsonNumber(1) == leaf) + "/" + (nested.getJsonNumber("y").numberValue() == amount));
        amount.text = "8";
        System.out.println("getInt " + nested.getJsonArray("x").getInt(1) + "/" + amount.calls);
        amount.text = "98";
        System.out.println("cached " + nested + "/" + amount.calls);

        Mutable second = new Mutable("b", "2", trace);
        Mutable third = new Mutable("c", "3.50", trace);
        JsonNumber b = Json.createValue((Number) second);
        JsonNumber c = Json.createValue((Number) third);
        JsonArray reused = Json.createArrayBuilder().add(c).add(b).build();
        JsonArrayBuilder edits = Json.createArrayBuilder(reused).addAll(Json.createArrayBuilder(reused));
        edits.remove(1).set(0, 11);
        JsonArray edited = edits.build();
        System.out.println("edits " + (edited.getJsonNumber(1) == c) + "/" + (edited.getJsonNumber(2) == b)
                + "/" + (reused.getJsonNumber(0) == c) + "/" + edits.add(0).build() + "/" + trace);
        second.text = "4";
        third.text = "6.20";
        JsonObject fromChildBuilder = Json.createObjectBuilder().add("x", Json.createArrayBuilder(edited)).build();
        StringWriter target = new StringWriter();
        try (JsonWriter writer = Json.createWriter(target)) {
            writer.write(fromChildBuilder);
        }
        System.out.println("writer " + target + "/" + trace);

        Mutable discarded = new Mutable("discarded", "17", trace);
        JsonObjectBuilder first = Json.createBuilderFactory(Collections.singletonMap(
                JsonConfig.KEY_STRATEGY, JsonConfig.KeyStrategy.FIRST)).createObjectBuilder();
        first.add("v", b).add("v", Json.createValue((Number) discarded)).remove("v").add("v", c);
        JsonObject clean = first.build();
        StringWriter generated = new StringWriter();
        try (JsonGenerator generator = Json.createGenerator(generated)) {
            generator.writeStartArray().write(clean).writeEnd();
        }
        System.out.println("generator " + generated + "/" + discarded.calls + "/" + (clean.getJsonNumber("v") == c));

        Mutable broken = new Mutable("bad", "not a number", trace);
        JsonArray retry = Json.createArrayBuilder().add(Json.createValue((Number) broken)).build();
        System.out.println("invalid " + retry.getInt(0, -1) + "/" + broken.calls);
        broken.text = "-22";
        System.out.println("retry " + retry + "/" + broken.calls);
    }
}
