import java.util.*;
import java.util.concurrent.*;
public class BlockingQueueProbe {
    static class Fails extends ArrayList<Integer> {
        public boolean add(Integer value) {
            if (value == 11) throw new IllegalStateException("stop");
            return super.add(value);
        }
    }
    public static void main(String[] args) throws Exception {
        final BlockingQueue<Integer> queue = new LinkedBlockingQueue<>(2);
        System.out.println(queue.peek()+":"+queue.poll()+":"+queue.size()+":"+queue.remainingCapacity());
        System.out.println(queue.offer(1)+":"+queue.add(2)+":"+queue.offer(3)+":"+queue.remainingCapacity());
        try { queue.add(3); } catch (IllegalStateException e) {System.out.println(e.getMessage());}
        try { queue.offer(null); } catch (NullPointerException e) {System.out.println("null input");}
        System.out.println(queue.offer(3, 0, TimeUnit.NANOSECONDS)+":"+queue.contains(2));
        Thread producer = new Thread(() -> {
            try { queue.put(3); } catch (InterruptedException unexpected) { throw new AssertionError(unexpected); }
        });
        producer.start();
        System.out.println(queue.take()+":"+queue.take()+":"+queue.take());
        producer.join();
        System.out.println(queue.poll(0, TimeUnit.NANOSECONDS)+":"+queue.remainingCapacity());
        Thread delayed = new Thread(() -> {
            try { Thread.sleep(30); queue.put(8); } catch (InterruptedException unexpected) { throw new AssertionError(unexpected); }
        });
        delayed.start();
        System.out.println(queue.poll(5, TimeUnit.SECONDS));
        delayed.join();
        queue.put(4);
        Thread.currentThread().interrupt();
        try { queue.take(); } catch (InterruptedException e) {
            System.out.println(queue.peek()+":"+Thread.currentThread().isInterrupted());
        }
        System.out.println(queue.remove(99)+":"+queue.remove(4)+":"+queue.remainingCapacity());
        BlockingQueue<Integer> drained = new LinkedBlockingQueue<>(Arrays.asList(10,11,12,13));
        Fails partial = new Fails();
        try { drained.drainTo(partial); } catch (IllegalStateException e) {
            System.out.println(e.getMessage()+":"+partial+":"+drained.peek()+":"+drained.size());
        }
        List<Integer> rest = new ArrayList<>();
        System.out.println(drained.drainTo(rest, 2)+":"+rest+":"+drained.peek());
        System.out.println(drained.drainTo(rest, -1)+":"+drained.size());
        try { drained.drainTo(drained); } catch (IllegalArgumentException e) { System.out.println("self"); }
        System.out.println(drained.iterator().next());
        drained.clear();
        System.out.println(drained.isEmpty());
        try { new LinkedBlockingQueue<Integer>(0); } catch (IllegalArgumentException e) { System.out.println("zero"); }
    }
}
