import java.util.Arrays;
import java.util.stream.*;

public class StreamSortProbe {
    public static void main(String[] args) {
        System.out.println(Arrays.toString(IntStream.of(4, 1, Integer.MIN_VALUE, -3, 2,
            10, 0, -1, 5, 2, Integer.MAX_VALUE).sorted().toArray()));
        System.out.println(IntStream.of(-5, -8, 3).sorted().asLongStream().sum());
        System.out.println(Arrays.toString(IntStream.empty().sorted().toArray()));
        System.out.println(Arrays.toString(IntStream.of(3, -1, 9).sorted()
            .map(i -> -i).sorted().toArray()));
        System.out.println(Arrays.toString(Stream.of("cc", "aa", "ba")
            .sorted((a, b) -> b.compareTo(a)).toArray(String[]::new)));
        System.out.println(Arrays.toString(LongStream.of(5000000000L, -1, 3).sorted().toArray()));
        System.out.println(Arrays.toString(DoubleStream.of(1.5, 0.0, -0.0, -2.5).sorted().toArray()));
        StringBuilder log = new StringBuilder();
        Stream.of("b", "a").peek(log::append).sorted().limit(0).forEach(log::append);
        IntStream.of(4, 3).peek(log::append).sorted().limit(0).forEach(log::append);
        LongStream.of(6, 5).peek(log::append).sorted().limit(0).forEach(log::append);
        DoubleStream.of(8, 7).peek(log::append).sorted().limit(0).forEach(log::append);
        System.out.println(log);
    }
}
