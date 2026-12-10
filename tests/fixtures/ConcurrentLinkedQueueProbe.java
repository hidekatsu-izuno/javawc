import java.util.Arrays;
import java.util.Iterator;
import java.util.Queue;
import java.util.concurrent.ConcurrentLinkedQueue;

public class ConcurrentLinkedQueueProbe {
    private static void failure(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + "=ok");
        } catch (RuntimeException e) {
            System.out.println(label + "=" + e.getClass().getName());
        }
    }

    public static void main(String[] args) {
        ConcurrentLinkedQueue<String> queue = new ConcurrentLinkedQueue<>(Arrays.asList("a", "b", "c"));
        Queue<String> api = queue;
        System.out.println("initial=" + api.size() + "/" + api.peek() + "/" + api.element() + "/" + queue);
        Iterator<String> live = api.iterator();
        System.out.println("mutate=" + api.poll() + "/" + api.remove("b") + "/" + api.offer("d"));
        System.out.println("prefetch=" + live.hasNext() + "/" + live.next() + "/" + live.next());
        live.remove();
        System.out.println("after-remove=" + queue + "/" + live.next() + "/" + live.hasNext());
        api.offer("e");
        System.out.println("exhausted=" + live.hasNext() + "/" + queue);
        failure("next-end", () -> live.next());
        live.remove();
        failure("remove-twice", () -> live.remove());
        System.out.println("iterator-id=" + queue);

        api.clear();
        api.offer("last");
        Iterator<String> last = api.iterator();
        System.out.println("replace-tail=" + api.remove() + "/" + api.isEmpty() + "/" + api.add("future")
                + "/" + last.next() + "/" + last.next());
        System.out.println("tail=" + api.remove() + "/" + api.poll() + "/" + api.peek());
        failure("missing-element", () -> api.element());
        failure("missing-remove", () -> api.remove());
        failure("null-offer", () -> api.offer(null));
        failure("null-addAll", () -> api.addAll(null));
        failure("self-addAll", () -> api.addAll(api));
        failure("null-source", () -> new ConcurrentLinkedQueue<Object>(null));
        failure("null-in-constructor", () -> new ConcurrentLinkedQueue<>(Arrays.asList("first", null)));
        failure("partial-bulk", () -> api.addAll(Arrays.asList("discard", null, "more")));
        System.out.println("nulls=" + api.size() + "/" + api.contains(null) + "/" + api.remove(null));

        api.addAll(Arrays.asList("e1", "e2", "e3", "e4"));
        String[] output = {"x", "x", "x", "x", "x", "x"};
        System.out.println("array=" + (api.toArray(output) == output) + "/" + Arrays.toString(output));
        System.out.println("bulk=" + api.containsAll(Arrays.asList("e1", "e3")) + "/"
                + api.removeIf(name -> name.endsWith("2")) + "/"
                + api.removeAll(Arrays.asList("e1", "none")) + "/"
                + api.retainAll(Arrays.asList("e4")) + "/" + queue);
        Iterator<String> mutation = api.iterator();
        failure("remove-before-next", () -> mutation.remove());
        api.offer("f");
        api.offer("g");
        StringBuilder traversal = new StringBuilder();
        mutation.forEachRemaining(item -> {
            traversal.append(item).append('/');
            if (item.equals("e4")) api.remove("f");
        });
        System.out.println("each=" + traversal + "/" + queue);
        api.clear();
        System.out.println("empty=" + api.isEmpty() + "/" + api.size() + "/" + queue);

        String equal1 = new String("same");
        String equal2 = new String("same");
        api.offer(equal1);
        api.offer(equal2);
        Iterator<String> identity = api.iterator();
        identity.next();
        identity.next();
        identity.remove();
        System.out.println("same-value=" + (api.peek() == equal1) + "/" + api.size());

        api.clear();
        Thread producer = new Thread(() -> {
            api.offer("worker");
            api.offer("later");
        });
        api.offer("before");
        producer.start();
        try {
            producer.join();
        } catch (InterruptedException e) {
            throw new AssertionError(e);
        }
        System.out.println("worker=" + api.poll() + "/" + api.poll() + "/" + api.poll() + "/" + api.isEmpty());
    }
}
