import jakarta.json.Json;
import jakarta.json.JsonException;
import jakarta.json.JsonValue;
import jakarta.json.stream.JsonLocation;
import jakarta.json.stream.JsonParser;
import jakarta.json.stream.JsonParsingException;
import java.io.IOException;
import java.io.Reader;
import java.io.StringReader;
import java.util.Iterator;
import java.util.Map;
import java.util.Spliterator;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public final class JsonParserStreamProbe {
    public static void main(String[] args) {
        if (args.length != 0) {
            sequenceEdges();
            return;
        }

        JsonParser arrays = Json.createParser(new StringReader("[[],[1,{\"n\":2},[3]],false]"));
        arrays.next();
        arrays.next();
        System.out.println("empty-array=" + arrays.getArrayStream().count() + "/" + arrays.currentEvent());
        arrays.next();
        System.out.println("array=" + arrays.getArrayStream().map(JsonValue::toString)
                .collect(Collectors.joining("|")) + "/" + arrays.currentEvent()
                + "/" + arrays.next() + "/" + arrays.next());
        arrays.close();

        JsonParser objects = Json.createParser(new StringReader("[{},{\"d\":1,\"d\":2,\"nested\":{\"z\":3}}]"));
        objects.next();
        objects.next();
        System.out.println("empty-object=" + objects.getObjectStream().count() + "/" + objects.currentEvent());
        objects.next();
        Iterator<Map.Entry<String, JsonValue>> entries = objects.getObjectStream().iterator();
        while (entries.hasNext()) {
            Map.Entry<String, JsonValue> entry = entries.next();
            System.out.println("entry=" + entry.getKey() + "/" + entry.getValue() + "/" + objects.currentEvent());
        }
        System.out.println("object-exhausted=" + objects.currentEvent() + "/" + objects.next());
        objects.close();

        PullReader source = new PullReader("[[1,2,3],{\"o\":[17,18],\"p\":20},0]", 1);
        JsonParser partial = Json.createParser(source);
        partial.next();
        partial.next();
        int before = source.position;
        Stream<JsonValue> lazy = partial.getArrayStream();
        System.out.println("array-lazy=" + (before == source.position));
        System.out.println("array-first=" + lazy.findFirst().get() + "/" + partial.currentEvent());
        lazy.close();
        System.out.println("array-stream-close=" + source.closes);
        partial.skipArray();
        System.out.println("after-array-skip=" + partial.currentEvent() + "/" + partial.next());
        Stream<Map.Entry<String, JsonValue>> object = partial.getObjectStream();
        Map.Entry<String, JsonValue> single = object.findFirst().get();
        System.out.println("object-first=" + single.getKey() + "/" + single.getValue() + "/" + partial.currentEvent());
        try {
            single.setValue(JsonValue.NULL);
        } catch (UnsupportedOperationException failure) {
            System.out.println("entry-immutable=" + failure.getClass().getSimpleName());
        }
        object.close();
        System.out.println("object-stream-close=" + source.closes);
        partial.skipObject();
        System.out.println("after-object-skip=" + partial.currentEvent() + "/" + partial.next() + "/" + partial.next());
        partial.close();
        partial.close();
        System.out.println("parser-close=" + source.closes);

        JsonParser protocol = Json.createParser(new StringReader("[1]"));
        protocol.next();
        Spliterator<JsonValue> split = protocol.getArrayStream().spliterator();
        System.out.println("split=" + split.characteristics() + "/" + split.estimateSize()
                + "/" + split.getExactSizeIfKnown() + "/" + (split.trySplit() == null));
        try {
            split.tryAdvance(null);
        } catch (NullPointerException failure) {
            System.out.println("null-consumer=" + failure.getClass().getSimpleName());
        }
        split.forEachRemaining(value -> System.out.println("remaining=" + value));
        System.out.println("split-end=" + protocol.currentEvent());
        protocol.close();

        JsonParser scalar = Json.createParser(new StringReader("true"));
        System.out.println("single-value=" + scalar.getValueStream().findFirst().get());
        scalar.close();
        JsonParser rootArray = Json.createParser(new StringReader("[]"));
        rootArray.next();
        expect("nested-value-stream", rootArray::getValueStream);
        expect("wrong-object-stream", rootArray::getObjectStream);
        rootArray.close();

        JsonParser malformed = Json.createParser(new StringReader("[1,]"));
        malformed.next();
        try {
            malformed.getArrayStream().forEach(value -> {});
        } catch (JsonParsingException error) {
            System.out.println("malformed=" + position(error.getLocation()));
        }
        malformed.close();
        JsonParser badInput = Json.createParser(new PullReader("", 0));
        try {
            badInput.getValueStream().findFirst();
        } catch (JsonException failure) {
            System.out.println("input-error=" + failure.getCause().getClass().getSimpleName()
                    + "/" + failure.getCause().getMessage());
        }
        badInput.close();

        JsonParser callback = Json.createParser(new StringReader("[1,2]"));
        callback.next();
        RuntimeException marker = new RuntimeException("consumer");
        try {
            callback.getArrayStream().forEach(value -> { throw marker; });
        } catch (RuntimeException failure) {
            System.out.println("consumer-error=" + (failure == marker) + "/" + callback.currentEvent());
        }
        callback.skipArray();
        callback.close();

        PullReader failingClose = new PullReader("[]", 1);
        failingClose.failClose = true;
        JsonParser owned = Json.createParser(failingClose);
        owned.getValueStream().close();
        try {
            owned.close();
        } catch (JsonException failure) {
            System.out.println("close-error=" + failure.getCause().getClass().getSimpleName()
                    + "/" + failure.getCause().getMessage());
        }
        owned.close();
        System.out.println("close-retry=" + failingClose.closes);
    }

    private static void sequenceEdges() {
        for (String input : new String[] {"", "  ", "1 2 true", " [] {\"d\":3} \"text\" "}) {
            JsonParser parser = Json.createParser(new PullReader(input, 1));
            StringBuilder values = new StringBuilder();
            try {
                parser.getValueStream().forEach(value -> values.append(value).append('/'));
                System.out.println("sequence=" + values + "/" + parser.currentEvent());
            } catch (JsonException failure) {
                System.out.println("sequence-error=" + values + "/" + failure.getClass().getSimpleName());
            }
            parser.close();
        }
        JsonParser malformed = Json.createParser(new StringReader("1 {"));
        try {
            malformed.getValueStream().forEach(value -> System.out.println("before-error=" + value));
        } catch (JsonParsingException failure) {
            System.out.println("sequence-malformed=" + failure.getClass().getSimpleName());
        }
        malformed.close();
    }

    private static void expect(String name, Runnable run) {
        try {
            run.run();
        } catch (RuntimeException failure) {
            System.out.println(name + "=" + failure.getClass().getSimpleName());
        }
    }

    private static String position(JsonLocation location) {
        return location.getLineNumber() + "/" + location.getColumnNumber() + "/" + location.getStreamOffset();
    }

    private static final class PullReader extends Reader {
        private final String text;
        private final int chunk;
        int position;
        int closes;
        boolean failClose;

        PullReader(String text, int chunk) {
            this.text = text;
            this.chunk = chunk;
        }

        @Override
        public int read(char[] destination, int offset, int length) throws IOException {
            if (chunk == 0) {
                throw new IOException("probe read failed");
            }
            if (position == text.length()) {
                return -1;
            }
            int size = Math.min(Math.min(chunk, length), text.length() - position);
            text.getChars(position, position + size, destination, offset);
            position += size;
            return size;
        }

        @Override
        public void close() throws IOException {
            closes++;
            if (failClose) {
                failClose = false;
                throw new IOException("probe close failed");
            }
        }
    }
}
