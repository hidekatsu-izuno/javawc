import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonException;
import jakarta.json.JsonNumber;
import jakarta.json.JsonObject;
import jakarta.json.JsonPatch;
import jakarta.json.JsonValue;

public final class JsonRetainedPatchProbe {
    private static final class Mutable extends Number {
        String text;
        int calls;
        Mutable(String text) { this.text = text; }
        public int intValue() { throw new AssertionError(); }
        public long longValue() { throw new AssertionError(); }
        public float floatValue() { throw new AssertionError(); }
        public double doubleValue() { throw new AssertionError(); }
        public String toString() { ++calls; return text; }
    }

    private static JsonNumber number(Mutable value) { return Json.createValue((Number) value); }

    public static void main(String[] args) {
        Mutable a = new Mutable("invalid a");
        Mutable b = new Mutable("invalid b");
        Mutable c = new Mutable("3");
        JsonNumber first = number(a);
        JsonNumber second = number(b);
        JsonNumber added = number(c);
        JsonArray alias = Json.createArrayBuilder().add(first).add(1).build();
        JsonObject source = Json.createObjectBuilder().add("a/b", alias).add("drop", second).build();
        JsonPatch patch = Json.createPatchBuilder().test("/a~1b/0", first).copy("/copy", "/a~1b")
                .move("/moved", "/a~1b/0").add("/new", added).replace("/a~1b/0", added)
                .remove("/drop").build();
        System.out.println("operation value " + (patch.toJsonArray().getJsonObject(3).getJsonNumber("value") == added)
                + "/" + a.calls + "/" + b.calls + "/" + c.calls);
        JsonObject result = patch.apply(source);
        System.out.println("patch aliases " + (result.getJsonArray("copy") == alias) + "/"
                + (result.getJsonNumber("moved") == first) + "/" + (result.getJsonNumber("new") == added) + "/"
                + (result.getJsonArray("a/b").getJsonNumber(0) == added) + "/"
                + (source.getJsonNumber("drop") == second) + "/" + a.calls + "/" + b.calls + "/" + c.calls);
        JsonObject whole = Json.createPatchBuilder().copy("/whole", "").build().apply(source);
        System.out.println("whole alias " + (whole.getJsonObject("whole") == source) + "/" + a.calls);
        JsonObject root = Json.createPatchBuilder().replace("", result).build().apply(source);
        System.out.println("root replacement " + (root == result));

        Mutable expected = new Mutable("11.0");
        c.text = "11.0";
        JsonPatch test = Json.createPatchBuilder().test("/new", number(expected)).build();
        System.out.println("test " + (test.apply(result) == result) + "/" + expected.calls + "/" + c.calls + "/" + a.calls);
        try {
            Json.createPatchBuilder().test("/new", 11).build().apply(result);
        } catch (JsonException error) {
            System.out.println("scale " + error.getMessage());
        }
        try {
            Json.createPatchBuilder().test("/new", number(new Mutable("bad expected"))).build().apply(result);
        } catch (NumberFormatException error) {
            System.out.println("caught comparison " + error.getClass().getSimpleName() + "/" + a.calls);
        }
        try {
            Json.createPatchBuilder().test("/a~1b", number(new Mutable("bad message"))).build().apply(result);
        } catch (NumberFormatException error) {
            System.out.println("caught message " + error.getClass().getSimpleName());
        }
        JsonObject wrong = Json.createObjectBuilder().add("op", "add").add("path", added).add("value", JsonValue.NULL).build();
        try {
            Json.createPatch(Json.createArrayBuilder().add(wrong).build()).apply(result);
        } catch (ClassCastException error) {
            System.out.println("wrong member " + error.getClass().getSimpleName() + "/" + a.calls + "/" + b.calls);
        }
        a.text = "7";
        System.out.println("written " + result + "/" + a.calls + "/" + b.calls + "/" + c.calls);
    }
}
