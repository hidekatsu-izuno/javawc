import java.util.Arrays;
import java.util.Spliterator;
import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.LongStream;
import java.util.stream.StreamSupport;

public class PrimitiveConversionProbe {
    static int calls;

    static long scale(int i) {
        calls++;
        return 10000000000L * i;
    }

    static void printBits(DoubleStream stream) {
        System.out.println(Arrays.toString(stream.mapToLong(Double::doubleToRawLongBits).toArray()));
    }

    public static void main(String[] args) {
        System.out.println(Arrays.toString(IntStream.of(Integer.MIN_VALUE, -1, 0, Integer.MAX_VALUE)
            .asLongStream().toArray()));
        printBits(IntStream.of(Integer.MIN_VALUE, -1, 0, Integer.MAX_VALUE).asDoubleStream());
        printBits(LongStream.of(Long.MIN_VALUE, -9007199254740993L, 9007199254740992L,
            9007199254740993L, 9007199254740995L, Long.MAX_VALUE).asDoubleStream());
        printBits(IntStream.of(0, 1, 2).mapToDouble(i -> i == 0 ? -0.0 :
            i == 1 ? Double.longBitsToDouble(0x7ff8000000000042L) : 0.5));
        System.out.println(Arrays.toString(DoubleStream.of(-1.75, 0.0, Double.NaN,
            Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY).mapToInt(d -> (int) d)
            .asLongStream().toArray()));
        System.out.println(Arrays.toString(LongStream.of(-2147483649L, 2147483648L)
            .mapToInt(x -> (int) x).asDoubleStream().toArray()));
        LongStream lazy = IntStream.range(-3, 8).mapToLong(PrimitiveConversionProbe::scale);
        System.out.println(calls);
        System.out.println(Arrays.toString(lazy.mapToDouble(x -> x / 4.0)
            .mapToLong(x -> (long) x).filter(x -> x >= 0).limit(2).toArray()));
        System.out.println(calls);
        System.out.println(IntStream.range(0, 5).mapToLong(PrimitiveConversionProbe::scale)
            .asDoubleStream().mapToInt(d -> 1).count());
        System.out.println(calls);
        IntStream input = IntStream.of(1, 2).parallel().onClose(() -> System.out.println("closed"));
        LongStream output = input.asLongStream();
        System.out.println(output.isParallel());
        try {
            input.sum();
        } catch (IllegalStateException expected) {
            System.out.println("linked");
        }
        output.close();
        input.close();
        try {
            IntStream.empty().mapToDouble(null);
        } catch (NullPointerException expected) {
            System.out.println("null mapper");
        }
        try {
            DoubleStream.of(1, 2).mapToLong(d -> { throw new IllegalArgumentException("mapper"); }).sum();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(LongStream.range(9007199254740992L, 9007199254740994L)
            .asDoubleStream().distinct().count());
        System.out.println(IntStream.range(-3, 2).asLongStream().spliterator().characteristics());
        System.out.println(IntStream.range(-3, 2).mapToLong(i -> -i).spliterator().characteristics());
        System.out.println(IntStream.range(-3, 2).asDoubleStream().boxed().spliterator().characteristics());
        System.out.println(LongStream.range(-3, 2).asDoubleStream().boxed().spliterator().characteristics());
        Spliterator.OfLong split = StreamSupport.intStream(
            () -> Arrays.spliterator(new int[]{3, 5, 7}), Spliterator.ORDERED |
            Spliterator.SIZED | Spliterator.SUBSIZED | Spliterator.IMMUTABLE, false)
            .mapToLong(i -> -i).spliterator();
        System.out.println(split.characteristics() + "/" + split.estimateSize());
        split.forEachRemaining((long x) -> System.out.println(x));
    }
}
