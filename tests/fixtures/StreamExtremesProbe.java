import java.util.Comparator;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class StreamExtremesProbe {
    public static void main(String[] args) {
        Comparator<String> length = (a, b) -> Integer.compare(a.length(), b.length());
        String[] values = {"aa", "b", "ccc", "d", "eee"};
        System.out.println(Stream.of(values).min(length));
        System.out.println(Stream.of(values).max(length));
        System.out.println(Stream.of(values).collect(Collectors.minBy(length)));
        System.out.println(Stream.of(values).collect(Collectors.maxBy(length)));
        System.out.println(Stream.<String>empty().max(length));
        System.out.println(Stream.of("a").min((a, b) -> { throw new AssertionError(); }));
        System.out.println(Stream.of(values).filter(s -> s.length() > 1).map(String::length)
                .min(Comparator.reverseOrder()));
        System.out.println(Stream.of(values).parallel().max(length));
        Stream<String> reusable = Stream.of(values);
        try {
            reusable.min(null);
        } catch (NullPointerException expected) {
            System.out.println("null comparator");
        }
        System.out.println(reusable.max(length));
        try {
            reusable.min(length);
        } catch (IllegalStateException expected) {
            System.out.println("consumed");
        }
        try {
            Stream.of("a", null).min(Comparator.nullsFirst(length));
        } catch (NullPointerException expected) {
            System.out.println("null result");
        }
        System.out.println(Stream.of("a", null, "bbb").max(Comparator.nullsFirst(length)));
        try {
            Stream.of(4, 3, 2, 1).max((a, b) -> {
                if (b == 2) throw new IllegalArgumentException("stop " + a);
                return a.compareTo(b);
            });
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }
}
