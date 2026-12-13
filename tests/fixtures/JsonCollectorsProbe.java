import jakarta.json.*;
import jakarta.json.stream.JsonCollectors;
import java.util.Map;
import java.util.stream.Collector;
import java.util.stream.Stream;

public class JsonCollectorsProbe {
    static String key(JsonValue value) {
        return value.getValueType().name();
    }

    public static void main(String[] args) {
        JsonValue one = Json.createValue(1);
        JsonValue two = Json.createValue(2);
        JsonValue word = Json.createValue("玉");
        var array = JsonCollectors.toJsonArray();
        System.out.println(Stream.<JsonValue>empty().collect(array));
        System.out.println(Stream.of(one, word, two).collect(array));
        System.out.println(array.characteristics().size());
        var left = array.supplier().get();
        var right = array.supplier().get();
        array.accumulator().accept(left, one);
        array.accumulator().accept(right, two);
        System.out.println(array.finisher().apply(array.combiner().apply(left, right)));

        var entries = JsonCollectors.toJsonObject();
        System.out.println(Stream.of(Map.entry("a", one), Map.entry("b", word)).collect(entries));
        var mapped = JsonCollectors.toJsonObject(JsonCollectorsProbe::key, v -> v);
        System.out.println(Stream.of(one, word, two).collect(mapped));
        System.out.println(mapped.characteristics().contains(Collector.Characteristics.UNORDERED));
        var first = Json.createObjectBuilder().add("first", one);
        var second = Json.createObjectBuilder().add("second", two);
        System.out.println(entries.combiner().apply(first, second).build());

        var groups = JsonCollectors.groupingBy(JsonCollectorsProbe::key);
        var result = Stream.of(one, word, two).collect(groups);
        System.out.println(result.getJsonArray("NUMBER"));
        System.out.println(result.getJsonArray("STRING"));
        var downstream = Collector.of(Json::createArrayBuilder,
            (JsonArrayBuilder builder, JsonValue v) -> builder.add(v).add(v),
            JsonArrayBuilder::addAll, JsonArrayBuilder::build);
        System.out.println(Stream.of(one, two).collect(JsonCollectors.groupingBy(v -> "all", downstream)));
        var a = groups.supplier().get();
        var b = groups.supplier().get();
        groups.accumulator().accept(a, one);
        groups.accumulator().accept(b, two);
        System.out.println(groups.finisher().apply(groups.combiner().apply(a, b)));
        try {
            Stream.of(one).collect(JsonCollectors.groupingBy(v -> null));
        } catch (JsonException e) {
            System.out.println(e.getMessage());
        }
    }
}
