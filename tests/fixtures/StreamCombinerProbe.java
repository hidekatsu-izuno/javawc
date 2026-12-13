import java.util.stream.Stream;

public class StreamCombinerProbe {
    public static void main(String[] args) {
        System.out.println(Stream.of("abc", "de").reduce(1,
            (n, s) -> n + s.length(), (a, b) -> {
                throw new AssertionError("unexpected combine");
            }).intValue());
        System.out.println(Stream.<String>empty().reduce(42, (n, s) -> n + s.length(), Integer::sum).intValue());
        Stream<String> stream = Stream.of("x");
        try {
            stream.reduce(0, (n, s) -> n + 1, null);
        } catch (NullPointerException e) {
            System.out.println("null combiner");
        }
        System.out.println(stream.reduce(0, (n, s) -> n + 1, Integer::sum).intValue());
    }
}
