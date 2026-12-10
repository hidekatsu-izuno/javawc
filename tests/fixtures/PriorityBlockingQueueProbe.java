import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.Iterator;
import java.util.List;
import java.util.NoSuchElementException;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.PriorityBlockingQueue;
import java.util.concurrent.TimeUnit;

public final class PriorityBlockingQueueProbe {
    private static final class Item implements Comparable<Item> {
        private final int priority;
        private final String label;

        Item(int priority, String label) {
            this.priority = priority;
            this.label = label;
        }

        public int compareTo(Item other) {
            return Integer.compare(priority, other.priority);
        }

        public boolean equals(Object other) {
            return other instanceof Item && priority == ((Item) other).priority;
        }

        public int hashCode() {
            return priority;
        }

        public String toString() {
            return label;
        }
    }

    public static void main(String[] args) throws InterruptedException {
        PriorityBlockingQueue<Integer> queue = new PriorityBlockingQueue<>();
        queue.put(5);
        queue.offer(2, 0L, null);
        queue.add(7);
        System.out.println(queue.remainingCapacity() + ":" + queue.peek() + ":" + Arrays.toString(queue.toArray()));
        List<Integer> first = new ArrayList<>();
        System.out.println(queue.drainTo(first, 2) + ":" + first + ":" + queue.poll());
        System.out.println(queue.poll(1, TimeUnit.MILLISECONDS));
        System.out.println(queue.contains(null) + ":" + queue.remove(null));
        Comparator<Integer> reverse = Comparator.reverseOrder();
        PriorityBlockingQueue<Integer> descending = new PriorityBlockingQueue<>(3, reverse);
        descending.addAll(Arrays.asList(3, 1, 2));
        PriorityBlockingQueue<Integer> copied = new PriorityBlockingQueue<>(descending);
        System.out.println((copied.comparator() == reverse) + ":" + copied.take() + ":" + descending.peek());
        System.out.println(Arrays.toString(copied.toArray(new Integer[] {9,9,9,9})));
        PriorityBlockingQueue<Item> identity = new PriorityBlockingQueue<>();
        Item original = new Item(1, "original");
        Item replacement = new Item(1, "replacement");
        identity.add(original);
        Iterator<Item> snapshot = identity.iterator();
        identity.clear();
        identity.add(replacement);
        System.out.println(snapshot.next());
        snapshot.remove();
        System.out.println(identity.peek() + ":" + snapshot.hasNext());
        try {
            snapshot.next();
        } catch (NoSuchElementException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        CountDownLatch entering = new CountDownLatch(1);
        Thread taker = new Thread(() -> {
            entering.countDown();
            try {
                System.out.println("take=" + queue.take());
            } catch (InterruptedException impossible) {
                throw new AssertionError(impossible);
            }
        });
        taker.start();
        entering.await();
        queue.put(42);
        taker.join();
        Thread.currentThread().interrupt();
        try {
            queue.poll(1, TimeUnit.SECONDS);
        } catch (InterruptedException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + Thread.currentThread().isInterrupted());
        }
        try {
            queue.drainTo(queue);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }
        try {
            new PriorityBlockingQueue<>(0);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
        }
    }
}
