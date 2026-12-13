import java.util.Arrays;
import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.LongStream;

public class PrimitiveWhileProbe {
    static int tested, advanced;

    static void trace() {
        System.out.println(tested + "/" + advanced);
        tested = advanced = 0;
    }

    public static void main(String[] args) {
        IntStream ints = IntStream.iterate(-2, i -> { tested++; return i < 3; },
            i -> { advanced++; return i + 1; });
        trace();
        System.out.println(Arrays.toString(ints.toArray()));
        trace();
        System.out.println(DoubleStream.iterate(3.25, d -> { tested++; return d < 1; },
            d -> { advanced++; return d + 0.25; }).count());
        trace();
        System.out.println(Arrays.toString(DoubleStream.iterate(-0.0,
            d -> { tested++; return d < 1; }, d -> { advanced++; return d + 0.25; })
            .limit(2).toArray()));
        trace();
        System.out.println(Arrays.toString(IntStream.iterate(0, i -> { advanced++; return i + 1; })
            .takeWhile(i -> { tested++; return i < 4; }).toArray()));
        trace();
        System.out.println(Arrays.toString(IntStream.of(1, 2, 0, 3, 0)
            .dropWhile(i -> { tested++; return i > 0; }).toArray()));
        trace();
        System.out.println(Arrays.toString(DoubleStream.of(-2, -1, -0.0, -1, 2, 3)
            .dropWhile(d -> { tested++; return d < 0; })
            .takeWhile(d -> { advanced++; return d < 2; }).toArray()));
        trace();
        System.out.println(LongStream.iterate(1, i -> i <= 9, i -> i + 1)
            .dropWhile(i -> i < 3).takeWhile(i -> i < 6).sum());
        try {
            DoubleStream.iterate(0, null, d -> d + 1);
        } catch (NullPointerException expected) {
            System.out.println("null guard");
        }
        try {
            IntStream.of(0).takeWhile(null);
        } catch (NullPointerException expected) {
            System.out.println("null test");
        }
        try {
            DoubleStream.of(1, 2).dropWhile(d -> { throw new IllegalArgumentException("test"); }).sum();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
