import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonException;
import jakarta.json.JsonObject;
import jakarta.json.JsonPointer;
import jakarta.json.JsonReader;
import jakarta.json.JsonStructure;
import jakarta.json.JsonValue;
import java.io.StringReader;
import java.lang.reflect.Method;

public final class JsonPointerProbe {
    private static final String DOCUMENT = "{\"a/b\":{\"~name\":[{\"n\":1},{\"n\":2}],\"\":0},"
            + "\"~1\":\"escaped once\",\"01\":\"object name\",\"雪\":null,\"-\":true,\"~2\":7}";

    private interface Operation {
        Object invoke();
    }

    private static String result(Operation operation) {
        try {
            return String.valueOf(operation.invoke());
        } catch (JsonException | NullPointerException error) {
            return error.getClass().getSimpleName();
        }
    }

    private static void print(String name, Operation operation) {
        System.out.println(name + "=" + result(operation));
    }

    private static JsonObject parse() {
        try (JsonReader reader = Json.createReader(new StringReader(DOCUMENT))) {
            return reader.readObject();
        }
    }

    public static void main(String[] args) throws Exception {
        JsonObject original = parse();
        JsonPointer root = Json.createPointer("");
        JsonArray array = original.getJsonObject("a/b").getJsonArray("~name");
        if (args.length != 0) {
            print("invalid escape", () -> Json.createPointer("/~2").getValue(original));
            print("trailing tilde", () -> Json.createPointer("/~"));
            print("leading zero", () -> Json.createPointer("/01").getValue(array));
            print("root replace", () -> root.replace(original, JsonValue.EMPTY_JSON_OBJECT));
            print("root add type", () -> root.add((JsonStructure) original, array).getValueType());
            return;
        }

        JsonPointer path = Json.createPointer("/a~1b/~0name/1/n");
        System.out.println("root=" + (root.getValue(original) == original) + ":" + root.containsValue(original)
                + ":" + (root.add(original, JsonValue.EMPTY_JSON_OBJECT) == JsonValue.EMPTY_JSON_OBJECT));
        System.out.println("pointer=" + path + ":" + path.equals(Json.createPointer(path.toString()))
                + ":" + path.equals("same value") + ":" + (path.hashCode() == path.toString().hashCode()));
        System.out.println("tokens=" + Json.encodePointer("a/b~雪") + ":" + Json.decodePointer("~01~1~0雪"));
        print("nested lookup", () -> path.getValue(original));
        print("literal escape", () -> Json.createPointer("/~01").getValue(original));
        print("object numeric name", () -> Json.createPointer("/01").getValue(original));
        print("object dash", () -> Json.createPointer("/-").getValue(original));
        print("empty member", () -> Json.createPointer("/a~1b/").getValue(original));
        System.out.println("JSON null=" + Json.createPointer("/雪").containsValue(original)
                + ":" + (Json.createPointer("/雪").getValue(original) == JsonValue.NULL));
        print("missing member", () -> Json.createPointer("/missing").containsValue(original));
        print("missing ancestor", () -> Json.createPointer("/missing/leaf").containsValue(original));
        print("dash contains", () -> Json.createPointer("/-").containsValue(array));
        print("array bounds contains", () -> Json.createPointer("/3").containsValue(array));

        JsonObject replaced = path.replace(original, Json.createValue(new java.math.BigInteger("4294967296000000000000001")));
        JsonObject removed = Json.createPointer("/a~1b/~0name/0").remove(replaced);
        JsonObject added = Json.createPointer("/a~1b/new").add(removed, JsonValue.FALSE);
        System.out.println("replaced=" + replaced);
        System.out.println("removed=" + removed);
        System.out.println("added=" + added);
        System.out.println("original=" + original);
        print("insert", () -> Json.createPointer("/0").add(array, Json.createValue("start")));
        print("append dash", () -> Json.createPointer("/-").add(array, Json.createValue("end")));
        print("append index", () -> Json.createPointer("/2").add(array, Json.createValue("end")));
        print("add overwrites", () -> Json.createPointer("/01").add(original, JsonValue.NULL));

        print("remove missing", () -> Json.createPointer("/missing").remove(original));
        print("replace missing", () -> Json.createPointer("/missing").replace(original, JsonValue.NULL));
        print("remove root", () -> root.remove(original));
        print("root add scalar", () -> root.add(original, JsonValue.NULL));
        print("dash lookup", () -> Json.createPointer("/-").getValue(array));
        print("index beyond insertion", () -> Json.createPointer("/3").add(array, JsonValue.NULL));
        print("negative index", () -> Json.createPointer("/-1").getValue(array));
        print("scalar traversal", () -> Json.createPointer("/01/leaf").getValue(original));
        print("missing slash", () -> Json.createPointer("path"));
        print("null target", () -> path.getValue(null));
        print("null pointer", () -> Json.createPointer(null));

        Method add = JsonPointer.class.getMethod("add", JsonStructure.class, JsonValue.class);
        System.out.println("type parameter=" + add.getTypeParameters()[0].getName() + ":"
                + add.getTypeParameters()[0].getBounds()[0].getTypeName() + ":" + add.getGenericReturnType().getTypeName());
    }
}
