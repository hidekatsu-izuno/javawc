import java.util.AbstractList;
import java.util.AbstractQueue;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.ListIterator;
import java.util.Objects;
import java.util.Queue;

public class AbstractCollectionsProbe {
    static final class Values extends AbstractList<String> {
        private final ArrayList<String> values = new ArrayList<>();

        @Override public String get(int index) { return values.get(index); }
        @Override public int size() { return values.size(); }
        @Override public String set(int index, String value) { return values.set(index, value); }

        @Override public void add(int index, String value) {
            values.add(index, value);
            modCount++;
        }

        @Override public String remove(int index) {
            String previous = values.remove(index);
            modCount++;
            return previous;
        }
    }

    static final class Bounded extends AbstractQueue<String> {
        private final ArrayList<String> values = new ArrayList<>();

        @Override public Iterator<String> iterator() { return values.iterator(); }
        @Override public int size() { return values.size(); }
        @Override public String peek() { return isEmpty() ? null : values.get(0); }
        @Override public String poll() { return isEmpty() ? null : values.remove(0); }

        @Override public boolean offer(String value) {
            Objects.requireNonNull(value);
            return size() < 3 && values.add(value);
        }
    }

    static void attempt(Runnable operation) {
        try {
            operation.run();
        } catch (RuntimeException exception) {
            System.out.println(exception.getClass().getName()
                + " " + exception.getMessage() + " " + (exception.getCause() != null));
        }
    }

    public static void main(String[] args) {
        Values values = new Values();
        values.add("a");
        values.add("b");
        ListIterator<String> cursor = values.listIterator(1);
        attempt(() -> cursor.set("before"));
        attempt(() -> cursor.remove());
        System.out.println(cursor.nextIndex() + " " + cursor.previousIndex());
        System.out.println(cursor.previous());
        cursor.set("A");
        cursor.add("c");
        System.out.println(cursor.next());
        cursor.remove();
        System.out.println(cursor.previousIndex() + " " + cursor.previous());
        cursor.remove();
        attempt(() -> cursor.previous());
        System.out.println(values.get(0) + " " + values.size());
        attempt(() -> values.listIterator(-1));
        attempt(() -> values.listIterator(2));
        Iterator<String> traversal = values.iterator();
        System.out.println(traversal.next());
        traversal.remove();
        System.out.println(traversal.hasNext());
        attempt(() -> traversal.next());
        values.add(null);
        Iterator<String> invalidated = values.iterator();
        System.out.println(invalidated.next());
        values.add("outside");
        attempt(() -> invalidated.remove());
        attempt(() -> invalidated.next());

        Queue<String> queue = new Bounded();
        System.out.println(queue.peek() + " " + queue.poll());
        attempt(() -> queue.element());
        attempt(() -> queue.remove());
        System.out.println(queue.addAll(Collections.emptyList()));
        attempt(() -> queue.addAll(null));
        attempt(() -> queue.addAll(queue));
        System.out.println(queue.addAll(Arrays.asList("one", "two")));
        attempt(() -> queue.addAll(Arrays.asList("three", "four")));
        System.out.println(queue.offer("full"));
        System.out.println(queue.element() + " " + queue.remove() + " " + queue.poll());
        attempt(() -> queue.add(null));
        System.out.println(queue.size() + " " + queue.peek());
        queue.clear();
        System.out.println(queue.isEmpty() + " " + queue.poll());
    }
}
