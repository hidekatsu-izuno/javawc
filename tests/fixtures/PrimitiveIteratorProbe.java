import java.util.*;
import java.util.function.*;
import java.util.stream.*;

public class PrimitiveIteratorProbe {
    static class Integers implements PrimitiveIterator.OfInt {
        int i;
        public boolean hasNext() { return i < 3; }
        public int nextInt() { return ++i; }
    }

    static class Both implements IntConsumer, Consumer<Integer> {
        public void accept(int value) { System.out.println("primitive " + value); }
        public void accept(Integer value) { throw new AssertionError("boxed"); }
    }

    static void ints(PrimitiveIterator.OfInt it) {
        System.out.println(it.hasNext() + " " + it.hasNext());
        System.out.println(it.nextInt());
        System.out.println(((Iterator<?>) it).next());
        System.out.println(it.hasNext());
        try { it.forEachRemaining((IntConsumer) null); }
        catch (NullPointerException expected) { System.out.println("null"); }
        it.forEachRemaining((Consumer<Integer>) new Both());
        System.out.println(it.hasNext());
    }

    static void doubles(PrimitiveIterator.OfDouble it) {
        System.out.println(it.hasNext() + " " + it.hasNext());
        System.out.println(it.nextDouble());
        System.out.println(it.next());
        System.out.println(it.hasNext());
        it.forEachRemaining((Consumer<Double>) System.out::println);
        try { it.nextDouble(); }
        catch (NoSuchElementException expected) { System.out.println("empty"); }
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    static void erased(PrimitiveIterator it, Object callback) {
        try { it.forEachRemaining(new Object()); }
        catch (ClassCastException expected) { System.out.println("wrong type"); }
        System.out.println(it.hasNext());
        it.forEachRemaining(callback);
        System.out.println(it.hasNext());
    }

    static void methods(Class<?> type) {
        int count = 0, defaults = 0, bridges = 0;
        for (java.lang.reflect.Method method : type.getDeclaredMethods()) {
            count++;
            if (method.isDefault()) defaults++;
            if (method.isBridge()) bridges++;
        }
        System.out.println(type.getName() + " " + count + " " + defaults + " " + bridges);
    }

    public static void main(String[] args) {
        int[] data = {1, 2, 3, 4, 5, 6, 7, 8};
        Spliterator.OfInt source = Arrays.spliterator(data);
        PrimitiveIterator.OfInt cursor = Spliterators.iterator(source.trySplit());
        System.out.println(cursor.getClass().getName());
        ints(cursor);
        try { cursor.nextInt(); }
        catch (NoSuchElementException expected) { System.out.println("empty"); }
        ints(Spliterators.iterator(source));
        ints(new Integers());
        methods(PrimitiveIterator.OfInt.class);
        methods(PrimitiveIterator.OfDouble.class);
        methods(PrimitiveIterator.OfLong.class);
        erased(new Integers(), new Both());
        erased(Spliterators.iterator(Arrays.spliterator(data, 3, 5)), new Both());
        double[] values = {-0.0, Double.NaN, 0.5, Double.POSITIVE_INFINITY};
        PrimitiveIterator.OfDouble ds = Spliterators.iterator(Arrays.spliterator(values));
        System.out.println(ds.getClass().getName());
        doubles(ds);
        erased(Spliterators.iterator(Arrays.spliterator(values)), (DoubleConsumer) System.out::println);
        try { Spliterators.iterator((Spliterator.OfDouble) null); }
        catch (NullPointerException expected) { System.out.println("null source"); }
        IntStream stream = Arrays.stream(data, 2, 7).map(x -> x * 2);
        PrimitiveIterator.OfInt iterator = stream.iterator();
        data[2] = 42;
        ints(iterator);
        try { stream.iterator(); }
        catch (IllegalStateException expected) { System.out.println("consumed"); }
        doubles(Arrays.stream(values).iterator());
        Iterator<?> boxed = ((BaseStream<?, ?>) IntStream.range(3, 6)).iterator();
        boxed.forEachRemaining(System.out::println);
    }
}
