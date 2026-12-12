import java.util.Comparator;
import java.util.function.*;

public class FunctionalCompositionProbe {
    static void expectNull(Runnable action) {
        try {
            action.run();
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }

    static final class Printer implements Consumer<String> {
        public void accept(String value) {
            System.out.println("custom-" + value);
        }
    }

    static void consumers(String prefix) {
        Consumer<String> first = s -> System.out.println(prefix + s);
        Consumer<Object> next = System.out::println;
        first.andThen(next).andThen(first).accept("value");
        new Printer().andThen(first).accept("dispatch");
        BiConsumer<String, String> pair = (s, t) -> System.out.println(s + t);
        pair.andThen((s, t) -> System.out.println(t + s)).accept("a", "b");
        IntConsumer ints = System.out::println;
        ints.andThen(i -> System.out.println(i + 2)).accept(3);
        LongConsumer longs = System.out::println;
        longs.andThen(l -> System.out.println(l - 1)).accept(5000000000L);
        DoubleConsumer doubles = System.out::println;
        doubles.andThen(d -> System.out.println(d * 2)).accept(2.5);
        Consumer<String> fail = s -> { throw new IllegalArgumentException(s); };
        try {
            fail.andThen(next).accept("stop");
        } catch (IllegalArgumentException expected) {
            System.out.println("caught");
        }
        expectNull(() -> first.andThen(null));
        expectNull(() -> pair.andThen(null));
    }

    static void primitives() {
        IntUnaryOperator add = i -> i + 2;
        IntUnaryOperator twice = i -> 2 * i;
        System.out.println(add.compose(twice).andThen(IntUnaryOperator.identity()).applyAsInt(5));
        System.out.println(add.andThen(twice).applyAsInt(5));
        LongUnaryOperator sub = l -> l - 3;
        System.out.println(LongUnaryOperator.identity().andThen(sub).compose(l -> l * 5).applyAsLong(3000000000L));
        DoubleUnaryOperator half = x -> x / 2;
        System.out.println(DoubleUnaryOperator.identity().compose(half).andThen(x -> x + 1).applyAsDouble(7));
        expectNull(() -> add.compose(null));
        expectNull(() -> sub.andThen(null));
    }

    public static void main(String[] args) throws Exception {
        consumers("prefix-");
        primitives();
        UnaryOperator<String> identity = UnaryOperator.identity();
        System.out.println(identity.apply("hello"));
        System.out.println(identity.apply(null) == null);
        System.out.println(identity.andThen(String::length).apply("hello"));
        BiFunction<String, String, String> join = (s, t) -> s + t;
        System.out.println(join.andThen(String::length).apply("one", "two"));
        Comparator<String> byLength = (s, t) -> s.length() - t.length();
        BinaryOperator<String> min = BinaryOperator.minBy(byLength);
        BinaryOperator<String> max = BinaryOperator.maxBy(byLength);
        System.out.println(min.apply("a", "bb"));
        System.out.println(max.apply("a", "bb"));
        System.out.println(min.apply("bb", "a"));
        System.out.println(max.apply("bb", "a"));
        System.out.println(min.apply("a", "b"));
        System.out.println(max.apply("a", "b"));
        System.out.println(max.andThen(String::length).apply("a", "bbb"));
        Comparator<String> extreme = (s, t) -> Integer.MIN_VALUE;
        System.out.println(BinaryOperator.maxBy(extreme).apply("a", "b"));
        expectNull(() -> join.andThen(null));
        expectNull(() -> BinaryOperator.minBy(null));
        expectNull(() -> BinaryOperator.maxBy(null));
        System.out.println(Consumer.class.getMethod("andThen", Consumer.class).isDefault());
        System.out.println(BiFunction.class.getMethod("andThen", Function.class).getGenericReturnType().getTypeName());
        System.out.println(BinaryOperator.class.getGenericInterfaces()[0].getTypeName());
    }
}
