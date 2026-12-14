import java.util.List;
import java.util.Set;
import java.util.Map;
import java.util.stream.Collector;
import java.util.stream.Stream;
import static java.util.stream.Collectors.*;

public class UnmodifiableCollectorsProbe {
    static <A, R> R finish(Collector<String, A, R> c) {
        A left = c.supplier().get();
        A right = c.supplier().get();
        c.accumulator().accept(left, "aa");
        c.accumulator().accept(right, "b");
        A both = c.combiner().apply(left, right);
        R snapshot = c.finisher().apply(both);
        c.accumulator().accept(both, "ccc");
        System.out.println(c.characteristics().contains(Collector.Characteristics.UNORDERED)
            + "/" + c.characteristics().contains(Collector.Characteristics.IDENTITY_FINISH));
        return snapshot;
    }

    static void immutable(Runnable action) {
        try {
            action.run();
            throw new AssertionError("mutable result");
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
    }

    static void nullRejected(Runnable action) {
        try {
            action.run();
            throw new AssertionError("accepted null");
        } catch (NullPointerException expected) {
            System.out.println("rejected null");
        }
    }

    public static void main(String[] args) {
        List<String> list = finish(toUnmodifiableList());
        Set<String> set = finish(toUnmodifiableSet());
        Map<String, Integer> map = finish(toUnmodifiableMap(s -> s, String::length));
        System.out.println(list.size() + "/" + list.get(0) + "/" + list.get(1));
        System.out.println(set.size() + "/" + set.contains("aa") + "/" + set.contains("b"));
        System.out.println(map.size() + "/" + map.get("aa") + "/" + map.get("b"));
        immutable(() -> list.add("no"));
        immutable(() -> set.remove("aa"));
        immutable(() -> map.put("aa", 9));
        immutable(() -> Stream.empty().collect(toUnmodifiableList()).add("no"));
        System.out.println(Stream.of("x", "x", "y").collect(toUnmodifiableList()));
        System.out.println(Stream.of("x", "x", "y").collect(toUnmodifiableSet()).size());
        System.out.println(Stream.of("a", "b", "aa").collect(toUnmodifiableMap(String::length, s -> s, String::concat)).get(1));
        Map<Integer, List<String>> groups = Stream.of("ab", "x", "cd").collect(groupingBy(String::length, toUnmodifiableList()));
        System.out.println(groups.get(2));
        immutable(() -> groups.get(2).clear());
        try {
            Stream.of("x", "y").collect(toUnmodifiableMap(String::length, s -> s));
            throw new AssertionError("accepted duplicate");
        } catch (IllegalStateException expected) {
            System.out.println("duplicate");
        }
        nullRejected(() -> Stream.of("a", null).collect(toUnmodifiableList()));
        nullRejected(() -> Stream.of("a", null).collect(toUnmodifiableSet()));
        nullRejected(() -> Stream.of("a").collect(toUnmodifiableMap(s -> null, s -> s)));
        nullRejected(() -> Stream.of("a").collect(toUnmodifiableMap(s -> s, s -> null)));
        nullRejected(() -> toUnmodifiableMap(null, s -> s));
        nullRejected(() -> toUnmodifiableMap(s -> s, null));
        nullRejected(() -> toUnmodifiableMap(s -> s, s -> s, null));
    }
}
