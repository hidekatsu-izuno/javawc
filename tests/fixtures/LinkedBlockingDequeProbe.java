import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;
import java.util.concurrent.BlockingDeque;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.LinkedBlockingDeque;
import java.util.concurrent.TimeUnit;

public class LinkedBlockingDequeProbe {
    interface Operation {
        void run() throws Exception;
    }

    static void failure(String label, Operation operation) throws Exception {
        try {
            operation.run();
            throw new AssertionError(label);
        } catch (Exception expected) {
            System.out.println(label + "=" + expected.getClass().getSimpleName());
        }
    }

    static void interrupt(String label, Operation operation) {
        Thread.currentThread().interrupt();
        String state = "returned";
        try {
            operation.run();
        } catch (InterruptedException expected) {
            state = "threw";
        } catch (Exception unexpected) {
            throw new AssertionError(unexpected);
        }
        System.out.println(label + "=" + state + "," + Thread.interrupted());
    }

    public static void main(String[] args) throws Exception {
        BlockingDeque<String> deque = new LinkedBlockingDeque<>(3);
        System.out.println("capacity=" + deque.remainingCapacity() + "," + deque.isEmpty());
        failure("capacity-zero", () -> new LinkedBlockingDeque<>(0));
        failure("null", () -> deque.putFirst(null));
        System.out.println("null-lookup=" + deque.contains(null) + "," + deque.removeLastOccurrence(null));
        deque.addLast("b");
        deque.push("a");
        deque.offerLast("c", 0, TimeUnit.NANOSECONDS);
        System.out.println("ends=" + deque.peekFirst() + "," + deque.peekLast() + ","
                + deque.element() + "," + deque.remainingCapacity());
        failure("full", () -> deque.addFirst("full"));
        System.out.println("offer-full=" + deque.offerLast("maybe", 2, TimeUnit.MILLISECONDS));
        System.out.println("remove-ends=" + deque.pop() + "," + deque.pollLast() + "," + deque.remove());
        failure("empty-get", deque::getLast);
        System.out.println("empty-timed=" + deque.pollFirst(2, TimeUnit.MILLISECONDS));

        LinkedBlockingDeque<String> duplicates = new LinkedBlockingDeque<>(Arrays.asList("dup", "middle", "dup"));
        Iterator<String> reverse = duplicates.descendingIterator();
        System.out.println("reverse-first=" + reverse.next());
        reverse.remove();
        System.out.println("removed-node=" + duplicates.peekFirst() + "," + duplicates.peekLast() + "," + duplicates.size());
        failure("double-remove", reverse::remove);
        Iterator<String> weak = duplicates.iterator();
        duplicates.pollFirst();
        System.out.println("weak=" + weak.next() + "," + weak.next() + "," + weak.hasNext());
        Iterator<String> cached = duplicates.iterator();
        duplicates.clear();
        System.out.println("cleared-iterator=" + cached.next() + "," + cached.hasNext());
        duplicates.addAll(Arrays.asList("a", "x", "b", "x", "c"));
        duplicates.removeLastOccurrence("x");
        duplicates.removeFirstOccurrence("x");
        System.out.println("occurrences=" + Arrays.toString(duplicates.toArray(new String[0])));

        ArrayList<String> destination = new ArrayList<>();
        System.out.println("drain=" + duplicates.drainTo(destination, 2) + "," + destination + "," + duplicates);
        failure("self-drain", () -> duplicates.drainTo(duplicates));
        duplicates.add("stop");
        duplicates.add("after");
        List<String> partial = new ArrayList<String>() {
            @Override
            public boolean add(String value) {
                if ("stop".equals(value)) throw new IllegalArgumentException("stop");
                return super.add(value);
            }
        };
        failure("partial-drain", () -> duplicates.drainTo(partial));
        System.out.println("remaining=" + partial + "," + duplicates);

        LinkedBlockingDeque<String> waiting = new LinkedBlockingDeque<>(1);
        interrupt("pre-put", () -> waiting.putFirst("start"));
        interrupt("pre-take", waiting::takeLast);
        interrupt("pre-offer", () -> waiting.offerFirst("not added", 1, TimeUnit.SECONDS));
        waiting.put("initial");
        interrupt("pre-poll", () -> waiting.pollLast(1, TimeUnit.SECONDS));
        interrupt("pre-full", () -> waiting.putFirst("not added"));
        CountDownLatch started = new CountDownLatch(1);
        Thread worker = new Thread(() -> {
            started.countDown();
            try { waiting.putFirst("next"); }
            catch (InterruptedException unexpected) { throw new AssertionError(unexpected); }
        });
        worker.start();
        started.await();
        System.out.println("unblock=" + waiting.takeLast());
        worker.join();
        System.out.println("resumed=" + waiting.takeFirst() + "," + waiting.isEmpty());
        System.out.println("throws=" + Arrays.toString(LinkedBlockingDeque.class.getMethod("takeLast").getExceptionTypes()));
    }
}
