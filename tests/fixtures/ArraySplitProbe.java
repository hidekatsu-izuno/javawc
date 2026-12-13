import java.util.*;
import java.util.function.*;
import java.util.stream.*;

public class ArraySplitProbe {
    static void info(Spliterator<?> s) {
        System.out.println(s.getClass().getName() + " " + s.estimateSize() + " "
            + s.getExactSizeIfKnown() + " " + s.characteristics());
    }
    static void boxed(Spliterator<?> s) {
        info(s);
        Spliterator<?> left = s.trySplit();
        info(left);
        left.forEachRemaining(System.out::println);
        s.forEachRemaining(System.out::println);
        info(s);
    }
    public static void main(String[] args) {
        int[] a = {1, 2, 3, 4, 5, 6, 7};
        long[] b = {0L, 1L, Long.MAX_VALUE, -12L, 4L};
        double[] c = {-0.0, 2.5, 3, 5, 7, 9};
        String[] d = {"a", null, "c", "d", "e"};
        IntStream ints = Arrays.stream(a, 1, 5);
        DoubleStream doubles = Arrays.stream(c, 1, 4);
        Spliterator.OfInt i = Arrays.spliterator(a, 1, 6);
        Spliterator.OfInt first = i.trySplit();
        a[1] = 42;
        c[2] = -3;
        System.out.println(Arrays.toString(ints.toArray()));
        System.out.println(Arrays.toString(doubles.toArray()));
        info(first);
        first.tryAdvance((int x) -> System.out.println(x));
        first.forEachRemaining((int x) -> System.out.println(x));
        i.forEachRemaining((int x) -> System.out.println(x));
        info(i);
        Spliterator.OfDouble ds = Arrays.spliterator(c, 0, 5);
        ds.trySplit().forEachRemaining((double x) -> System.out.println(x));
        ds.tryAdvance((double x) -> System.out.println(x));
        info(ds);
        Spliterator.OfLong ls = Arrays.spliterator(b, 1, 4);
        ls.trySplit().tryAdvance((long x) -> System.out.println(x));
        ls.forEachRemaining((long x) -> System.out.println(x));
        info(ls);
        boxed(Arrays.spliterator(a));
        boxed(Arrays.spliterator(b));
        boxed(Arrays.spliterator(c));
        boxed(Arrays.spliterator(d));
        boxed(Arrays.spliterator(d, 1, 5));
        boxed(Spliterators.spliterator(a, 0));
        boxed(Spliterators.spliterator(b, 0));
        boxed(Spliterators.spliterator(c, 0));
        boxed(Spliterators.spliterator(a, 1, 4, Spliterator.ORDERED));
        boxed(Spliterators.spliterator(b, 1, 4, Spliterator.ORDERED));
        boxed(Spliterators.spliterator(c, 1, 4, Spliterator.ORDERED));
        for (int mode = 0; mode < 8; mode++) {
            try {
                switch (mode) {
                    case 0: Arrays.stream(a, -1, 5); break;
                    case 1: Arrays.stream(c, 3, 2); break;
                    case 2: Arrays.spliterator(a, 1, 8); break;
                    case 3: Arrays.spliterator((long[]) null); break;
                    case 4: i.tryAdvance((IntConsumer) null); break;
                    case 5: ds.getComparator(); break;
                    case 6: ds.forEachRemaining((double x) -> { throw new IllegalStateException(); }); break;
                    default: Arrays.spliterator(d, -1, -1);
                }
                throw new AssertionError(mode);
            } catch (RuntimeException e) {
                System.out.println(mode + " " + e.getClass().getName());
            }
        }
        info(ds);
        System.out.println(Arrays.stream(a, 4, 4).count());
        System.out.println(Arrays.stream(c, 0, 0).count());
    }
}
