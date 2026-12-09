import java.util.AbstractSequentialList;
import java.util.Arrays;
import java.util.Deque;
import java.util.Iterator;
import java.util.LinkedList;
import java.util.ListIterator;

public final class LinkedListProbe {
    static final class Observable extends LinkedList<String> {
        final Object marker = new Object();

        @Override public void addFirst(String value) {
            super.addFirst(value + "!");
        }
    }

    static final class Sequential extends AbstractSequentialList<String> {
        private final LinkedList<String> contents = new LinkedList<>();

        @Override public int size() {
            return contents.size();
        }

        @Override public ListIterator<String> listIterator(int index) {
            return contents.listIterator(index);
        }
    }

    public static void main(String[] args) {
        LinkedList<String> list = new LinkedList<>();
        Deque<String> deque = list;
        System.out.println(list.isEmpty() + " " + deque.peekFirst() + " " + deque.pollLast());
        expect(() -> deque.getLast());
        expect(() -> deque.removeFirst());
        deque.push(null);
        deque.offerLast("tail");
        deque.offerFirst("head");
        deque.offer("other");
        System.out.println(deque.element() + " " + deque.getLast() + " " + deque.pop());
        System.out.println(deque.peek() + " " + list.contains(null) + " " + list.indexOf(null));
        list.add(2, "tail");
        System.out.println(list.lastIndexOf("tail") + " " + list.removeLastOccurrence("tail") + " " + list.lastIndexOf("tail"));
        System.out.println(deque.removeFirstOccurrence(null) + " " + deque.poll() + " " + list.size());
        list.addAll(Arrays.asList("a", "b", "c", "d", "e"));
        list.addAll(2, list);
        System.out.println(list.size() + " " + list.get(1) + " " + list.get(list.size() - 1));
        System.out.println(list.set(2, "changed") + " " + list.remove(2));
        expect(() -> list.get(-1));
        expect(() -> list.listIterator(99));

        ListIterator<String> cursor = list.listIterator(2);
        expect(() -> cursor.set("unread"));
        System.out.println(cursor.nextIndex() + " " + cursor.previousIndex() + " " + cursor.previous());
        cursor.set("edited");
        cursor.remove();
        cursor.add("inserted");
        System.out.println(cursor.previous() + " " + cursor.next() + " " + cursor.next());
        cursor.remove();
        expect(() -> cursor.remove());
        cursor.forEachRemaining(value -> System.out.print(value + " "));
        System.out.println();
        expect(() -> cursor.next());
        Iterator<String> invalidated = list.iterator();
        list.addLast("structural");
        expect(() -> invalidated.next());
        Iterator<String> descending = list.descendingIterator();
        System.out.println(descending.next());
        descending.remove();
        System.out.println(descending.next() + " " + list.getLast());

        String[] exact = list.toArray(new String[0]);
        String[] extra = new String[exact.length + 2];
        extra[exact.length] = "terminator";
        extra[exact.length + 1] = "untouched";
        System.out.println((list.toArray(extra) == extra) + " " + extra[exact.length] + " " + extra[exact.length + 1]);
        System.out.println(exact.getClass().getName() + " " + exact.length + " " + exact[0]);
        LinkedList<Object> mixed = new LinkedList<>(Arrays.asList("accepted", 1, "not copied"));
        String[] typed = {"old", "old", "old"};
        expect(() -> mixed.toArray(typed));
        System.out.println(typed[0] + " " + typed[1] + " " + typed[2]);

        Observable original = new Observable();
        original.offerFirst("override");
        Observable cloned = (Observable) original.clone();
        cloned.set(0, "copy");
        System.out.println(original.getFirst() + " " + cloned.getFirst() + " " + (original.marker == cloned.marker));
        list.clear();
        System.out.println(list.size() + " " + list.toArray().length + " " + list.descendingIterator().hasNext());

        list.addAll(Arrays.asList("a", null, "b", "a"));
        System.out.println(list.equals(Arrays.asList("a", null, "b", "a")) + " " + list.hashCode() + " " + list);
        System.out.println(list.containsAll(Arrays.asList(null, "b")) + " " + list.containsAll(Arrays.asList("absent")));
        System.out.println(list.removeAll(Arrays.asList("a")) + " " + list.retainAll(Arrays.asList("b")) + " " + list);
        LinkedList<Object> recursive = new LinkedList<>();
        recursive.add(null);
        recursive.add(recursive);
        System.out.println(recursive);

        Sequential sequential = new Sequential();
        sequential.add(0, "middle");
        sequential.addAll(1, Arrays.asList("right", "last"));
        sequential.addAll(Arrays.asList("appended"));
        System.out.println(sequential.get(2) + " " + sequential.set(0, "first") + " " + sequential.remove(1) + " " + sequential);
        expect(() -> sequential.get(sequential.size()));
    }

    private static void expect(Runnable action) {
        try {
            action.run();
            throw new AssertionError("Expected failure");
        } catch (RuntimeException expected) {
            System.out.println(expected.getClass().getName() + " " + expected.getMessage());
        }
    }
}
