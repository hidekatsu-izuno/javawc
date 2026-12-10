import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonException;
import jakarta.json.JsonObject;
import jakarta.json.JsonPatch;
import jakarta.json.JsonPatchBuilder;
import jakarta.json.JsonReader;
import jakarta.json.JsonStructure;
import jakarta.json.JsonValue;
import java.io.StringReader;

public final class JsonPatchProbe {
    private interface Action { Object run(); }

    private static void show(String label, Action action) {
        try {
            System.out.println(label + "=" + action.run());
        } catch (JsonException | ClassCastException | NullPointerException error) {
            System.out.println(label + "=" + error.getClass().getSimpleName());
        }
    }

    private static JsonStructure read(String text) {
        try (JsonReader reader = Json.createReader(new StringReader(text))) {
            return reader.read();
        }
    }

    private static JsonPatch patch(String text) {
        return Json.createPatch(read(text).asJsonArray());
    }

    public static void main(String[] args) throws Exception {
        JsonObject source = read("{\"a/b\":{\"arr\":[0,1,2]},\"flag\":false,\"missing\":0}").asJsonObject();
        if (args.length != 0) {
            JsonObject number = read("{\"n\":1.00}").asJsonObject();
            show("numeric test", () -> patch("[{\"op\":\"test\",\"path\":\"/n\",\"value\":1}]").apply(number) == number);
            show("move adjacent keys", () -> patch("[{\"op\":\"move\",\"from\":\"/a\",\"path\":\"/ab\"}]")
                    .apply(read("{\"a\":1,\"ab\":2}")));
            show("uppercase document op", () -> patch("[{\"op\":\"ADD\",\"path\":\"/n\",\"value\":1}]")
                    .apply(JsonValue.EMPTY_JSON_OBJECT));
            show("duplicate document op", () -> patch("[{\"op\":\"remove\",\"op\":\"add\",\"path\":\"/n\",\"value\":1}]")
                    .apply(JsonValue.EMPTY_JSON_OBJECT));
            return;
        }

        JsonPatchBuilder builder = Json.createPatchBuilder();
        JsonPatch patch = builder.test("/a~1b/arr/1", 1).add("/a~1b/arr/1", 10)
                .copy("/copied", "/a~1b/arr/2").move("/a~1b/arr/-", "/a~1b/arr/0")
                .replace("/flag", true).add("/str", "雪").add("/null", JsonValue.NULL)
                .add("/bool", false).replace("/str", "updated").replace("/copied", 12)
                .replace("/bool", JsonValue.TRUE).test("/str", "updated").test("/bool", true)
                .test("/null", JsonValue.NULL).remove("/missing").build();
        JsonObject result = patch.apply(source);
        System.out.println("sequence=" + patch.toJsonArray());
        System.out.println("result=" + result);
        System.out.println("original=" + source);
        System.out.println("repeat=" + patch.apply(source));
        System.out.println("reset builder=" + builder.build().toJsonArray());
        System.out.println("null field=" + (result.get("null") == JsonValue.NULL));
        JsonPatch extended = Json.createPatchBuilder(patch.toJsonArray()).remove("/str").build();
        System.out.println("extended=" + extended.apply(source) + ":" + patch.toJsonArray().size());
        JsonArray empty = JsonValue.EMPTY_JSON_ARRAY;
        JsonPatch emptyPatch = Json.createPatch(empty);
        System.out.println("empty identity=" + (emptyPatch.apply(source) == source) + ":" + (emptyPatch.toJsonArray() == empty));
        System.out.println("test identity=" + (Json.createPatchBuilder().test("/flag", false).build().apply(source) == source));
        System.out.println("move identity=" + (Json.createPatchBuilder().move("/flag", "/flag").build().apply(source) == source));
        System.out.println("root replace=" + patch("[{\"op\":\"replace\",\"path\":\"\",\"value\":{\"root\":true}}]").apply(source));
        System.out.println("escape=" + patch("[{\"op\":\"add\",\"path\":\"/~01\",\"value\":42}]").apply(source));

        show("failed test", () -> Json.createPatchBuilder().add("/fresh", 1).test("/flag", true).build().apply(source));
        System.out.println("after failure=" + source);
        show("move into descendant", () -> Json.createPatchBuilder().move("/a~1b/new", "/a~1b").build().apply(source));
        show("absent copy source", () -> Json.createPatchBuilder().copy("/new", "/none").build().apply(source));
        show("out of range", () -> Json.createPatchBuilder().add("/a~1b/arr/4", true).build().apply(source));
        show("invalid escape", () -> Json.createPatchBuilder().remove("/~2").build().apply(source));
        show("missing operation", () -> patch("[{\"path\":\"/new\",\"value\":1}]").apply(source));
        show("invalid path type", () -> patch("[{\"op\":\"add\",\"path\":3,\"value\":1}]").apply(source));
        show("missing value", () -> patch("[{\"op\":\"add\",\"path\":\"/new\"}]").apply(source));
        show("invalid entry", () -> patch("[true]").apply(source));
        show("unknown operation", () -> patch("[{\"op\":\"unknown\",\"path\":\"/x\"}]").apply(source));

        for (JsonPatch.Operation operation : JsonPatch.Operation.values()) {
            System.out.println(operation.ordinal() + ":" + operation.name() + ":" + operation.operationName()
                    + ":" + (JsonPatch.Operation.valueOf(operation.name()) == operation));
        }
        show("enum name", () -> JsonPatch.Operation.fromOperationName("rEmOvE"));
        show("bad enum name", () -> JsonPatch.Operation.fromOperationName(null));
        System.out.println("apply bound=" + JsonPatch.class.getMethod("apply", JsonStructure.class)
                .getTypeParameters()[0].getBounds()[0].getTypeName());
    }
}
