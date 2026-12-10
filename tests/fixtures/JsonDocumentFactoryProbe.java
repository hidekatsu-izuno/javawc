import jakarta.json.Json;
import jakarta.json.JsonArray;
import jakarta.json.JsonConfig;
import jakarta.json.JsonObject;
import jakarta.json.JsonReader;
import jakarta.json.JsonReaderFactory;
import jakarta.json.JsonStructure;
import jakarta.json.JsonValue;
import jakarta.json.JsonWriter;
import jakarta.json.JsonWriterFactory;
import jakarta.json.stream.JsonGenerator;
import jakarta.json.stream.JsonParsingException;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.io.Reader;
import java.io.StringReader;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

public class JsonDocumentFactoryProbe {
    private static final class CharacterSource extends Reader {
        final StringReader inner;
        final boolean fail;
        int reads;
        int closes;

        CharacterSource(String source, boolean fail) {
            inner = new StringReader(source);
            this.fail = fail;
        }

        public int read(char[] buffer, int offset, int length) throws IOException {
            reads++;
            if (fail) {
                throw new IOException("reader failure");
            }
            return inner.read(buffer, offset, Math.min(length, 3));
        }

        public void close() {
            closes++;
        }
    }

    private static final class CharacterSink extends Writer {
        final StringBuilder text = new StringBuilder();
        final boolean failWrite;
        final boolean failClose;
        int flushes;
        int closes;

        CharacterSink(boolean failWrite, boolean failClose) {
            this.failWrite = failWrite;
            this.failClose = failClose;
        }

        public void write(char[] buffer, int offset, int length) throws IOException {
            if (failWrite) {
                throw new IOException("writer failure");
            }
            text.append(buffer, offset, length);
        }

        public void flush() {
            flushes++;
        }

        public void close() throws IOException {
            closes++;
            if (failClose) {
                throw new IOException("close failure");
            }
        }
    }

    private static final class ByteSink extends OutputStream {
        final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        int flushes;
        int closes;
        int writes;
        int individual;
        public void write(int value) {
            individual++;
            bytes.write(value);
        }
        public void write(byte[] data, int offset, int length) {
            writes++;
            bytes.write(data, offset, length);
        }
        public void flush() {
            flushes++;
        }
        public void close() {
            closes++;
        }
    }

    private static void failure(String name, Runnable action) {
        try {
            action.run();
            System.out.println(name + "=ok");
        } catch (RuntimeException error) {
            Throwable cause = error.getCause();
            System.out.println(name + "=" + error.getClass().getSimpleName()
                    + (cause == null ? "" : "/" + cause.getClass().getSimpleName() + ":" + cause.getMessage()));
        }
    }

    private static void duplicate(JsonConfig.KeyStrategy strategy, boolean array) {
        Map<String, Object> properties = new LinkedHashMap<>();
        properties.put("unused", true);
        properties.put(JsonConfig.KEY_STRATEGY, strategy);
        JsonReaderFactory factory = Json.createReaderFactory(properties);
        properties.put(JsonConfig.KEY_STRATEGY, JsonConfig.KeyStrategy.LAST);
        String text = "{\"x\":1,\"x\":2,\"next\":[{\"y\":3,\"y\":4}]}";
        try (JsonReader reader = factory.createReader(new StringReader(array ? "[" + text + "]" : text))) {
            System.out.println("key=" + factory.getConfigInUse() + ":"
                    + (array ? reader.readArray() : reader.readObject()));
            failure("reader one-shot", () -> reader.readValue());
        } catch (JsonParsingException error) {
            System.out.println("key=" + factory.getConfigInUse() + ":" + error.getClass().getSimpleName()
                    + ":" + error.getMessage() + "/" + error.getCause().getClass().getSimpleName()
                    + "/" + error.getLocation().getStreamOffset());
        }
        failure("reader config is immutable", () -> factory.getConfigInUse().clear());
    }

    public static void main(String[] args) {
        if (args.length > 0) {
            JsonReaderFactory readerFactory = Json.createReaderFactory(null);
            JsonWriterFactory writerFactory = Json.createWriterFactory(null);
            System.out.println("null config=" + readerFactory.getConfigInUse() + "/" + writerFactory.getConfigInUse());
            CharacterSink unused = new CharacterSink(false, false);
            failure("unused writer close", () -> Json.createWriter(unused).close());
            System.out.println("unused closes=" + unused.closes);
            failure("null reader", () -> Json.createReader((Reader) null));
            failure("null writer", () -> Json.createWriter((Writer) null));
            return;
        }

        System.out.println("strategies=" + Arrays.toString(JsonConfig.KeyStrategy.values())
                + "/" + JsonConfig.KeyStrategy.valueOf("NONE"));
        duplicate(JsonConfig.KeyStrategy.FIRST, false);
        duplicate(JsonConfig.KeyStrategy.LAST, true);
        duplicate(JsonConfig.KeyStrategy.NONE, false);
        JsonReaderFactory aString = Json.createReaderFactory(Collections.singletonMap(JsonConfig.KEY_STRATEGY, "FIRST"));
        try (JsonReader reader = aString.createReader(new StringReader("{\"x\":1,\"x\":2}"))) {
            System.out.println("string setting=" + aString.getConfigInUse() + ":" + reader.readObject().getInt("x"));
        }
        JsonReaderFactory aNull = Json.createReaderFactory(Collections.singletonMap(JsonConfig.KEY_STRATEGY, null));
        System.out.println("null setting=" + aNull.getConfigInUse().containsKey(JsonConfig.KEY_STRATEGY));

        CharacterSource input = new CharacterSource("  [true,null,\"abc\"] false", false);
        JsonReader reader = Json.createReader(input);
        System.out.println("character source=" + reader.read() + ":" + (input.reads > 0) + "/" + input.closes);
        failure("second read", () -> reader.read());
        reader.close();
        reader.close();
        System.out.println("character source close=" + input.closes);
        failure("read after close", () -> reader.readValue());

        JsonReaderFactory factory = Json.createReaderFactory(Collections.singletonMap("unused", true));
        System.out.println("reader config=" + factory.getConfigInUse());
        String accented = "\"caf\u00e9\"";
        try (JsonReader latin = factory.createReader(
                new ByteArrayInputStream(accented.getBytes(StandardCharsets.ISO_8859_1)), StandardCharsets.ISO_8859_1);
             JsonReader utf8 = factory.createReader(
                new ByteArrayInputStream(accented.getBytes(StandardCharsets.UTF_8)));
             JsonReader direct = Json.createReader(
                new ByteArrayInputStream(accented.getBytes(StandardCharsets.UTF_16)))) {
            System.out.println("byte sources=" + latin.readValue() + ":" + utf8.readValue() + ":" + direct.readValue());
        }

        try (JsonReader wrong = Json.createReader(new StringReader("true"))) {
            try {
                wrong.readArray();
            } catch (JsonParsingException error) {
                System.out.println("wrong type=" + error.getCause().getClass().getSimpleName() + ":"
                        + error.getLocation().getLineNumber() + "/" + error.getLocation().getColumnNumber()
                        + "/" + error.getLocation().getStreamOffset());
            }
            failure("failed reader is done", () -> wrong.readValue());
        }
        failure("empty source", () -> Json.createReader(new StringReader(" ")).readValue());
        failure("scalar structure", () -> Json.createReader(new StringReader("7")).read());
        failure("invalid JSON", () -> Json.createReader(new StringReader("[1,]")).readValue());
        failure("failed source", () -> Json.createReader(new CharacterSource("", true)).readValue());
        failure("null charset", () -> factory.createReader(new ByteArrayInputStream(new byte[0]), null));

        JsonObject object = Json.createObjectBuilder().add("key", "caf\u00e9")
                .add("array", Json.createArrayBuilder().add(true).addNull()).build();
        JsonArray array = object.getJsonArray("array");
        CharacterSink sink = new CharacterSink(false, false);
        JsonWriter writer = Json.createWriter(sink);
        writer.write((JsonStructure) object);
        System.out.println("character sink=" + sink.text + ":" + sink.flushes + "/" + sink.closes);
        failure("second write", () -> writer.writeArray(array));
        writer.close();
        writer.close();
        System.out.println("character sink close=" + sink.flushes + "/" + sink.closes);
        failure("write after close", () -> writer.write(JsonValue.TRUE));

        ByteSink output = new ByteSink();
        JsonWriter direct = Json.createWriter(output);
        direct.write(Json.createValue("caf\u00e9"));
        System.out.println("byte sink=" + new String(output.bytes.toByteArray(), StandardCharsets.UTF_8)
                + ":" + (output.writes > 0) + "/" + output.individual + "/" + output.flushes + "/" + output.closes);
        direct.close();
        direct.close();
        System.out.println("byte sink close=" + output.flushes + "/" + output.closes);

        Map<String, Object> pretty = new LinkedHashMap<>();
        pretty.put(JsonGenerator.PRETTY_PRINTING, false);
        pretty.put("unused", 42);
        JsonWriterFactory writers = Json.createWriterFactory(pretty);
        pretty.clear();
        System.out.println("writer config=" + writers.getConfigInUse());
        failure("writer config is immutable", () -> writers.getConfigInUse().clear());
        ByteSink encoded = new ByteSink();
        try (JsonWriter latin = writers.createWriter(encoded, StandardCharsets.ISO_8859_1)) {
            latin.writeObject(object);
            System.out.println("pretty byte sink=" + new String(encoded.bytes.toByteArray(), StandardCharsets.ISO_8859_1)
                    .replace("\n", "|") + ":" + encoded.flushes + "/" + encoded.closes);
        }
        System.out.println("pretty byte sink close=" + encoded.flushes + "/" + encoded.closes);
        CharacterSink prettyCharacters = new CharacterSink(false, false);
        try (JsonWriter prettyWriter = writers.createWriter(prettyCharacters)) {
            prettyWriter.writeArray(array);
            System.out.println("pretty character sink=" + prettyCharacters.text.toString().replace("\n", "|"));
        }
        ByteSink factoryBytes = new ByteSink();
        try (JsonWriter factoryUtf8 = writers.createWriter(factoryBytes)) {
            factoryUtf8.write(JsonValue.NULL);
        }
        System.out.println("factory bytes=" + new String(factoryBytes.bytes.toByteArray(), StandardCharsets.UTF_8));

        failure("writer failure", () -> Json.createWriter(new CharacterSink(true, false)).write(JsonValue.TRUE));
        JsonWriter closing = Json.createWriter(new CharacterSink(false, true));
        closing.write(JsonValue.TRUE);
        failure("close failure", () -> closing.close());
        failure("null output charset", () -> writers.createWriter(new ByteSink(), null));
    }
}
