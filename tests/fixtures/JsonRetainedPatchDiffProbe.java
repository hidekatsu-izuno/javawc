import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonNumber;
import jakarta.json.JsonObject;
import jakarta.json.JsonPatch;

public final class JsonRetainedPatchDiffProbe {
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
        Mutable bad = new Mutable("bad removed");
        Mutable late = new Mutable("bad until emitted");
        Mutable lowScale = new Mutable("4.0");
        Mutable highScale = new Mutable("4.00");
        JsonNumber inserted = number(late);
        JsonNumber replaced = number(lowScale);
        JsonArray beforeNumbers = Json.createArrayBuilder().add(number(highScale)).build();
        JsonArray alias = Json.createArrayBuilder().add(inserted).build();
        JsonObject original = Json.createObjectBuilder().add("bad", number(bad))
                .add("keep", alias).add("nested", Json.createObjectBuilder().add("numbers", beforeNumbers)).build();
        JsonObject target = Json.createObjectBuilder().add("keep", alias)
                .add("nested", Json.createObjectBuilder().add("numbers", Json.createArrayBuilder().add(replaced)))
                .add("a/b~", inserted).build();
        JsonPatch patch = Json.createDiff(original, target);
        JsonArray operations = patch.toJsonArray();
        System.out.println("object ops " + operations.getJsonObject(0).getString("op") + "/"
                + operations.getJsonObject(1).getString("path") + "/" + operations.getJsonObject(2).getString("path")
                + "/" + (operations.getJsonObject(1).getJsonNumber("value") == replaced)
                + "/" + (operations.getJsonObject(2).getJsonNumber("value") == inserted)
                + "/" + bad.calls + "/" + late.calls + "/" + highScale.calls + "/" + lowScale.calls);
        JsonObject result = patch.apply(original);
        System.out.println("applied " + (result.getJsonArray("keep") == alias) + "/"
                + (result.getJsonNumber("a/b~") == inserted) + "/" + bad.calls + "/" + late.calls);
        JsonPatch noChange = Json.createDiff(original, original);
        System.out.println("identity diff " + noChange.toJsonArray().size() + "/" + (noChange.apply(original) == original)
                + "/" + bad.calls + "/" + late.calls);
        JsonArray plain = Json.createArrayBuilder().add(3).build();
        JsonPatch root = Json.createDiff(original, plain);
        System.out.println("root plain " + (root.toJsonArray().getJsonObject(0).getJsonArray("value") == plain)
                + "/" + (root.apply(original) == plain));
        JsonPatch rootAlias = Json.createDiff(plain, original);
        System.out.println("root retained " + (rootAlias.toJsonArray().getJsonObject(0).getJsonObject("value") == original)
                + "/" + (rootAlias.apply(plain) == original) + "/" + bad.calls);

        JsonArray left = Json.createArrayBuilder().add(true).add(alias).build();
        JsonArray right = Json.createArrayBuilder().add(alias).add(true).build();
        JsonPatch reorder = Json.createDiff(left, right);
        JsonArray edits = reorder.toJsonArray();
        System.out.println("lcs " + edits.getJsonObject(0).getString("op") + edits.getJsonObject(0).getString("path")
                + "/" + edits.getJsonObject(1).getString("op") + edits.getJsonObject(1).getString("path")
                + "/" + (edits.getJsonObject(1).get("value") == alias)
                + "/" + (reorder.apply(left).getJsonArray(0) == alias) + "/" + late.calls);
        JsonArray many = Json.createArrayBuilder().add(alias).add(true).add(alias).build();
        JsonPatch insertion = Json.createDiff(left, many);
        JsonPatch removal = Json.createDiff(many, left);
        JsonObject add = insertion.toJsonArray().getJsonObject(0);
        JsonObject remove = removal.toJsonArray().getJsonObject(0);
        System.out.println("lcs edges " + add.getString("op") + add.getString("path") + "/"
                + remove.getString("op") + remove.getString("path") + "/" + (add.get("value") == alias)
                + "/" + (insertion.apply(left).getJsonArray(0) == alias)
                + "/" + (removal.apply(many).getJsonArray(1) == alias));
        Mutable sameScale = new Mutable("4.0");
        JsonObject equalTarget = Json.createObjectBuilder(target).add("nested",
                Json.createObjectBuilder().add("numbers", Json.createArrayBuilder().add(number(sameScale)))).build();
        System.out.println("equal numeric " + Json.createDiff(target, equalTarget).toJsonArray().size()
                + "/" + sameScale.calls + "/" + lowScale.calls + "/" + late.calls);
        late.text = "6.25";
        System.out.println("written " + result + "/" + reorder.apply(left) + "/" + late.calls + "/" + bad.calls);
        try {
            Json.createDiff(Json.createObjectBuilder().add("value", number(bad)).build(),
                    Json.createObjectBuilder().add("value", 1).build());
        } catch (NumberFormatException expected) {
            System.out.println("caught comparison " + expected.getClass().getSimpleName() + "/" + bad.calls);
        }
    }
}
