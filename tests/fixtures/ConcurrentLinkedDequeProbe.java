import java.util.ArrayList;
import java.util.Arrays;
import java.util.Deque;
import java.util.Iterator;
import java.util.NoSuchElementException;
import java.util.Spliterator;
import java.util.concurrent.ConcurrentLinkedDeque;
import java.util.concurrent.CountDownLatch;

public final class ConcurrentLinkedDequeProbe {
    private static final class Overridden extends ConcurrentLinkedDeque<Integer> {
        @Override
        public Integer peekFirst() {
            return 91;
        }

        @Override
        public boolean offerLast(Integer value) {
            return super.offerLast(value + 1);
        }
    }

    private static String remaining(Spliterator<Integer> source) {
        ArrayList<Integer> values = new ArrayList<>();
        if (source != null) {
            source.forEachRemaining(values::add);
        }
        return values.toString();
    }

    public static void main(String[] args) throws InterruptedException {
        Deque<Integer> deque = new ConcurrentLinkedDeque<>(Arrays.asList(2, 3));
        deque.addFirst(1);
        deque.push(0);
        deque.offer(4);
        deque.offerFirst(-1);
        deque.addLast(5);
        System.out.println(deque + ":" + deque.getFirst() + ":" + deque.getLast());
        System.out.println(deque.poll() + ":" + deque.pop() + ":" + deque.removeLast());
        System.out.println(deque.element() + ":" + deque.peekLast() + ":" + deque.size());
        deque.addFirst(2);
        deque.addLast(2);
        System.out.println(deque.removeLastOccurrence(2) + ":" + deque.remove(2) + ":" + deque);
        System.out.println(deque.contains(null) + ":" + deque.contains(9));
        try {
            deque.removeFirstOccurrence(null);
        } catch (NullPointerException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        try {
            deque.addAll(Arrays.asList(6, null, 7));
        } catch (NullPointerException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + deque);
        }
        try {
            deque.addAll(deque);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        System.out.println(deque.addAll(new ArrayList<Integer>()) + ":" +
                           deque.addAll(Arrays.asList(6, 7)));
        Iterator<Integer> forward = deque.iterator();
        System.out.println(forward.hasNext() + ":" + deque.pollFirst() + ":" + forward.next());
        forward.remove();
        System.out.println(forward.next() + ":" + deque);
        forward.remove();
        try {
            forward.remove();
        } catch (IllegalStateException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        Iterator<Integer> reverse = deque.descendingIterator();
        System.out.println(reverse.next() + ":" + reverse.next());
        reverse.remove();
        System.out.println(Arrays.toString(deque.toArray(new Integer[] {9, 9, 9, 9, 9})));
        System.out.println(deque.getClass().getSuperclass().getName());
        System.out.println(deque.getClass().getGenericInterfaces()[0].getTypeName());
        deque.clear();
        System.out.println(deque.isEmpty() + ":" + deque.pollLast() + ":" + deque.size());
        try {
            deque.getFirst();
        } catch (NoSuchElementException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        Overridden overridden = new Overridden();
        overridden.add(6);
        System.out.println(overridden.peek() + ":" + overridden.element() + ":" + overridden.poll());
        CountDownLatch available = new CountDownLatch(1);
        Thread producer = new Thread(() -> {
            deque.addAll(Arrays.asList(11, 12, 13));
            available.countDown();
        });
        producer.start();
        available.await();
        System.out.println(deque.pollFirst() + ":" + deque.pollLast() + ":" + deque.pollFirst());
        producer.join();

        ConcurrentLinkedDeque<Integer> fresh = new ConcurrentLinkedDeque<>();
        Spliterator<Integer> empty = fresh.spliterator();
        System.out.println(empty.estimateSize() + ":" + (empty.trySplit() == null));
        fresh.add(23);
        System.out.println(remaining(empty));
        deque.clear();
        Spliterator<Integer> split = deque.spliterator();
        deque.addAll(Arrays.asList(2, 3, 4, 5));
        System.out.println(split.characteristics() + ":" + remaining(split.trySplit()) + ":" +
                           remaining(split.trySplit()) + ":" + remaining(split));
        Spliterator<Integer> live = deque.spliterator();
        ArrayList<Integer> seen = new ArrayList<>();
        live.forEachRemaining(value -> {
            seen.add(value);
            if (value == 2) {
                deque.remove(3);
            }
        });
        System.out.println(seen);
    }
}
