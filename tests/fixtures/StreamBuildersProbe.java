import java.util.Arrays;
import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.function.DoubleConsumer;
import java.util.function.IntConsumer;
import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.Stream;

public class StreamBuildersProbe {
    static class Total implements IntStream.Builder {
        int sum;
        public void accept(int value) { sum += value; }
        public IntStream build() { return IntStream.of(sum); }
    }

    static class Last implements Stream.Builder<String> {
        String last;
        public void accept(String value) { last = value; }
        public Stream<String> build() { return Stream.of(last); }
    }

    static class Product implements DoubleStream.Builder {
        double product = 1.0;
        public void accept(double value) { product *= value; }
        public DoubleStream build() { return DoubleStream.of(product); }
    }

    static void sealed(Runnable operation) {
        try {
            operation.run();
            throw new AssertionError("accepted a sealed builder");
        } catch (IllegalStateException expected) {
            System.out.println("sealed");
        }
    }

    static void describe(Spliterator<?> split) {
        System.out.println(split.getExactSizeIfKnown() + "/" + split.characteristics());
    }

    public static void main(String[] args) {
        System.out.println(new Last().add("first").add("last").build().findFirst().get());
        System.out.println(new Product().add(-2.5).add(2).build().sum());
        describe(Stream.builder().build().spliterator());
        describe(Stream.builder().add(null).build().spliterator());
        System.out.println(IntStream.builder().build().count());
        System.out.println(DoubleStream.builder().build().findFirst().isPresent());

        Stream.Builder<String> words = Stream.builder();
        Consumer<String> sink = words;
        System.out.println(words.add(null) == words);
        for (int i = 0; i < 40; i++) sink.accept("v" + i);
        Stream<String> stream = words.build();
        sealed(() -> words.add("late"));
        sealed(words::build);
        System.out.println(Arrays.toString(stream.toArray()));
        describe(Stream.builder().add("one").add("two").build().spliterator());

        IntStream.Builder ints = IntStream.builder();
        IntConsumer takeInt = ints;
        System.out.println(ints.add(Integer.MIN_VALUE) == ints);
        for (int i = -12; i <= 12; i++) takeInt.accept(i);
        IntStream built = ints.add(Integer.MAX_VALUE).build();
        sealed(() -> takeInt.accept(1));
        sealed(ints::build);
        System.out.println(Arrays.toString(built.toArray()));
        System.out.println(new Total().add(2).add(-5).build().sum());

        DoubleStream.Builder doubles = DoubleStream.builder();
        DoubleConsumer takeDouble = doubles;
        System.out.println(doubles.add(-0.0) == doubles);
        takeDouble.accept(Double.longBitsToDouble(0x7ff8000000000042L));
        for (int i = 0; i < 17; i++) takeDouble.accept(i * 0.125);
        DoubleStream values = doubles.add(Double.NEGATIVE_INFINITY).build();
        sealed(() -> doubles.add(0));
        sealed(doubles::build);
        System.out.println(Arrays.toString(values.mapToLong(Double::doubleToRawLongBits).toArray()));
    }
}
