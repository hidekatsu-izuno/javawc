import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonNumber;
import jakarta.json.JsonObject;
import jakarta.json.stream.JsonParser;
import jakarta.json.stream.JsonParserFactory;

import java.math.BigDecimal;
import java.util.Collections;

public class JsonRetainedModelProbe {
    private static final class Mutable extends Number {
        String text = "invalid";
        int calls;
        public int intValue() { throw new AssertionError(); }
        public long longValue() { throw new AssertionError(); }
        public float floatValue() { throw new AssertionError(); }
        public double doubleValue() { throw new AssertionError(); }
        public String toString() { ++calls; return text; }
    }

    private static void failure(String name, Runnable call) {
        try {
            call.run();
            System.out.println(name + "=no-error");
        } catch (RuntimeException error) {
            System.out.println(name + "=" + error.getClass().getSimpleName()
                    + (error instanceof IllegalStateException ? ":" + error.getMessage() : ""));
        }
    }

    private static void events(JsonParser parser) {
        StringBuilder result = new StringBuilder();
        while (parser.hasNext()) {
            if (result.length() != 0) {
                result.append(",");
            }
            JsonParser.Event event = parser.next();
            result.append(event);
            if (event == JsonParser.Event.KEY_NAME || event == JsonParser.Event.VALUE_STRING) {
                result.append(":").append(parser.getString());
            }
        }
        System.out.println("events=" + result);
    }

    public static void main(String[] args) {
        JsonParserFactory factory = Json.createParserFactory(Collections.emptyMap());
        Mutable amount = new Mutable();
        JsonNumber number = Json.createValue((Number) amount);
        JsonArray child = Json.createArrayBuilder().add(number).add(true).build();
        JsonObject object = Json.createObjectBuilder().add("child", child)
                .add("same", number).add("unicode", "café猫").build();
        JsonArray root = Json.createArrayBuilder().add(object).add(number)
                .addNull().add(-9).build();

        JsonParser walk = factory.createParser(root);
        System.out.println("creation=" + amount.calls + "/" + walk.hasNext()
                + "/" + walk.getLocation().getStreamOffset());
        failure("unstarted-string", walk::getString);
        failure("unstarted-number", walk::getInt);
        events(walk);
        failure("past-end", walk::next);
        failure("past-end-number", walk::getLong);
        System.out.println("events-conversion-count=" + amount.calls);

        JsonParser skipped = factory.createParser(object);
        System.out.println("object-root=" + skipped.next());
        failure("object-string", skipped::getString);
        failure("get-object", skipped::getObject);
        failure("get-value", skipped::getValue);
        failure("get-object-stream", skipped::getObjectStream);
        failure("get-value-stream", skipped::getValueStream);
        failure("current-event", skipped::currentEvent);
        System.out.println("key=" + skipped.next() + "/" + skipped.getString());
        System.out.println("array=" + skipped.next());
        failure("get-array", skipped::getArray);
        failure("get-array-stream", skipped::getArrayStream);
        skipped.skipArray();
        skipped.skipObject(); // The nested array remains the current scope until next().
        System.out.println("post-skip=" + skipped.next() + "/" + skipped.getString());
        skipped.skipArray(); // A different scope kind does not consume the pending value.
        System.out.println("retained-number=" + skipped.next() + "/" + amount.calls);
        failure("invalid-getString", skipped::getString);
        failure("invalid-getBigDecimal", skipped::getBigDecimal);
        System.out.println("retry-count=" + amount.calls);
        amount.text = "123.50";
        System.out.println("valid-getters=" + skipped.getString() + "/" + skipped.getInt() + "/"
                + skipped.getLong() + "/" + skipped.isIntegralNumber());
        BigDecimal decimal = skipped.getBigDecimal();
        amount.text = "8";
        JsonParser same = factory.createParser(child);
        same.next();
        same.next();
        System.out.println("decimal-identity=" + (decimal == number.bigDecimalValue())
                + "/" + (decimal == same.getBigDecimal()) + "/" + decimal + "/" + amount.calls);
        JsonParser nested = factory.createParser(root);
        nested.next(); // Root array.
        nested.next(); // Retained object.
        nested.next(); // Its child key.
        nested.next(); // Retained child array.
        nested.next(); // The same retained number through both containers.
        System.out.println("nested-identity=" + (decimal == nested.getBigDecimal()) + "/" + amount.calls);
        skipped.close();
        events(skipped);

        JsonParser prestart = factory.createParser(root);
        prestart.skipObject();
        prestart.skipArray();
        System.out.println("prestart-skip=" + prestart.hasNext());
        failure("prestart-skip-next", prestart::next);
        JsonParser atKey = factory.createParser(object);
        atKey.next();
        atKey.next();
        atKey.skipObject();
        System.out.println("key-skip=" + atKey.hasNext() + "/" + amount.calls);

        JsonParser plain = factory.createParser(Json.createArrayBuilder()
                .add(new BigDecimal("1E+2")).add(new BigDecimal("2.00")).build());
        plain.next();
        plain.next();
        System.out.println("plain-exponent=" + plain.getString() + "/" + plain.isIntegralNumber());
        plain.next();
        System.out.println("plain-scale=" + plain.getString() + "/" + plain.isIntegralNumber());
    }
}
