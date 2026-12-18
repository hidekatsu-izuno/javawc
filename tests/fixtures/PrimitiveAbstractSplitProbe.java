import java.util.Spliterator;
import java.util.Spliterators;
import java.util.function.DoubleConsumer;
import java.util.function.IntConsumer;
import java.util.function.LongConsumer;

public class PrimitiveAbstractSplitProbe {
    static final class Ints extends Spliterators.AbstractIntSpliterator {
        int cursor;
        int calls;
        final int end;
        Ints(int end) {
            super(end, ORDERED | SIZED);
            this.end = end;
        }
        public boolean tryAdvance(IntConsumer action) {
            if (cursor == end) return false;
            action.accept(Integer.MIN_VALUE + cursor++);
            return true;
        }
        public Spliterator.OfInt trySplit() {
            calls++;
            return super.trySplit();
        }
    }

    static final class Longs extends Spliterators.AbstractLongSpliterator {
        int cursor;
        Longs() { super(Long.MAX_VALUE, ORDERED); }
        public boolean tryAdvance(LongConsumer action) {
            if (cursor == 1027) return false;
            action.accept(Long.MAX_VALUE - cursor++);
            return true;
        }
    }

    static final class Doubles extends Spliterators.AbstractDoubleSpliterator {
        final double[] data = {-0.0, Double.NEGATIVE_INFINITY, Double.NaN, 1.25};
        int cursor;
        Doubles() { super(10, ORDERED); }
        public boolean tryAdvance(DoubleConsumer action) {
            if (cursor == data.length) return false;
            action.accept(data[cursor++]);
            return true;
        }
    }

    static void describe(Spliterator<?> part) {
        System.out.println(part.characteristics() + "/" + part.estimateSize()
                + "/" + part.getExactSizeIfKnown());
    }

    static void ints(int size) {
        Ints values = new Ints(size);
        Spliterator<Integer> erased = values;
        int[] next = {0};
        IntConsumer check = value -> {
            if (value != Integer.MIN_VALUE + next[0]++) throw new AssertionError();
        };
        describe(values);
        Spliterator.OfInt part;
        while ((part = (Spliterator.OfInt) erased.trySplit()) != null) {
            describe(part);
            describe(values);
            part.forEachRemaining(check);
        }
        values.forEachRemaining(check);
        System.out.println(next[0] + "/" + values.calls);
        if (next[0] != size) throw new AssertionError();
    }

    public static void main(String[] args) throws Exception {
        ints(0);
        ints(1);
        ints(3073);
        Longs longs = new Longs();
        Spliterator.OfPrimitive<Long, LongConsumer, Spliterator.OfLong> primitive = longs;
        int[] next = {0};
        LongConsumer check = n -> {
            if (n != Long.MAX_VALUE - next[0]++) throw new AssertionError();
        };
        Spliterator.OfLong part;
        while ((part = primitive.trySplit()) != null) {
            describe(part);
            describe(longs);
            part.forEachRemaining(check);
        }
        if (next[0] != 1027) throw new AssertionError();

        Doubles doubles = new Doubles();
        Spliterator.OfDouble first = doubles.trySplit();
        describe(first);
        describe(doubles);
        first.forEachRemaining((double value) -> System.out.println(Double.doubleToLongBits(value)));
        if (doubles.trySplit() != null) throw new AssertionError();
        System.out.println(Spliterators.AbstractDoubleSpliterator.class
                .getDeclaredConstructor(long.class, int.class).getModifiers());
        System.out.println(Spliterators.AbstractIntSpliterator.class.getDeclaredMethods().length);
    }
}
