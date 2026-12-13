import java.util.Spliterator;
import java.util.function.*;

public class PrimitiveSplitDefaultsProbe {
    static class Ints implements Spliterator.OfInt {
        int remaining = 3;
        public long estimateSize() { return remaining; }
        public int characteristics() { return SIZED; }
        public OfInt trySplit() { return null; }
        public boolean tryAdvance(IntConsumer action) {
            if (remaining == 0) return false;
            action.accept(--remaining);
            return true;
        }
    }

    static class Doubles implements Spliterator.OfDouble {
        int remaining = 3;
        public long estimateSize() { return remaining; }
        public int characteristics() { return SIZED; }
        public OfDouble trySplit() { return null; }
        public boolean tryAdvance(DoubleConsumer action) {
            if (remaining == 0) return false;
            action.accept(--remaining + 0.5);
            return true;
        }
    }

    static class Both implements IntConsumer, Consumer<Integer> {
        public void accept(int x) { System.out.println("int " + x); }
        public void accept(Integer x) { System.out.println("boxed " + x); }
    }

    static class BothDouble implements DoubleConsumer, Consumer<Double> {
        public void accept(double x) { System.out.println("double " + x); }
        public void accept(Double x) { System.out.println("boxed " + x); }
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    static void erased(Spliterator.OfPrimitive source, Object consumer) {
        try {
            source.tryAdvance(new Object());
            throw new AssertionError("invalid callback");
        } catch (ClassCastException expected) {
            System.out.println("cast " + source.estimateSize());
        }
        source.tryAdvance(consumer);
        source.forEachRemaining(consumer);
        System.out.println(source.trySplit() == null);
        try {
            source.forEachRemaining(new Object());
            throw new AssertionError("invalid callback on empty source");
        } catch (ClassCastException expected) {
            System.out.println("empty cast " + source.estimateSize());
        }
    }

    static void methods(Class<?> type) {
        int bridges = 0, defaults = 0, declarations = 0;
        for (java.lang.reflect.Method method : type.getDeclaredMethods()) {
            if (method.isBridge()) bridges++;
            if (method.isDefault()) defaults++;
            declarations++;
        }
        System.out.println(type.getName() + " " + declarations + " " + bridges + " " + defaults);
    }

    public static void main(String[] args) {
        Spliterator.OfInt ints = new Ints();
        ints.tryAdvance((Consumer<Integer>) new Both());
        ints.forEachRemaining((int x) -> System.out.println(x));
        Spliterator.OfDouble doubles = new Doubles();
        doubles.tryAdvance((Consumer<Double>) System.out::println);
        doubles.forEachRemaining((double x) -> System.out.println(x));
        methods(Spliterator.OfInt.class);
        methods(Spliterator.OfDouble.class);
        erased(new Ints(), new Both());
        erased(new Doubles(), new BothDouble());
        erased(java.util.Arrays.spliterator(new int[]{8, 9}), new Both());
        erased(java.util.Arrays.spliterator(new double[]{3, 4}), new BothDouble());
        erased(java.util.Arrays.spliterator(new long[]{1, 2}), (LongConsumer) System.out::println);
        boxed(new Ints());
        boxed(new Doubles());
        boxed(java.util.Arrays.spliterator(new int[]{5,6,7}));
        Spliterator<Integer> array = java.util.Arrays.spliterator(new int[]{7,8});
        array.forEachRemaining(new Both());
        Spliterator<Double> values = java.util.Arrays.spliterator(new double[]{2,3});
        values.forEachRemaining(new BothDouble());
        try { ints.tryAdvance((Consumer<Integer>) null); }
        catch (NullPointerException expected) { System.out.println("null"); }
    }

    static void boxed(Spliterator<?> source) {
        System.out.println(source.getExactSizeIfKnown());
        source.tryAdvance(System.out::println);
        source.forEachRemaining(System.out::println);
        System.out.println(source.trySplit() == null);
    }
}
