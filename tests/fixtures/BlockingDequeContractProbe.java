import java.util.Arrays;
import java.util.Collections;
import java.util.Iterator;
import java.util.concurrent.BlockingDeque;
import java.util.concurrent.LinkedBlockingDeque;
import java.util.concurrent.TimeUnit;

public class BlockingDequeContractProbe {
    public static void main(String[] args) throws Exception {
        BlockingDeque<String> q = new LinkedBlockingDeque<>(12);
        q.addFirst("a");
        q.addLast("b");
        q.put("c");
        q.push("top");
        System.out.println(q.add("d") + ":" + q.offer("e") + ":" + q.offerFirst("b")
                + ":" + q.offerLast("c") + ":" + q.offer("f", 0, TimeUnit.SECONDS));
        System.out.println(q.size() + ":" + q.peek() + ":" + q.element() + ":" + q.contains("e"));
        System.out.println(q.removeFirstOccurrence("b") + ":" + q.removeLastOccurrence("c")
                + ":" + q.remove("e"));
        Iterator<String> it = q.iterator();
        while (it.hasNext()) System.out.print(it.next() + " ");
        System.out.println();
        System.out.println(q.take() + ":" + q.poll() + ":" + q.poll(0, TimeUnit.SECONDS)
                + ":" + q.remove() + ":" + q.size());

        LinkedBlockingDeque<String> deque = new LinkedBlockingDeque<>(4);
        System.out.println(deque.addAll(Collections.emptyList()) + ":" + deque.addAll(Arrays.asList("a","b")));
        try {
            deque.addAll(Arrays.asList("c", null));
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null " + deque.size());
        }
        try {
            deque.addAll(deque);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("self " + deque.size());
        }
        deque.addAll(Collections.singletonList("c"));
        try {
            deque.addAll(Arrays.asList("d","e"));
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println("full " + deque.remainingCapacity());
        }
        while (deque.size() != 0) System.out.println(deque.pollLast());
    }
}
