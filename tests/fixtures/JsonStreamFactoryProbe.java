import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonObject;
import jakarta.json.stream.JsonGenerator;
import jakarta.json.stream.JsonGeneratorFactory;
import jakarta.json.stream.JsonLocation;
import jakarta.json.stream.JsonParser;
import jakarta.json.stream.JsonParserFactory;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.StringReader;
import java.io.StringWriter;
import java.math.BigDecimal;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;

public final class JsonStreamFactoryProbe {
    public static void main(String[] args) {
        if (args.length != 0) {
            edges();
            return;
        }

        Map<String, Object> requested = new HashMap<>();
        requested.put("ignored", "option");
        requested.put(JsonGenerator.PRETTY_PRINTING, Boolean.FALSE);
        JsonGeneratorFactory generators = Json.createGeneratorFactory(requested);
        JsonParserFactory parsers = Json.createParserFactory(requested);
        requested.clear();
        System.out.println("config=" + generators.getConfigInUse().size() + "/"
                + generators.getConfigInUse().get(JsonGenerator.PRETTY_PRINTING)
                + "/" + parsers.getConfigInUse().size());
        immutable("generator-config", generators.getConfigInUse());
        immutable("parser-config", parsers.getConfigInUse());

        JsonObject tree = Json.createObjectBuilder()
                .add("unicode", "café 猫")
                .add("nested", Json.createArrayBuilder().add(false)
                        .add(Json.createObjectBuilder())
                        .add(new BigDecimal("2.50")))
                .build();
        StringWriter pretty = new StringWriter();
        JsonGenerator out = generators.createGenerator(pretty);
        out.writeStartObject().writeKey("via-key").writeStartArray().write(3).writeEnd();
        out.write("tree", tree).writeStartArray("empty-array").writeEnd()
                .writeNull("null").writeEnd().close();
        System.out.println("pretty=" + pretty.toString().replace("\n", "|"));

        StringWriter compact = new StringWriter();
        Json.createGeneratorFactory(Collections.singletonMap("ignored", true))
                .createGenerator(compact).write(tree).close();
        System.out.println("compact=" + compact);

        ByteArrayOutputStream utf8 = new ByteArrayOutputStream();
        generators.createGenerator(utf8).write(tree).close();
        System.out.println("utf8-array=" + parsers.createParser(new ByteArrayInputStream(utf8.toByteArray()))
                .getValueStream().findFirst().get().asJsonObject().getJsonArray("nested").size());

        ByteArrayOutputStream latin = new ByteArrayOutputStream();
        JsonGenerator other = generators.createGenerator(latin, StandardCharsets.ISO_8859_1);
        other.writeStartObject().write("café", "résumé").writeEnd().close();
        JsonParser encoded = parsers.createParser(new ByteArrayInputStream(latin.toByteArray()),
                StandardCharsets.ISO_8859_1);
        encoded.next();
        System.out.println("charset=" + encoded.getObject().getString("café") + "/" + encoded.currentEvent());
        encoded.close();

        JsonParser fromReader = parsers.createParser(new StringReader("[true,null]"));
        fromReader.next();
        JsonArray fromText = fromReader.getArray();
        System.out.println("reader=" + fromText.size() + "/" + fromText.getBoolean(0)
                + "/" + fromText.isNull(1) + "/" + fromReader.currentEvent());
        fromReader.close();
        model(parsers.createParser(tree));
        model(parsers.createParser(Json.createArrayBuilder().add(3).add(tree).addNull().build()));

        JsonParser skip = parsers.createParser(Json.createArrayBuilder()
                .add(Json.createObjectBuilder().add("ignore", 1)).add(7).build());
        skip.next();
        skip.next();
        skip.skipObject();
        System.out.println("model-skip=" + skip.next() + "/" + skip.getInt() + "/" + skip.next());
        skip.close();
    }

    private static void immutable(String name, Map<String, ?> map) {
        try {
            map.clear();
            System.out.println(name + "=mutable");
        } catch (UnsupportedOperationException failure) {
            System.out.println(name + "=read-only");
        }
    }

    private static void model(JsonParser model) {
        JsonLocation location = model.getLocation();
        System.out.println("model-location=" + location.getLineNumber() + "/"
                + location.getColumnNumber() + "/" + location.getStreamOffset());
        while (model.hasNext()) {
            JsonParser.Event event = model.next();
            switch (event) {
                case KEY_NAME:
                case VALUE_STRING:
                    System.out.println("model=" + event + "/" + model.getString());
                    break;
                case VALUE_NUMBER:
                    System.out.println("model=" + event + "/" + model.getString() + "/"
                            + model.getInt() + "/" + model.getLong() + "/" + model.getBigDecimal()
                            + "/" + model.isIntegralNumber());
                    break;
                default:
                    System.out.println("model=" + event);
            }
        }
        model.close();
    }

    private static void edges() {
        System.out.println("null-config=" + Json.createParserFactory(null).getConfigInUse()
                + "/" + Json.createGeneratorFactory(null).getConfigInUse());
        String javaxKey = "javax.json.stream.JsonGenerator.prettyPrinting";
        JsonGeneratorFactory legacy = Json.createGeneratorFactory(Collections.singletonMap(javaxKey, null));
        StringWriter target = new StringWriter();
        legacy.createGenerator(target).writeStartArray().write(1).writeEnd().close();
        System.out.println("legacy-key=" + legacy.getConfigInUse().containsKey(javaxKey) + "/"
                + target.toString().replace("\n", "|"));
    }
}
