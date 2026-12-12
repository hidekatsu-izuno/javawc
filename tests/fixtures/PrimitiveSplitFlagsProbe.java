import java.util.Spliterator;
import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.LongStream;
import java.util.stream.Stream;

public class PrimitiveSplitFlagsProbe {
    static void show(Stream<?> stream) {
        Spliterator<?> split = stream.spliterator();
        System.out.println(split.characteristics() + " " + split.getExactSizeIfKnown());
    }

    public static void main(String[] args) {
        show(IntStream.range(1, 1).boxed());
        show(IntStream.rangeClosed(4, 3).boxed());
        show(IntStream.rangeClosed(3, 3).boxed());
        show(IntStream.range(1, 10).map(i -> i % 3).boxed());
        show(IntStream.range(1, 10).filter(i -> i % 2 == 0).boxed());
        show(IntStream.range(1, 10).boxed().mapToInt(i -> i).boxed());
        show(IntStream.range(1, 10).boxed().mapToDouble(i -> i).boxed());
        show(DoubleStream.of(1, 2, 3).filter(i -> i > 1).boxed());
        show(IntStream.of(1, 2, 3).mapToObj(i -> i).limit(2));
        show(LongStream.range(1, 10).boxed());
    }
}
