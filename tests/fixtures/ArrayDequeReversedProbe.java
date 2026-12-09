import java.util.ArrayDeque;
import java.util.Arrays;
import java.util.Deque;
import java.util.Iterator;
import java.util.SequencedCollection;

public final class ArrayDequeReversedProbe {
    public static void main(String[] args) {
        Deque<String> base = new ArrayDeque<>(Arrays.asList("a", "b", "c"));
        Deque<String> reverse = base.reversed();
        SequencedCollection<String> sequenced = base;
        System.out.println("identity " + (reverse.reversed() == base) + " "
            + (sequenced.reversed().reversed() == base));
        System.out.println("edges " + reverse.getFirst() + " " + reverse.getLast());
        reverse.addFirst("front");
        reverse.offerLast("back");
        reverse.addAll(Arrays.asList("x", "y", "x"));
        reverse.remove("x");
        reverse.removeLastOccurrence("x");
        System.out.println("mutation " + base + " " + reverse);
        Iterator<String> iterator = reverse.iterator();
        System.out.println("iterator " + iterator.next() + " " + reverse.descendingIterator().next());
        iterator.remove();
        reverse.retainAll(Arrays.asList("a", "c", "y", "back"));
        StringBuilder traversal = new StringBuilder();
        reverse.forEach(value -> traversal.append(value).append(','));
        System.out.println("traversal " + traversal + " " + base);
        String[] roomy = {"sentinel", "sentinel", "sentinel", "sentinel", "sentinel", "sentinel"};
        System.out.println("array " + (reverse.toArray(roomy) == roomy) + " " + roomy[0] + " "
            + roomy[reverse.size()] + " " + roomy[reverse.size() + 1] + " "
            + reverse.toArray(new String[0])[0] + " " + reverse.toArray()[0]);
        Deque<Object> incompatible = new ArrayDeque<>();
        incompatible.add(Integer.valueOf(5));
        incompatible.add("string");
        try {
            incompatible.reversed().toArray(roomy);
        } catch (ArrayStoreException expected) {
            System.out.println("array-store " + roomy[0]);
        }
        reverse.clear();
        reverse.forEach(null);
        System.out.println("clear " + base.isEmpty() + " " + reverse.poll());
    }
}
