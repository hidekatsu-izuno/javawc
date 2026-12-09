import java.lang.ref.Reference;
import java.lang.ref.ReferenceQueue;
import java.lang.ref.WeakReference;

public final class WeakReferenceProbe {
    private static Object kept;

    static final class Node {
        Node neighbor;
    }

    public static void main(String[] args) {
        ReferenceQueue<Object> queue = new ReferenceQueue<>();
        kept = new Object();
        WeakReference<Object> live = new WeakReference<>(kept, queue);
        WeakReference<Object> manual = new WeakReference<>(kept, queue);
        System.gc();
        System.gc();
        System.out.println((live.get() == kept) + " " + (queue.poll() == null));

        manual.clear();
        System.gc();
        System.out.println(manual.get() == null && queue.poll() == null);
        WeakReference<Object> second = new WeakReference<>(kept, queue);
        System.out.println(manual.enqueue() + " " + second.enqueue() + " " + manual.enqueue());
        System.out.println(second.get() == null && manual.isEnqueued() && second.isEnqueued());
        System.out.println((queue.poll() == second) + " " + (queue.poll() == manual) + " " + (queue.poll() == null));
        System.out.println(!manual.isEnqueued() && !manual.enqueue());
        WeakReference<Object> withNull = new WeakReference<>(null, queue);
        WeakReference<Object> noQueue = new WeakReference<>(kept);
        System.out.println(withNull.get() == null && !noQueue.enqueue());

        kept = null;
        System.out.println(await(queue, live) && live.get() == null);
        System.out.println(queue.poll() == null && !live.isEnqueued());

        ReferenceQueue<Object> otherQueue = new ReferenceQueue<>();
        WeakReference<Object> cycle = cycle(otherQueue);
        WeakReference<Object> array = array(otherQueue);
        boolean sawCycle = false;
        boolean sawArray = false;
        for (int pass = 0; pass < 100 && !(sawCycle && sawArray); pass++) {
            System.gc();
            for (Reference<?> next; (next = otherQueue.poll()) != null;) {
                sawCycle |= next == cycle;
                sawArray |= next == array;
            }
        }
        System.out.println(sawCycle + " " + sawArray + " " + (cycle.get() == null && array.get() == null));
        System.out.println(queue.poll() == null);
    }

    private static boolean await(ReferenceQueue<Object> queue, Reference<?> expected) {
        for (int pass = 0; pass < 100; pass++) {
            System.gc();
            if (queue.poll() == expected) return true;
        }
        return false;
    }

    private static WeakReference<Object> cycle(ReferenceQueue<Object> queue) {
        Node first = new Node();
        first.neighbor = new Node();
        first.neighbor.neighbor = first;
        return new WeakReference<>(first, queue);
    }

    private static WeakReference<Object> array(ReferenceQueue<Object> queue) {
        return new WeakReference<>(new int[] {1, 2}, queue);
    }
}
