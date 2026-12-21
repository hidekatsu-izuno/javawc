import java.util.*;
import java.util.concurrent.*;

public class ConcurrentQueueBulkProbe {
    static void inspect(Queue<Integer> q) {
        for (int i = 1; i <= 4; i++) q.add(i);
        List<Integer> seen = new ArrayList<>();
        q.forEach(seen::add);
        System.out.println(q.getClass().getSimpleName() + " " + seen + " " + q.contains(3));
        Integer[] dst = {0, 0, 0, 0, 0, 9};
        System.out.println(Arrays.toString(q.toArray()) + " " + (dst == q.toArray(dst)) + " " + Arrays.toString(dst));
        System.out.println(q.removeIf(x -> x == 2) + " " + q.removeAll(List.of(3)) + " "
                + q.retainAll(List.of(1)) + " " + q + " " + q.isEmpty());
    }

    public static void main(String[] args) throws Exception {
        inspect(new ArrayBlockingQueue<>(8));
        inspect(new ConcurrentLinkedQueue<>());
        inspect(new ConcurrentLinkedDeque<>());
        inspect(new LinkedBlockingQueue<>(8));
        inspect(new LinkedBlockingDeque<>(8));
        inspect(new LinkedTransferQueue<>());
        inspect(new PriorityBlockingQueue<>());
        SynchronousQueue<Integer> sync = new SynchronousQueue<>();
        System.out.println(sync.containsAll(List.of()) + " " + sync.removeAll(List.of(1)) + " " + sync);
        System.out.println(sync.spliterator().characteristics() + " "
                + new LinkedTransferQueue<>().spliterator().characteristics() + " "
                + new LinkedBlockingQueue<>().spliterator().characteristics());
        DelayQueue<Delayed> delayed = new DelayQueue<>();
        System.out.println(delayed.toArray().length + " " + delayed.toArray(new Delayed[0]).length);
        try {
            delayed.remove();
            throw new AssertionError();
        } catch (NoSuchElementException expected) {
            System.out.println("empty");
        }

        LinkedBlockingQueue<Integer> q = new LinkedBlockingQueue<>(1);
        q.put(1);
        CountDownLatch ready = new CountDownLatch(1);
        Thread producer = new Thread(() -> {
            ready.countDown();
            try {
                q.put(2);
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
        });
        producer.setDaemon(true);
        producer.start();
        ready.await();
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(3);
        while (producer.getState() != Thread.State.WAITING) {
            if (System.nanoTime() >= deadline) throw new AssertionError(producer.getState());
            Thread.yield();
        }
        q.removeIf(x -> x == 1);
        producer.join(3000);
        System.out.println(producer.isAlive() + " " + q.poll());
    }
}
