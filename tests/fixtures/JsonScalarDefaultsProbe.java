import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonObject;
import jakarta.json.JsonReader;
import java.io.StringReader;
import java.math.BigDecimal;

public final class JsonScalarDefaultsProbe {
    private interface Getter {
        Object get();
    }

    private static void failure(String name, Getter getter) {
        try {
            getter.get();
            throw new AssertionError(name);
        } catch (IndexOutOfBoundsException error) {
            System.out.println(name + "=IndexOutOfBoundsException");
        } catch (ClassCastException | NullPointerException error) {
            System.out.println(name + "=" + error.getClass().getSimpleName());
        }
    }

    private static void object(String label, JsonObject object) {
        String defaultText = new String("fallback");
        System.out.println(label + " string=" + object.getString("text", defaultText)
                + ":" + (object.getString("numeric", defaultText) == defaultText)
                + ":" + (object.getString("none", defaultText) == defaultText)
                + ":" + (object.getString(null, defaultText) == defaultText)
                + ":" + (object.getString("absent", null) == null));
        System.out.println(label + " int=" + object.getInt("numeric", 27) + ":" + object.getInt("text", 27)
                + ":" + object.getInt("none", 27) + ":" + object.getInt(null, 27));
        System.out.println(label + " boolean=" + object.getBoolean("on", false)
                + ":" + object.getBoolean("off", true) + ":" + object.getBoolean("text", false)
                + ":" + object.getBoolean("numeric", true) + ":" + object.getBoolean("none", false)
                + ":" + object.getBoolean(null, true));
    }

    private static void array(String label, JsonArray array) {
        String defaultText = new String("fallback");
        System.out.println(label + " string=" + array.getString(0, defaultText)
                + ":" + (array.getString(1, defaultText) == defaultText)
                + ":" + (array.getString(4, defaultText) == defaultText)
                + ":" + (array.getString(-1, defaultText) == defaultText)
                + ":" + (array.getString(array.size(), null) == null));
        System.out.println(label + " int=" + array.getInt(1, 27) + ":" + array.getInt(0, 27)
                + ":" + array.getInt(4, 27) + ":" + array.getInt(-1, 27)
                + ":" + array.getInt(Integer.MAX_VALUE, 28));
        System.out.println(label + " boolean=" + array.getBoolean(2, false) + ":" + array.getBoolean(3, true)
                + ":" + array.getBoolean(0, false) + ":" + array.getBoolean(4, true)
                + ":" + array.getBoolean(-1, false) + ":" + array.getBoolean(array.size(), true));
    }

    public static void main(String[] args) {
        BigDecimal number = new BigDecimal("4294967297.75");
        JsonObject built = Json.createObjectBuilder().add("text", "café").add("numeric", number)
                .add("on", true).add("off", false).addNull("none").build();
        object("built object", built);
        array("built array", Json.createArrayBuilder().add("café").add(number).add(true).add(false).addNull().build());

        try (JsonReader reader = Json.createReader(new StringReader("[\"café\",4294967297.75,true,false,null]"))) {
            JsonArray parsed = reader.readArray();
            array("parsed array", parsed);
            failure("required array index", () -> parsed.getInt(-1));
            failure("required array type", () -> parsed.getBoolean(0));
        }
        try (JsonReader reader = Json.createReader(new StringReader(
                "{\"text\":\"café\",\"numeric\":4294967297.75,\"on\":true,\"off\":false,\"none\":null}"))) {
            JsonObject parsed = reader.readObject();
            object("parsed object", parsed);
            failure("required object key", () -> parsed.getString("absent"));
            failure("required object type", () -> parsed.getInt("text"));
        }
    }
}
