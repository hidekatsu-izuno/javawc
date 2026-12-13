import java.util.Arrays;
import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.LongStream;

public class PrimitiveGenerationProbe {
    static int calls;

    public static void main(String[] args) {
        IntStream source = IntStream.generate(() -> ++calls * -3);
        System.out.println(calls);
        System.out.println(Arrays.toString(source.skip(2).limit(3).toArray()));
        System.out.println(calls);
        System.out.println(DoubleStream.generate(() -> ++calls * 0.25)
            .filter(d -> d >= 2.0).findFirst().getAsDouble());
        System.out.println(calls);
        System.out.println(IntStream.generate(() -> ++calls).limit(0).sum());
        System.out.println(calls);
        System.out.println(Arrays.toString(IntStream.iterate(Integer.MAX_VALUE,
            n -> { calls++; return n + 1; }).limit(4).asLongStream().toArray()));
        System.out.println(calls);
        System.out.println(Arrays.toString(DoubleStream.iterate(-0.0,
            n -> { calls++; return n - 0.5; }).limit(3).toArray()));
        System.out.println(calls);
        System.out.println(LongStream.iterate(-3L, x -> x * 3).limit(4).sum());
        System.out.println(LongStream.generate(() -> 7L).limit(3).sum());
        System.out.println(Double.doubleToRawLongBits(DoubleStream.iterate(
            Double.longBitsToDouble(0x7ff8000000000042L), x -> 0.0).findFirst().getAsDouble()));
        try {
            System.out.println(LongStream.iterate(5L, x -> {
                throw new IllegalStateException("successor");
            }).findFirst().getAsLong());
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
        java.util.PrimitiveIterator.OfInt it = IntStream.iterate(2, n -> {
            System.out.println("next " + n);
            return n * 2;
        }).iterator();
        System.out.println(it.hasNext());
        System.out.println(it.hasNext());
        System.out.println(it.nextInt());
        System.out.println(it.nextInt());
        try {
            IntStream.generate(null);
        } catch (NullPointerException expected) {
            System.out.println("null supplier");
        }
        try {
            DoubleStream.iterate(1.0, null);
        } catch (NullPointerException expected) {
            System.out.println("null next");
        }
        try {
            DoubleStream.generate(() -> { throw new IllegalStateException("supplier"); }).findFirst();
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
