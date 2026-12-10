import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonArrayBuilder;
import jakarta.json.JsonBuilderFactory;
import jakarta.json.JsonConfig;
import jakarta.json.JsonException;
import jakarta.json.JsonNumber;
import jakarta.json.JsonObject;
import jakarta.json.JsonObjectBuilder;
import jakarta.json.JsonReader;
import jakarta.json.JsonReaderFactory;
import jakarta.json.JsonValue;
import jakarta.json.JsonWriter;
import jakarta.json.JsonWriterFactory;
import jakarta.json.spi.JsonProvider;
import jakarta.json.stream.JsonGenerator;
import jakarta.json.stream.JsonGeneratorFactory;
import jakarta.json.stream.JsonParser;
import jakarta.json.stream.JsonParserFactory;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.Reader;
import java.io.StringReader;
import java.io.StringWriter;
import java.io.Writer;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Optional;

public final class JsonProviderProbe {
    public static class Custom extends JsonProvider {
        public Custom() {}
        public JsonParser createParser(Reader input) { throw unsupported(); }
        public JsonParser createParser(InputStream input) { throw unsupported(); }
        public JsonParserFactory createParserFactory(Map<String, ?> config) { throw unsupported(); }
        public JsonGenerator createGenerator(Writer output) { throw unsupported(); }
        public JsonGenerator createGenerator(OutputStream output) { throw unsupported(); }
        public JsonGeneratorFactory createGeneratorFactory(Map<String, ?> config) { throw unsupported(); }
        public JsonReader createReader(Reader input) { throw unsupported(); }
        public JsonReader createReader(InputStream input) { throw unsupported(); }
        public JsonWriter createWriter(Writer output) { throw unsupported(); }
        public JsonWriter createWriter(OutputStream output) { throw unsupported(); }
        public JsonReaderFactory createReaderFactory(Map<String, ?> config) { throw unsupported(); }
        public JsonWriterFactory createWriterFactory(Map<String, ?> config) { throw unsupported(); }
        public JsonObjectBuilder createObjectBuilder() { throw unsupported(); }
        public JsonArrayBuilder createArrayBuilder() { throw unsupported(); }
        public JsonBuilderFactory createBuilderFactory(Map<String, ?> config) { throw unsupported(); }

        @Override
        public JsonNumber createValue(int value) {
            return new NumberValue(value + 100);
        }

        private UnsupportedOperationException unsupported() {
            return new UnsupportedOperationException();
        }
    }

    public static final class Alternate extends Custom {
        @Override public JsonNumber createValue(int value) { return new NumberValue(value + 200); }
    }

    public static final class Broken extends Custom {
        public Broken() {
            throw new IllegalArgumentException("constructor failure");
        }
    }

    private static final class NumberValue implements JsonNumber {
        final int value;
        NumberValue(int value) { this.value = value; }
        public boolean isIntegral() { return true; }
        public int intValue() { return value; }
        public int intValueExact() { return value; }
        public long longValue() { return value; }
        public long longValueExact() { return value; }
        public BigInteger bigIntegerValue() { return BigInteger.valueOf(value); }
        public BigInteger bigIntegerValueExact() { return bigIntegerValue(); }
        public double doubleValue() { return value; }
        public BigDecimal bigDecimalValue() { return BigDecimal.valueOf(value); }
        public Number numberValue() { return value; }
        public ValueType getValueType() { return ValueType.NUMBER; }
        public String toString() { return Integer.toString(value); }
    }

    private static void error(String name, Runnable operation) {
        try {
            operation.run();
            System.out.println(name + "=ok");
        } catch (RuntimeException failure) {
            System.out.println(name + "=" + failure.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) {
        if (args.length != 0 && args[0].equals("matrix")) {
            main(new String[0]);
            main(new String[]{"property"});
            main(new String[]{"facade"});
            return;
        }
        if (args.length != 0 && args[0].equals("singleton")) {
            System.out.println("singleton=" + (JsonProvider.provider() == JsonProvider.provider()));
            System.out.println("null config=" + Json.createBuilderFactory(null).getConfigInUse());
            return;
        }
        if (args.length != 0 && args[0].equals("facade")) {
            System.out.println("static provider=" + Json.createValue(9));
            System.setProperty(JsonProvider.JSONP_PROVIDER_FACTORY, Alternate.class.getName());
            System.out.println("static alternate=" + Json.createValue(9));
            System.setProperty(JsonProvider.JSONP_PROVIDER_FACTORY, "org.eclipse.parsson.JsonProviderImpl");
            System.out.println("static property=" + Json.createValue(9));
            System.clearProperty(JsonProvider.JSONP_PROVIDER_FACTORY);
            System.out.println("static restored=" + Json.createValue(9));
            return;
        }
        if (args.length != 0 && args[0].equals("property")) {
            String key = JsonProvider.JSONP_PROVIDER_FACTORY;
            for (String candidate : new String[] {
                    Custom.class.getName(), "org.eclipse.parsson.JsonProviderImpl",
                    "missing.provider.Unknown", String.class.getName(), Broken.class.getName()}) {
                System.setProperty(key, candidate);
                try {
                    JsonProvider configured = JsonProvider.provider();
                    System.out.println(candidate + "=" + configured.createValue(7));
                } catch (JsonException failure) {
                    System.out.println(candidate + "=" + failure.getClass().getSimpleName()
                            + "/" + failure.getCause().getClass().getSimpleName());
                }
            }
            System.clearProperty(key);
            System.out.println("fallback restored=" + (JsonProvider.provider() instanceof Custom));
            return;
        }
        JsonProvider provider = JsonProvider.provider();
        System.out.println("property=" + JsonProvider.JSONP_PROVIDER_FACTORY);
        System.out.println("provider has application loader="
                + (JsonProvider.class.getClassLoader() == JsonProviderProbe.class.getClassLoader()));
        System.out.println("service=" + (provider instanceof Custom));
        if (provider instanceof Custom) {
            System.out.println("service number=" + provider.createValue((Number) Integer.valueOf(6)));
            error("provider default", () -> provider.createPointer("/x"));
            return;
        }

        Map<String, Object> config = new LinkedHashMap<>();
        config.put("unused", true);
        config.put(JsonConfig.KEY_STRATEGY, JsonConfig.KeyStrategy.FIRST);
        JsonBuilderFactory builders = provider.createBuilderFactory(config);
        config.clear();
        System.out.println("builder config=" + builders.getConfigInUse());
        error("readonly config", () -> builders.getConfigInUse().clear());
        JsonObject first = builders.createObjectBuilder().add("x", 1).add("x", 2).build();
        System.out.println("first key=" + first);
        System.out.println("typed object copy=" + builders.createObjectBuilder(first).add("x", 3).add("y", 4).build());
        JsonBuilderFactory reject = Json.createBuilderFactory(
                Collections.singletonMap(JsonConfig.KEY_STRATEGY, JsonConfig.KeyStrategy.NONE));
        JsonObjectBuilder one = reject.createObjectBuilder().add("x", 1);
        try {
            one.add("x", 2);
        } catch (IllegalStateException duplicate) {
            System.out.println("duplicate=" + duplicate.getClass().getSimpleName() + ":" + duplicate.getMessage());
        }
        System.out.println("after duplicate=" + one.build());
        System.out.println("last key=" + Json.createBuilderFactory(Collections.emptyMap())
                .createObjectBuilder().add("x", 1).add("x", 2).build());

        Map<String, Object> source = new LinkedHashMap<>();
        source.put("null", null);
        source.put("array", Arrays.asList(true, 4L, new BigDecimal("1.25"), Optional.empty(), Optional.of("word")));
        source.put("nested", Collections.singletonMap("inner", JsonValue.FALSE));
        source.put("empty", Optional.empty());
        source.put("present", Optional.of(Json.createArrayBuilder().add(5)));
        source.put("object array", new Object[]{"a", 2});
        source.put("primitive arrays", Arrays.asList(
                new boolean[]{true, false}, new byte[]{-2}, new short[]{-300}, new char[]{'é'},
                new int[]{3}, new long[]{9007199254740993L}, new float[]{1.25f}, new double[]{2.5}));
        JsonObjectBuilder copy = builders.createObjectBuilder(source);
        source.clear();
        System.out.println("map copy=" + copy.build());
        JsonArray array = provider.createArrayBuilder(Arrays.asList(1, null, Optional.empty(), first)).build();
        System.out.println("collection copy=" + array);
        System.out.println("typed array copy=" + builders.createArrayBuilder(array).add(7).build());
        error("unsupported Java object", () -> builders.createArrayBuilder(Collections.singleton(new Object())));
        error("null collection", () -> builders.createArrayBuilder((java.util.Collection<?>) null));

        try (JsonReader reader = provider.createReader(new StringReader("[1,2]"))) {
            System.out.println("provider reader=" + reader.readArray());
        }
        try (JsonParser parser = provider.createParser(new StringReader("false"))) {
            System.out.println("provider parser=" + parser.next() + ":" + parser.getValue());
        }
        StringWriter output = new StringWriter();
        try (JsonWriter writer = provider.createWriter(output)) {
            writer.write(first);
        }
        System.out.println("provider writer=" + output);
        StringWriter generatorOutput = new StringWriter();
        try (JsonGenerator g = provider.createGenerator(generatorOutput)) {
            g.writeStartArray().write("a").writeEnd();
        }
        System.out.println("provider generator=" + generatorOutput);
        System.out.println("provider scalar=" + provider.createValue((Number) new BigDecimal("12.34"))
                + "/" + provider.createValue("one"));
        System.out.println("provider pointer=" + provider.createPointer("/x").getValue(first));
        JsonObject changed = Json.createObjectBuilder().add("y", 2).build();
        System.out.println("provider diff=" + provider.createDiff(first, changed).apply(first));
        System.out.println("provider merge diff=" + provider.createMergeDiff(first, changed).apply(first));
    }
}
