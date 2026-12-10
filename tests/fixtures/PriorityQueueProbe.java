import java.util.Arrays;
import java.util.Comparator;
import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.NoSuchElementException;
import java.util.PriorityQueue;
import java.util.Queue;

public final class PriorityQueueProbe {
    private static String drain(Queue<Integer> queue) {
        StringBuilder result = new StringBuilder();
        for (Integer value; (value = queue.poll()) != null;) {
            if (result.length() != 0) result.append(' ');
            result.append(value.intValue());
        }
        return result.toString();
    }

    public static void main(String[] args) {
        Queue<Integer> natural = new PriorityQueue<Integer>(1);
        natural.addAll(Arrays.asList(9, 6, 3, 7, 1, 5, 2, 1, 4, 8));
        System.out.println("natural " + natural.peek() + " " + natural.remove() + " "
                + natural.remove(Integer.valueOf(6)) + " " + natural.contains(6) + " " + drain(natural));
        System.out.println("empty " + natural.peek() + " " + natural.poll() + " " + natural.size());
        try {
            natural.remove();
        } catch (NoSuchElementException expected) {
            System.out.println("empty remove");
        }

        Comparator<Integer> descending = new Comparator<Integer>() {
            public int compare(Integer first, Integer second) { return Integer.compare(second, first); }
        };
        PriorityQueue<Integer> custom = new PriorityQueue<Integer>(descending);
        custom.addAll(Arrays.asList(3, 2, 8, 1, 6, 5, 2));
        PriorityQueue<Integer> copy = new PriorityQueue<Integer>(custom);
        Iterator<Integer> entries = custom.iterator();
        Integer removed = entries.next();
        entries.remove();
        System.out.println("iterator " + removed + " " + !custom.contains(removed) + " " + entries.hasNext());

        Iterator<Integer> stale = custom.iterator();
        custom.offer(9);
        try {
            stale.next();
        } catch (ConcurrentModificationException expected) {
            System.out.println("concurrent modification");
        }
        Integer[] target = new Integer[custom.size() + 1];
        target[target.length - 1] = -1;
        Integer[] returned = custom.toArray(target);
        System.out.println("typed array " + (returned == target) + " " + (target[target.length - 1] == null));
        System.out.println("copy " + (copy.comparator() == descending) + " " + drain(copy));
        try {
            custom.offer(null);
        } catch (NullPointerException expected) {
            System.out.println("null rejected " + custom.peek());
        }
        System.out.println("custom " + (custom.comparator() == descending) + " " + drain(custom));
        custom.offer(6);
        custom.clear();
        System.out.println("cleared " + custom.isEmpty() + " " + custom.size());

        PriorityQueue<Integer> source = new PriorityQueue<Integer>() {
            public Object[] toArray() { return new Object[] {2, 7, 1, 4}; }
            public Comparator<? super Integer> comparator() { return descending; }
        };
        PriorityQueue<Integer> inherited = new PriorityQueue<Integer>(source);
        System.out.println("subclass copy " + (inherited.comparator() == descending) + " " + drain(inherited));
    }
}
