import java.util.*;
import java.util.function.*;
import java.util.stream.*;

public class IteratorSplitProbe {
    static void info(Spliterator<?> source) {
        System.out.println(source.getClass().getName() + " " + source.characteristics()
                + " " + source.estimateSize() + " " + source.getExactSizeIfKnown());
    }

    static void split(Spliterator<?> source) {
        info(source);
        source.tryAdvance(System.out::println);
        Spliterator<?> prefix = source.trySplit();
        info(prefix);
        Spliterator<?> part = prefix.trySplit();
        info(part);
        part.forEachRemaining(System.out::println);
        prefix.forEachRemaining(System.out::println);
        info(source);
        System.out.println(source.trySplit() == null);
    }

    static void empty(Spliterator<?> source, Spliterator<?> again) {
        info(source);
        System.out.println(source == again);
        System.out.println(source.trySplit() == null);
        System.out.println(source.tryAdvance(System.out::println));
        try { source.forEachRemaining(null); }
        catch (NullPointerException expected) { System.out.println("null"); }
    }

    static void publicMethods() {
        java.lang.reflect.Method[] methods = Spliterators.class.getDeclaredMethods();
        String[] signatures = new String[methods.length];
        int size = 0;
        for (java.lang.reflect.Method m : methods) {
            if (java.lang.reflect.Modifier.isPublic(m.getModifiers())) signatures[size++] = m.toString();
        }
        Arrays.sort(signatures, 0, size);
        for (int i = 0; i < size; i++) System.out.println(signatures[i]);
    }

    public static void main(String[] args) {
        publicMethods();
        empty(Spliterators.emptyIntSpliterator(), Spliterators.emptyIntSpliterator());
        empty(Spliterators.emptyLongSpliterator(), Spliterators.emptyLongSpliterator());
        empty(Spliterators.emptyDoubleSpliterator(), Spliterators.emptyDoubleSpliterator());
        int flags = Spliterator.ORDERED | Spliterator.SIZED | Spliterator.SUBSIZED;
        split(Spliterators.spliterator(IntStream.range(0, 6).iterator(), 6, Spliterator.ORDERED));
        split(Spliterators.spliteratorUnknownSize(IntStream.range(0, 6).iterator(), flags));
        split(Spliterators.spliterator(LongStream.range(10, 16).iterator(), 6, Spliterator.CONCURRENT));
        split(Spliterators.spliteratorUnknownSize(LongStream.range(20, 26).iterator(), flags));
        double[] doubles = {0.5, -0.0, Double.NaN, Double.NEGATIVE_INFINITY, 33};
        split(Spliterators.spliterator(Arrays.stream(doubles).iterator(), 5, 0));
        split(Spliterators.spliteratorUnknownSize(Arrays.stream(doubles).iterator(), flags));
        Spliterator.OfDouble ds = Spliterators.spliterator(Arrays.stream(doubles).iterator(), 5, 0);
        ds.forEachRemaining((double x) -> System.out.println(x));
        Spliterator.OfLong ls = Spliterators.spliteratorUnknownSize(LongStream.of(1, 2).iterator(), 0);
        ls.tryAdvance((long x) -> System.out.println(x));
        ls.forEachRemaining((long x) -> System.out.println(x));
        Spliterator.OfInt ints = Spliterators.spliterator(IntStream.range(0, 4100).iterator(), 4100, Spliterator.SORTED);
        System.out.println(ints.getComparator());
        try { ints.tryAdvance((IntConsumer) null); }
        catch (NullPointerException expected) { System.out.println("null action"); }
        long[] sum = {0};
        Spliterator.OfInt prefix;
        while ((prefix = ints.trySplit()) != null) {
            info(prefix);
            prefix.forEachRemaining((int x) -> sum[0] += x);
            info(ints);
        }
        System.out.println(sum[0]);
        try { Spliterators.spliteratorUnknownSize((PrimitiveIterator.OfInt) null, 0); }
        catch (NullPointerException expected) { System.out.println("null iterator"); }
        split(Spliterators.spliteratorUnknownSize(Arrays.asList("a","b","c","d").iterator(), flags));
    }
}
