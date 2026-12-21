import java.util.Iterator;
import java.util.concurrent.LinkedTransferQueue;

public final class TransferIteratorProbe {
    static void invalidRemove(Iterator<?> cursor) {
        try {
            cursor.remove();
            throw new AssertionError("remove without next");
        } catch (IllegalStateException expected) {
            System.out.println("invalid remove");
        }
    }

    public static void main(String[] args) throws Exception {
        LinkedTransferQueue<String> queue = new LinkedTransferQueue<>();
        queue.add("a");
        queue.add("b");
        queue.add("a");
        Iterator<String> cursor = queue.iterator();
        invalidRemove(cursor);
        System.out.println(cursor.next() + cursor.next() + cursor.next());
        cursor.remove();
        invalidRemove(cursor);
        System.out.println(queue.size() + ":" + queue.poll() + ":" + queue.poll());

        queue.add("dup");
        queue.add("dup");
        cursor = queue.iterator();
        System.out.println(cursor.next() + ":" + queue.take());
        cursor.remove();
        System.out.println(queue.size() + ":" + queue.poll());

        Thread producer = new Thread(() -> {
            try {
                queue.transfer("handoff");
            } catch (InterruptedException ex) {
                throw new AssertionError(ex);
            }
        });
        producer.setDaemon(true);
        producer.start();
        for (int n = 0; queue.peek() == null; n++) {
            if (n == 100000 || !producer.isAlive()) throw new AssertionError("transfer missing");
            Thread.yield();
        }
        cursor = queue.iterator();
        System.out.println(cursor.next());
        cursor.remove();
        producer.join(3000);
        System.out.println(queue.size() + ":" + producer.isAlive());
    }
}
