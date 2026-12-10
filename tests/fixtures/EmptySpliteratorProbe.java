import java.util.*;
import java.util.function.Consumer;

public final class EmptySpliteratorProbe {
    public static void main(String[] args) {
        Spliterator<String> first = Spliterators.emptySpliterator();
        Spliterator<Integer> second = Spliterators.emptySpliterator();
        System.out.println("singleton:" + (first == (Object) second) + ":" + first.getClass().getName() +
            ":" + first.getClass().getSuperclass().getName());
        System.out.println("split:" + (first.trySplit() == null) + ":" + first.estimateSize() +
            ":" + first.getExactSizeIfKnown() + ":" + first.characteristics() + ":" +
            first.hasCharacteristics(Spliterator.SIZED | Spliterator.SUBSIZED) + ":" +
            first.hasCharacteristics(Spliterator.ORDERED));
        Consumer<String> unexpected = value -> { throw new AssertionError(value); };
        System.out.println("advance:" + first.tryAdvance(unexpected));
        first.forEachRemaining(unexpected);
        System.out.println("iterator:" + Spliterators.iterator(first).hasNext());
        try { first.getComparator(); }
        catch (IllegalStateException e) { System.out.println("unsorted"); }
        try { first.tryAdvance(null); }
        catch (NullPointerException e) { System.out.println("null advance"); }
        try { first.forEachRemaining(null); }
        catch (NullPointerException e) { System.out.println("null bulk"); }
    }
}
