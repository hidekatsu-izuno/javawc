import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonException;
import jakarta.json.JsonNumber;
import jakarta.json.JsonObject;
import jakarta.json.JsonPointer;
import jakarta.json.JsonValue;

public final class JsonRetainedPointerProbe {
    private static final class Mutable extends Number {
        String text;
        int calls;
        Mutable(String text) { this.text = text; }
        public int intValue() { throw new AssertionError(); }
        public long longValue() { throw new AssertionError(); }
        public float floatValue() { throw new AssertionError(); }
        public double doubleValue() { throw new AssertionError(); }
        public String toString() { calls++; return text; }
    }

    public static void main(String[] args) {
        Mutable a = new Mutable("not yet numeric");
        Mutable b = new Mutable("also not numeric");
        JsonNumber first = Json.createValue((Number) a);
        JsonNumber second = Json.createValue((Number) b);
        JsonArray alias = Json.createArrayBuilder().add(first).add(second).build();
        JsonObject target = Json.createObjectBuilder().add("a/b", alias).add("unchanged", alias).build();
        JsonPointer element = Json.createPointer("/a~1b/0");
        JsonPointer child = Json.createPointer("/a~1b");
        JsonPointer root = Json.createPointer("");
        System.out.println("lookup " + (element.getValue(target) == first) + "/"
                + (child.getValue(target) == alias) + "/" + element.containsValue(target)
                + "/" + (root.getValue(target) == target) + "/" + a.calls + "/" + b.calls);
        System.out.println("absent " + Json.createPointer("/a~1b/-").containsValue(target));
        try {
            Json.createPointer("/a~1b/0/no").getValue(target);
        } catch (JsonException expected) {
            System.out.println("bad traversal " + a.calls + "/" + b.calls);
        }

        Mutable c = new Mutable("3");
        JsonNumber replacement = Json.createValue((Number) c);
        JsonObject changed = element.replace(target, replacement);
        JsonObject removed = Json.createPointer("/a~1b/1").remove(changed);
        System.out.println("persistent " + (child.getValue(changed) != alias) + "/"
                + (Json.createPointer("/unchanged").getValue(changed) == alias) + "/"
                + (element.getValue(target) == first) + "/" + (element.getValue(removed) == replacement)
                + "/" + a.calls + "/" + b.calls + "/" + c.calls);
        JsonObject clean = Json.createPointer("/unchanged").remove(removed);
        c.text = "3.50";
        System.out.println("clean " + clean + "/" + a.calls + "/" + b.calls + "/" + c.calls);
        System.out.println("root insertion " + (root.add(target, clean) == clean));

        JsonObject ordinary = Json.createObjectBuilder().add("plain", Json.createArrayBuilder()
                .add(Json.createObjectBuilder().add("tag", true))).build();
        JsonObject inserted = Json.createPointer("/plain/0/~0amount").add(ordinary, replacement);
        JsonPointer newPath = Json.createPointer("/plain/0/~0amount");
        System.out.println("promoted " + (newPath.getValue(inserted) == replacement) + "/"
                + newPath.containsValue(ordinary) + "/" + inserted);
        JsonArray appended = Json.createPointer("/-").add(JsonValue.EMPTY_JSON_ARRAY, replacement);
        System.out.println("append " + (appended.getJsonNumber(0) == replacement) + "/" + appended);
    }
}
