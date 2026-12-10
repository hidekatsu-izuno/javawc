import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.stream.Collectors;

public class ArrayBlockingQueueProbe {
    private static void parked(Thread thread) {
        long limit = System.nanoTime() + 5_000_000_000L;
        while (thread.getState() != Thread.State.WAITING) {
            if (!thread.isAlive() || System.nanoTime() > limit) {
                throw new AssertionError(thread.getState());
            }
            Thread.yield();
        }
    }

    private static void join(Thread thread) throws InterruptedException {
        thread.join(5000);
        if (thread.isAlive()) throw new AssertionError("worker remains parked");
    }

    public static void main(String[] args) throws Exception {
        ArrayBlockingQueue<String> queue = new ArrayBlockingQueue<>(
                3, true, Arrays.asList("a", "b"));
        System.out.println(queue.size() + " | " + queue.remainingCapacity() + " | " + queue.peek());
        System.out.println(queue.offer("c") + " | " + queue.offer("d") + " | " + queue.poll());
        System.out.println(queue.contains("b") + " | " + queue.remove("b") + " | " + queue);
        System.out.println(queue.spliterator().characteristics() + " | " + queue.stream()
                .collect(Collectors.toList()));
        System.out.println(queue.getClass().getMethod("put", Object.class).getExceptionTypes()[0]);

        List<String> destination = new ArrayList<>();
        queue.add("d");
        queue.add("e");
        System.out.println(queue.drainTo(destination, 2) + " | " + destination + " | " + queue);
        destination = new ArrayList<String>() {
            @Override public boolean add(String item) { throw new UnsupportedOperationException(); }
        };
        try {
            queue.drainTo(destination);
        } catch (UnsupportedOperationException expected) {
            System.out.println("failed drain retained " + queue.peek());
        }
        queue.clear();

        String first = new String("same");
        String second = new String("same");
        queue.add(first);
        queue.add(second);
        Iterator<String> entries = queue.iterator();
        System.out.println(entries.next() == first);
        System.out.println(queue.poll() == first);
        entries.remove();
        System.out.println(queue.peek() == second);
        System.out.println(entries.next() == second);
        entries.remove();
        System.out.println(queue.isEmpty());

        String[] received = new String[3];
        Thread[] takers = new Thread[3];
        for (int i = 0; i < takers.length; i++) {
            final int index = i;
            takers[i] = new Thread(() -> {
                try {
                    received[index] = queue.take();
                } catch (InterruptedException failure) {
                    throw new AssertionError(failure);
                }
            });
            takers[i].setDaemon(true);
            takers[i].start();
            parked(takers[i]);
        }
        for (String value : Arrays.asList("x", "y", "z")) queue.put(value);
        for (Thread taker : takers) join(taker);
        System.out.println(Arrays.toString(received));
        System.out.println(queue.poll(2, TimeUnit.MILLISECONDS));

        ArrayBlockingQueue<String> full = new ArrayBlockingQueue<>(1);
        full.put("old");
        System.out.println(full.offer("blocked", 2, TimeUnit.MILLISECONDS));
        Thread putter = new Thread(() -> {
            try {
                full.put("new");
            } catch (InterruptedException failure) {
                throw new AssertionError(failure);
            }
        });
        putter.setDaemon(true);
        putter.start();
        parked(putter);
        System.out.println(full.take());
        join(putter);
        System.out.println(full.poll());

        Thread interrupted = new Thread(() -> {
            try {
                full.take();
                throw new AssertionError("take returned");
            } catch (InterruptedException expected) {
                System.out.println("interrupted | " + Thread.currentThread().isInterrupted());
            }
        });
        interrupted.setDaemon(true);
        interrupted.start();
        parked(interrupted);
        interrupted.interrupt();
        join(interrupted);
    }
}
