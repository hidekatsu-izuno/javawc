import jakarta.json.Json;
import jakarta.json.JsonMergePatch;
import jakarta.json.JsonObject;
import jakarta.json.JsonReader;
import jakarta.json.JsonValue;
import java.io.StringReader;

public final class JsonMergePatchProbe {
    private static JsonValue json(String text) {
        try (JsonReader reader = Json.createReader(new StringReader(text))) {
            return reader.readValue();
        }
    }

    private static void reject(String name, Runnable action) {
        try {
            action.run();
            throw new AssertionError(name);
        } catch (NullPointerException error) {
            System.out.println(name + "=" + error.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) {
        String[][] cases = {
                {"{\"a\":\"b\"}", "{\"a\":\"c\"}", "{\"a\":\"c\"}"},
                {"{\"a\":\"b\"}", "{\"b\":\"c\"}", "{\"a\":\"b\",\"b\":\"c\"}"},
                {"{\"a\":\"b\"}", "{\"a\":null}", "{}"},
                {"{\"a\":\"b\",\"b\":\"c\"}", "{\"a\":null}", "{\"b\":\"c\"}"},
                {"{\"a\":[\"b\"]}", "{\"a\":\"c\"}", "{\"a\":\"c\"}"},
                {"{\"a\":\"c\"}", "{\"a\":[\"b\"]}", "{\"a\":[\"b\"]}"},
                {"{\"a\":{\"b\":\"c\"}}", "{\"a\":{\"b\":\"d\",\"c\":null}}", "{\"a\":{\"b\":\"d\"}}"},
                {"{\"a\":[{\"b\":\"c\"}]}", "{\"a\":[1]}", "{\"a\":[1]}"},
                {"[\"a\",\"b\"]", "[\"c\",\"d\"]", "[\"c\",\"d\"]"},
                {"{\"a\":\"b\"}", "[\"c\"]", "[\"c\"]"},
                {"{\"a\":\"foo\"}", "null", "null"},
                {"{\"a\":\"foo\"}", "\"bar\"", "\"bar\""},
                {"{\"e\":null}", "{\"a\":1}", "{\"e\":null,\"a\":1}"},
                {"[1,2]", "{\"a\":\"b\",\"c\":null}", "{\"a\":\"b\"}"},
                {"{}", "{\"a\":{\"bb\":{\"ccc\":null}}}", "{\"a\":{\"bb\":{}}}"},
        };
        for (String[] test : cases) {
            JsonValue source = json(test[0]);
            JsonValue patchValue = json(test[1]);
            JsonMergePatch patch = Json.createMergePatch(patchValue);
            JsonValue applied = patch.apply(source);
            if (!applied.toString().equals(test[2]) || !source.toString().equals(test[0])) {
                throw new AssertionError(applied.toString());
            }
            System.out.println("apply=" + applied + ":" + (patch.toJsonValue() == patchValue)
                    + ":" + (applied == patchValue) + ":" + patch);
        }

        JsonValue before = json("{\"nested\":{\"remove\":true,\"keep\":3},\"old\":0,\"array\":[1],\"scale\":1.0}");
        JsonValue after = json("{\"nested\":{\"keep\":3,\"add\":5},\"array\":[2,null],\"scale\":1.00,\"end\":true}");
        JsonMergePatch diff = Json.createMergeDiff(before, after);
        System.out.println("diff=" + diff.toJsonValue());
        JsonObject updated = diff.apply(before).asJsonObject();
        System.out.println("round trip=" + updated + ":" + (diff.toJsonValue() == diff.toJsonValue())
                + ":" + Json.createPointer("/nested/keep").getValue(updated));
        System.out.println("diff source=" + before);
        System.out.println("diff target=" + after);

        JsonValue equalA = json("{\"n\":1.2300e+02,\"arr\":[{\"a\":1,\"b\":2.0}],\"zero\":-0.00}");
        JsonValue equalB = json("{\"n\":123.00,\"arr\":[{\"b\":2.0,\"a\":1}],\"zero\":0.00}");
        System.out.println("value equality=" + Json.createMergeDiff(equalA, equalB).toJsonValue());
        JsonValue newObject = json("{\"new\":5}");
        System.out.println("root diff=" + (Json.createMergeDiff(json("[]"), newObject).toJsonValue() == newObject));
        System.out.println("scalar diff=" + (Json.createMergeDiff(newObject, JsonValue.FALSE).apply(newObject) == JsonValue.FALSE));
        JsonMergePatch nullField = Json.createMergeDiff(JsonValue.EMPTY_JSON_OBJECT, json("{\"null\":null}"));
        System.out.println("null field=" + nullField.toJsonValue() + ":" + nullField.apply(JsonValue.EMPTY_JSON_OBJECT));

        JsonMergePatch absent = Json.createMergePatch(null);
        System.out.println("null reference=" + (absent.toJsonValue() == null)
                + ":" + (Json.createMergePatch(JsonValue.TRUE).apply(null) == JsonValue.TRUE)
                + ":" + (Json.createMergeDiff(JsonValue.FALSE, null).toJsonValue() == null));
        reject("null patch", () -> absent.apply(newObject));
        reject("null target for object", () -> diff.apply(null));
        reject("null diff source", () -> Json.createMergeDiff(null, newObject));
        reject("null diff target for object", () -> Json.createMergeDiff(newObject, null));
    }
}
