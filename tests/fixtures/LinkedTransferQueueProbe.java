import java.util.ArrayList;
import java.util.Arrays;
import java.util.concurrent.LinkedTransferQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TransferQueue;

public final class LinkedTransferQueueProbe {
    public static void main(String[] args) throws Exception {
        TransferQueue<String> queue = new LinkedTransferQueue<>(Arrays.asList("x", "y", "x"));
        System.out.println(queue.remainingCapacity() + ":" + queue.size() + ":" + queue.peek());
        System.out.println(queue.tryTransfer("other") + ":" + queue.tryTransfer("other", 0, TimeUnit.SECONDS));
        System.out.println(queue.remove("x") + ":" + queue.poll());
        queue.put("z");
        queue.offer("w", 0, TimeUnit.SECONDS);
        for (String s : queue) System.out.println("item " + s);
        ArrayList<String> copy = new ArrayList<>();
        System.out.println(queue.drainTo(copy, 2) + ":" + copy + ":" + queue.take());
        System.out.println(queue.poll(0, TimeUnit.SECONDS) + ":" + queue.getWaitingConsumerCount());
        try {
            queue.offer(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }
        System.out.println("timeout " + queue.tryTransfer("expired", 1, TimeUnit.MILLISECONDS)
                + ":" + queue.size());
        Thread.currentThread().interrupt();
        try {
            queue.transfer("cancelled");
            throw new AssertionError("transfer should be interrupted");
        } catch (InterruptedException expected) {
            System.out.println("interrupted " + Thread.interrupted() + ":" + queue.size());
        }
        Thread producer = new Thread(() -> {
            try {
                queue.transfer("delivery");
            } catch (InterruptedException ex) {
                throw new AssertionError(ex);
            }
        });
        producer.setDaemon(true);
        producer.start();
        for (int i = 0; queue.size() == 0; i++) {
            if (i == 100000 || !producer.isAlive()) throw new AssertionError("no transfer");
            Thread.yield();
        }
        System.out.println(queue.peek() + ":" + producer.isAlive() + ":" + queue.take());
        producer.join();
        Thread consumer = new Thread(() -> {
            try {
                System.out.println("received " + queue.take());
            } catch (InterruptedException ex) {
                throw new AssertionError(ex);
            }
        });
        consumer.setDaemon(true);
        consumer.start();
        for (int i = 0; !queue.hasWaitingConsumer(); i++) {
            if (i == 100000 || !consumer.isAlive()) throw new AssertionError("no waiter");
            Thread.yield();
        }
        if (!queue.tryTransfer("direct")) throw new AssertionError();
        consumer.join();
        System.out.println(queue.size() + ":" + queue.hasWaitingConsumer());
    }
}
