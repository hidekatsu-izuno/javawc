import java.util.Arrays;
import java.util.PrimitiveIterator;
import java.util.Spliterator;
import java.util.function.DoubleConsumer;
import java.util.function.IntConsumer;
import java.util.stream.DoubleStream;
import java.util.stream.IntStream;
import java.util.stream.StreamSupport;

public class PrimitiveSupportProbe {
    static final int FLAGS = Spliterator.ORDERED | Spliterator.SIZED;
    static int created, read;

    static class Ints implements Spliterator.OfInt {
        int index;
        public boolean tryAdvance(IntConsumer sink) {
            if (index == 6) return false;
            read++;
            sink.accept(index++ - 3);
            return true;
        }
        public long estimateSize() { return 6 - index; }
        public int characteristics() { return FLAGS; }
        public OfInt trySplit() { return null; }
    }

    static class Doubles implements Spliterator.OfDouble {
        int index;
        public boolean tryAdvance(DoubleConsumer sink) {
            if (index == 4) return false;
            read++;
            sink.accept(index++ * 0.5 - 1.25);
            return true;
        }
        public long estimateSize() { return 4 - index; }
        public int characteristics() { return FLAGS; }
        public OfDouble trySplit() { return null; }
    }

    static Ints ints() { created++; return new Ints(); }
    static Doubles doubles() { created++; return new Doubles(); }
    static void trace() { System.out.println(created + "/" + read); }

    public static void main(String[] args) {
        IntStream first = StreamSupport.intStream(new Ints(), true);
        System.out.println(first.isParallel());
        System.out.println(Arrays.toString(first.sequential().filter(i -> i != -2)
            .map(i -> i * 3).limit(2).toArray()));
        trace();
        System.out.println(StreamSupport.doubleStream(new Doubles(), false)
            .map(d -> d * 2).filter(d -> d > -2).findFirst().getAsDouble());
        trace();
        PrimitiveIterator.OfInt cursor = StreamSupport.intStream(
            PrimitiveSupportProbe::ints, FLAGS, false).iterator();
        trace();
        System.out.println(cursor.hasNext());
        System.out.println(cursor.nextInt());
        System.out.println(cursor.nextInt());
        trace();
        DoubleStream supplied = StreamSupport.doubleStream(
            PrimitiveSupportProbe::doubles, FLAGS, true);
        System.out.println(supplied.isParallel());
        trace();
        System.out.println(supplied.sequential().sum());
        trace();
        System.out.println(StreamSupport.intStream(PrimitiveSupportProbe::ints, FLAGS, false).count());
        trace();
        System.out.println(StreamSupport.doubleStream(PrimitiveSupportProbe::doubles, FLAGS, false)
            .limit(0).sum());
        trace();
        System.out.println(StreamSupport.intStream(Arrays.spliterator(
            new int[]{Integer.MIN_VALUE, 1}), false).sum());
        System.out.println(Arrays.toString(StreamSupport.doubleStream(Arrays.spliterator(
            new double[]{-0.0, Double.NaN, Double.POSITIVE_INFINITY}), false).toArray()));
        try {
            StreamSupport.doubleStream((Spliterator.OfDouble) null, false);
        } catch (NullPointerException expected) {
            System.out.println("null source");
        }
        try {
            StreamSupport.intStream(() -> { throw new IllegalStateException("supplier"); },
                FLAGS, false).sum();
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
