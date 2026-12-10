import jakarta.json.Json;
import jakarta.json.JsonException;
import jakarta.json.JsonValue;
import jakarta.json.stream.JsonLocation;
import jakarta.json.stream.JsonParser;
import jakarta.json.stream.JsonParsingException;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.Reader;
import java.io.StringReader;
import java.nio.charset.Charset;
import java.util.NoSuchElementException;

public final class JsonParserProbe {
    public static void main(String[] args) {
        String json = " \r\n{\"text\":\"line\\n猫😀\\u0041\",\"numbers\":[12345,-2.50,1E+3,18446744073709551617],\"flag\":true,\"off\":false,\"empty\":null}";
        PullReader reader = new PullReader(json, 3);
        JsonParser parser = Json.createParser(reader);
        System.out.println("initial=" + parser.currentEvent() + "/" + pos(parser.getLocation()));
        boolean first = true;
        while (parser.hasNext()) {
            JsonParser.Event event = parser.next();
            JsonLocation location = parser.getLocation();
            String text = "";
            switch (event) {
                case KEY_NAME:
                case VALUE_STRING:
                    text = parser.getString().replace("\n", "\\n");
                    break;
                case VALUE_NUMBER:
                    text = parser.getString() + "/" + parser.getInt() + "/" + parser.getLong()
                            + "/" + parser.getBigDecimal().toString() + "/" + parser.isIntegralNumber();
                    break;
                default:
                    break;
            }
            if (first) {
                System.out.println("incremental=" + (reader.position < json.length()));
                first = false;
            }
            System.out.println(event + "|" + pos(location) + "|" + text + "|" + (event == parser.currentEvent()));
        }
        try {
            parser.next();
        } catch (NoSuchElementException failure) {
            System.out.println("exhausted=" + failure.getClass().getSimpleName());
        }
        parser.close();
        parser.close();
        System.out.println("closed=" + reader.closes);

        JsonParser skipping = Json.createParser(new PullReader("[[1,{\"a\":2}],{\"skip\":[3,4]},false]", 2));
        skipping.next();
        skipping.next();
        skipping.skipArray();
        System.out.println("skip=" + skipping.currentEvent() + "/" + skipping.next());
        skipping.skipObject();
        System.out.println("skip=" + skipping.currentEvent() + "/" + skipping.next() + "/" + skipping.next());
        skipping.close();

        for (String charset : new String[] {"UTF-8", "UTF-16LE", "UTF-16BE", "UTF-32LE", "UTF-32BE"}) {
            String payload = "[\"猫😀\"]";
            byte[] input = charset.startsWith("UTF-32") ? utf32(payload, charset.endsWith("LE"))
                    : payload.getBytes(Charset.forName(charset));
            JsonParser encoded = Json.createParser(new ByteArrayInputStream(input));
            encoded.next();
            encoded.next();
            System.out.println(charset + "=" + encoded.getString() + "/" + pos(encoded.getLocation()));
            encoded.close();
        }

        JsonParser invalid = Json.createParser(new StringReader("[\"\\q\"]"));
        invalid.next();
        try {
            invalid.next();
        } catch (JsonParsingException failure) {
            System.out.println("invalid=" + pos(failure.getLocation()));
        }
        invalid.close();
        JsonParser wrong = Json.createParser(new StringReader("true"));
        wrong.next();
        try {
            wrong.getInt();
        } catch (IllegalStateException failure) {
            System.out.println("wrong-state=" + failure.getClass().getSimpleName());
        }
        wrong.close();

        try {
            Json.createParser(new PullReader("", 0)).next();
        } catch (JsonException failure) {
            System.out.println("read-error=" + failure.getCause().getClass().getSimpleName()
                    + "/" + failure.getCause().getMessage());
        }
        subtrees();
    }

    private static String pos(JsonLocation location) {
        return location.getLineNumber() + "/" + location.getColumnNumber() + "/" + location.getStreamOffset();
    }

    private static void subtrees() {
        JsonParser tree = Json.createParser(new PullReader("[{\"key\":1,\"child\":[null,true],\"key\":2},[false,\"str\"]]", 2));
        tree.next();
        tree.next();
        System.out.println("object=" + tree.getObject() + "/" + tree.currentEvent());
        tree.next();
        System.out.println("array=" + tree.getArray() + "/" + tree.currentEvent() + "/" + tree.next());
        tree.close();

        JsonParser values = Json.createParser(new PullReader("{\"key\":[1e3,-0,2.50],\"bool\":true}", 1));
        values.next();
        values.next();
        System.out.println("key-value=" + values.getValue() + "/" + values.currentEvent());
        values.next();
        System.out.println("nested-value=" + values.getValue() + "/" + values.currentEvent());
        values.next();
        values.next();
        System.out.println("literal-value=" + (values.getValue() == JsonValue.TRUE) + "/" + values.currentEvent());
        try {
            values.getObject();
        } catch (IllegalStateException failure) {
            System.out.println("invalid-object-state=" + failure.getClass().getSimpleName());
        }
        System.out.println("location-text=" + values.getLocation());
        JsonParsingException error = new JsonParsingException("message", new IOException("cause"), values.getLocation());
        System.out.println("exception-constructor=" + error.getMessage() + "/" + error.getCause().getMessage()
                + "/" + pos(error.getLocation()));
        values.close();

        JsonParser malformed = Json.createParser(new PullReader("{\"array\":[1,]}", 2));
        malformed.next();
        try {
            malformed.getObject();
        } catch (JsonParsingException failure) {
            System.out.println("invalid-tree=" + pos(failure.getLocation()));
        }
        malformed.close();
    }

    private static byte[] utf32(String text, boolean littleEndian) {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        for (int index = 0; index < text.length();) {
            int point = text.codePointAt(index);
            for (int offset = 0; offset < 4; offset++) {
                bytes.write(point >>> (8 * (littleEndian ? offset : 3 - offset)));
            }
            index += Character.charCount(point);
        }
        return bytes.toByteArray();
    }

    private static final class PullReader extends Reader {
        private final String text;
        private final int chunk;
        int position;
        int closes;

        PullReader(String text, int chunk) {
            this.text = text;
            this.chunk = chunk;
        }

        @Override
        public int read(char[] chars, int offset, int length) throws IOException {
            if (chunk == 0) {
                throw new IOException("reader failure");
            }
            if (position == text.length()) {
                return -1;
            }
            int count = Math.min(Math.min(chunk, length), text.length() - position);
            text.getChars(position, position + count, chars, offset);
            position += count;
            return count;
        }

        @Override
        public void close() {
            closes++;
        }
    }
}
