import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonMergePatch;
import jakarta.json.JsonNumber;
import jakarta.json.JsonObject;
import jakarta.json.JsonValue;
import java.math.BigDecimal;

public final class JsonRetainedMergeProbe {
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

    private static JsonNumber number(Mutable raw) { return Json.createValue((Number) raw); }

    public static void main(String[] args) {
        Mutable retained = new Mutable("bad untouched");
        Mutable discarded = new Mutable("bad removed");
        Mutable introduced = new Mutable("2");
        JsonNumber kept = number(retained);
        JsonNumber removed = number(discarded);
        JsonNumber added = number(introduced);
        JsonArray alias = Json.createArrayBuilder().add(kept).build();
        JsonObject target = Json.createObjectBuilder().add("alias", alias).add("bad", removed)
                .add("nested", Json.createObjectBuilder().add("keep", kept).add("drop", removed)).build();
        JsonObject patchValue = Json.createObjectBuilder().addNull("bad")
                .add("nested", Json.createObjectBuilder().addNull("drop").add("add", added)).build();
        JsonMergePatch patch = Json.createMergePatch(patchValue);
        JsonObject merged = patch.apply(target).asJsonObject();
        System.out.println("apply " + (patch.toJsonValue() == patchValue) + "/" + (merged.getJsonArray("alias") == alias)
                + "/" + (merged.getJsonObject("nested").getJsonNumber("keep") == kept)
                + "/" + (merged.getJsonObject("nested").getJsonNumber("add") == added)
                + "/" + merged.containsKey("bad") + "/" + retained.calls + "/" + discarded.calls + "/" + introduced.calls);
        System.out.println("replacement " + (Json.createMergePatch(alias).apply(removed) == alias) + "/"
                + (Json.createMergePatch(patchValue).apply(removed).asJsonObject().getJsonObject("nested").getJsonNumber("add") == added)
                + "/" + discarded.calls);

        Mutable oldValue = new Mutable("3.50");
        Mutable newValue = new Mutable("3.50");
        Mutable late = new Mutable("bad until after diff");
        JsonNumber unchanged = number(oldValue);
        JsonNumber equal = number(newValue);
        JsonNumber inserted = number(late);
        JsonObject before = Json.createObjectBuilder().add("sameAlias", alias).add("removed", removed)
                .add("sameNumeric", unchanged).add("array", Json.createArrayBuilder().add(new BigDecimal("1.00"))).build();
        JsonObject after = Json.createObjectBuilder().add("sameAlias", alias).add("sameNumeric", equal)
                .add("array", Json.createArrayBuilder().add(new BigDecimal("1.0")))
                .add("newAlias", alias).add("late", inserted).build();
        JsonMergePatch diff = Json.createMergeDiff(before, after);
        JsonObject delta = diff.toJsonValue().asJsonObject();
        System.out.println("diff " + (delta.get("removed") == JsonValue.NULL) + "/" + !delta.containsKey("sameAlias")
                + "/" + !delta.containsKey("sameNumeric") + "/" + (delta.getJsonArray("newAlias") == alias)
                + "/" + (delta.getJsonNumber("late") == inserted) + "/" + oldValue.calls + "/" + newValue.calls
                + "/" + retained.calls + "/" + discarded.calls + "/" + late.calls);
        JsonObject updated = diff.apply(before).asJsonObject();
        System.out.println("round trip " + (updated.getJsonNumber("sameNumeric") == unchanged)
                + "/" + (updated.getJsonArray("newAlias") == alias) + "/" + updated.getJsonArray("array").getJsonNumber(0).bigDecimalValue().scale());
        retained.text = "7";
        introduced.text = "8.0";
        late.text = "9.00";
        System.out.println("written " + merged + "/" + updated + "/" + retained.calls + "/" + discarded.calls + "/" + late.calls);
        try {
            Json.createMergeDiff(Json.createObjectBuilder().add("n", removed).build(),
                    Json.createObjectBuilder().add("n", 1).build());
        } catch (NumberFormatException expected) {
            System.out.println("caught diff " + expected.getClass().getSimpleName() + "/" + discarded.calls);
        }
    }
}
