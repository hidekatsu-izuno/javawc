import java.util.AbstractCollection;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.Spliterator;
import java.util.Spliterators;

public class SpliteratorProbe {
    static class Source extends AbstractCollection<String> {
        final ArrayList<String> elements = new ArrayList<>();
        int iterators;
        public int size() { return elements.size(); }
        public Iterator<String> iterator() { iterators++; return elements.iterator(); }
    }

    private static void drain(Spliterator<String> split) {
        split.forEachRemaining(value -> System.out.println(value));
    }

    public static void main(String[] args) {
        Source source = new Source();
        source.elements.add("a");
        Spliterator<String> late = source.spliterator();
        System.out.println(source.iterators);
        source.elements.add("b");
        source.elements.add(null);
        System.out.println(late.estimateSize() + " " + late.characteristics());
        Spliterator<String> batch = late.trySplit();
        System.out.println(batch.estimateSize() + " " + late.estimateSize());
        drain(batch);
        System.out.println(late.tryAdvance(value -> System.out.println(value)));
        System.out.println(source.iterators);

        Spliterator<String> unknown = Spliterators.spliteratorUnknownSize(Arrays.asList("c", "d", "e").iterator(),
                Spliterator.ORDERED | Spliterator.SIZED);
        System.out.println(unknown.getExactSizeIfKnown());
        Spliterator<String> copy = unknown.trySplit();
        System.out.println(copy.estimateSize() + " " + copy.getExactSizeIfKnown());
        System.out.println(copy.characteristics());
        Spliterator<String> prefix = copy.trySplit();
        System.out.println(prefix.getExactSizeIfKnown());
        drain(prefix);
        drain(copy);
        drain(unknown);

        String[] input = {"outside", "f", "g", "h", "i", "outside"};
        Spliterator<String> array = Spliterators.spliterator(input, 1, 5, Spliterator.SORTED);
        System.out.println(array.getComparator() == null);
        Spliterator<String> left = array.trySplit();
        System.out.println(left.getExactSizeIfKnown() + " " + array.getExactSizeIfKnown());
        drain(left);
        System.out.println(array.tryAdvance(value -> System.out.println(value)));
        drain(array);
        System.out.println(array.estimateSize());
        try { Spliterators.spliterator(input, 5, 2, 0); } catch (ArrayIndexOutOfBoundsException ex) {
            System.out.println("bounds");
        }

        System.out.println(Long.toString(0));
        System.out.println(Long.toString(Long.MIN_VALUE));
        System.out.println(Long.toString(Long.MAX_VALUE));
    }
}
