import jakarta.json.Json;
import jakarta.json.JsonPatch;
import jakarta.json.JsonReader;
import jakarta.json.JsonStructure;
import java.io.StringReader;

public final class JsonPatchDiffProbe {
    private static JsonStructure read(String text) {
        try (JsonReader reader = Json.createReader(new StringReader(text))) {
            return reader.read();
        }
    }

    public static void main(String[] args) {
        String[][] cases = {
                {"{}", "{\"new\":null}"},
                {"{\"a\":1,\"drop\":2}", "{\"a\":2,\"new\":null}"},
                {"{\"a/b\":{\"x~\":1},\"v\":[]}", "{\"a/b\":{\"x~\":2},\"v\":[7,8]}"},
                {"[0,1,2,3]", "[0,7,1,8,3]"},
                {"[0,1,2,3,4]", "[0,3,4]"},
                {"[1,2,0]", "[2,1,0]"},
                {"[{\"a\":1},{\"b\":2}]", "[{\"a\":3},{\"b\":2}]"},
                {"[[1,2],[],[5]]", "[[1,2,4],[3],[5]]"},
                {"{\"scale\":1.0,\"large\":1}", "{\"scale\":1.00,\"large\":999999999999999999999999999}"},
                {"{\"a\":1}", "[5,6]"},
                {"[]", "{\"new\":5}"}
        };
        for (String[] test : cases) {
            JsonStructure source = read(test[0]);
            JsonStructure target = read(test[1]);
            JsonPatch diff = Json.createDiff(source, target);
            JsonStructure result = diff.apply(source);
            if (!result.toString().equals(test[1]) || !source.toString().equals(test[0])
                    || !target.toString().equals(test[1]) || diff.toJsonArray().isEmpty()) {
                throw new AssertionError(diff.toJsonArray() + " produced " + result);
            }
            System.out.println("transformed=" + result);
        }

        JsonStructure source = read("{\"a/b\":{\"x~\":1}}");
        JsonPatch diff = Json.createDiff(source, read("{\"a/b\":{\"x~\":2}}"));
        System.out.println("escaped path=" + diff.toJsonArray().getJsonObject(0).getString("path"));
        JsonPatch noChange = Json.createDiff(source, read("{\"a/b\":{\"x~\":1}}"));
        System.out.println("empty diff=" + noChange.toJsonArray() + ":" + (noChange.apply(source) == source));
        System.out.println("reordered object=" + Json.createDiff(read("{\"a\":1,\"b\":2}"),
                read("{\"b\":2,\"a\":1}")).toJsonArray());
    }
}
