import jakarta.json.Json;
import jakarta.json.JsonString;
import jakarta.json.JsonValue;
import jakarta.json.stream.JsonGenerationException;
import jakarta.json.stream.JsonGenerator;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.io.StringWriter;
import java.io.Writer;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;

public final class JsonGeneratorProbe {
    public static void main(String[] args) {
        WriterProbe writer = new WriterProbe();
        JsonGenerator json = Json.createGenerator(writer);
        System.out.println("fluent=" + (json == json.writeStartObject()));
        json.write("name\"\n", "line\t\\\u000e猫😀");
        json.write("int", Integer.MIN_VALUE).write("long", Long.MAX_VALUE);
        json.write("increment", 0.0001).write("negative-zero", -0.0);
        json.write("integer", new BigInteger("123456789012345678901234567890"));
        json.write("decimal", new BigDecimal("123.4500")).write("boolean", false);
        json.write("json", Json.createObjectBuilder().add("child", 3).build());
        json.writeNull("null").writeStartArray("array").write(9).write(-5L).write(true);
        json.write("item").write(1.5).writeNull().write(JsonValue.TRUE);
        json.write(new BigInteger("98765432109876543210")).write(new BigDecimal("8E-4"));
        json.writeStartObject().writeKey("assigned").writeStartArray().write(false).writeEnd();
        json.writeEnd().writeStartArray().writeStartObject().writeEnd().writeEnd().writeEnd();
        json.writeKey("via key").write(4).writeStartObject("empty").writeEnd().writeEnd();
        System.out.println("before-flush=" + writer.text.length() + "/" + writer.flushes);
        json.flush();
        System.out.println(writer.text);
        System.out.println("after-flush=" + writer.writes + "/" + writer.flushes);
        json.close();
        json.close();
        json.flush();
        System.out.println("after-close=" + writer.writes + "/" + writer.flushes + "/" + writer.closes);

        StreamProbe stream = new StreamProbe();
        JsonGenerator utf8 = Json.createGenerator((OutputStream) stream);
        utf8.writeStartArray().write("東京😀").writeEnd();
        utf8.flush();
        System.out.println("utf8=" + new String(stream.toByteArray(), StandardCharsets.UTF_8) + "/" + stream.flushes);
        utf8.close();
        System.out.println("stream-close=" + stream.closes);
        error("closed-stream-flush", utf8::flush);

        WriterProbe incremental = new WriterProbe();
        JsonGenerator large = Json.createGenerator(incremental);
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 10000; i++) {
            text.append('x');
        }
        large.writeStartArray().write(text.toString());
        System.out.println("streaming=" + incremental.text.length() + "/" + incremental.writes);
        large.write(1).writeEnd().close();
        System.out.println("complete=" + incremental.text.length() + "/" + incremental.text.substring(9998));

        WriterProbe state = new WriterProbe();
        JsonGenerator recover = Json.createGenerator(state);
        error("empty-close", recover::close);
        error("root-end", recover::writeEnd);
        error("root-name", () -> recover.write("unnamed", 1));
        recover.writeStartObject();
        error("object-unkeyed", () -> recover.write(1));
        recover.writeKey("key");
        error("duplicate-key-state", () -> recover.writeKey("other"));
        error("pending-key-named", () -> recover.write("other", 1));
        error("nonfinite", () -> recover.write(Double.POSITIVE_INFINITY));
        recover.writeNull();
        error("unfinished-close", recover::close);
        System.out.println("unfinished-open=" + state.closes);
        recover.writeEnd();
        error("multiple-roots", () -> recover.write(1));
        recover.close();
        System.out.println("recovered=" + state.text);

        StringWriter scalar = new StringWriter();
        Json.createGenerator(scalar).write("scalar").close();
        System.out.println("root-scalar=" + scalar);
        StringWriter custom = new StringWriter();
        Json.createGenerator(custom).write(new ApplicationString()).close();
        System.out.println("application-value=" + custom);
        error("null-writer", () -> Json.createGenerator((Writer) null).write("scalar").close());
        error("null-value", () -> Json.createGenerator(new StringWriter()).write((JsonValue) null));
        JsonGenerationException explicit = new JsonGenerationException("generation", new IOException("cause"));
        System.out.println("exception=" + explicit.getMessage() + "/" + explicit.getCause().getMessage());

        WriterProbe failing = new WriterProbe();
        JsonGenerator retry = Json.createGenerator(failing);
        retry.writeStartArray().write(9).writeEnd();
        failing.writeFailures = 1;
        error("write-failure", retry::flush);
        retry.flush();
        failing.flushFailures = 1;
        error("flush-failure", retry::flush);
        failing.closeFailures = 1;
        error("close-failure", retry::close);
        retry.close();
        retry.close();
        System.out.println("retried=" + failing.text + "/" + failing.writes
                + "/" + failing.flushes + "/" + failing.closes);
    }

    private static void error(String name, Runnable call) {
        try {
            call.run();
            System.out.println(name + "=none");
        } catch (RuntimeException error) {
            Throwable cause = error.getCause();
            System.out.println(name + "=" + error.getClass().getName().replace("javax.json", "jakarta.json")
                    + (cause == null ? "" : "/" + cause.getClass().getName() + "/" + cause.getMessage()));
        }
    }

    private static final class WriterProbe extends Writer {
        final StringBuilder text = new StringBuilder();
        int writes;
        int flushes;
        int closes;
        int writeFailures;
        int flushFailures;
        int closeFailures;

        @Override
        public void write(char[] chars, int offset, int count) throws IOException {
            writes++;
            if (writeFailures-- > 0) {
                throw new IOException("write failed");
            }
            text.append(chars, offset, count);
        }

        @Override
        public void flush() throws IOException {
            flushes++;
            if (flushFailures-- > 0) {
                throw new IOException("flush failed");
            }
        }

        @Override
        public void close() throws IOException {
            closes++;
            if (closeFailures-- > 0) {
                throw new IOException("close failed");
            }
        }
    }

    private static final class ApplicationString implements JsonString {
        public String getString() {
            return "application";
        }

        public CharSequence getChars() {
            return getString();
        }

        public ValueType getValueType() {
            return ValueType.STRING;
        }

        public String toString() {
            return "\"application\"";
        }
    }

    private static final class StreamProbe extends ByteArrayOutputStream {
        int flushes;
        int closes;

        @Override
        public void flush() {
            flushes++;
        }

        @Override
        public void close() {
            closes++;
        }
    }
}
