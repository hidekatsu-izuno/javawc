import java.util.*;

public class SynchronizedListProbe {
    static void exercise(List<String> base) {
        List<String> list = Collections.synchronizedList(base);
        System.out.println(list.getClass().getName() + " random=" + (list instanceof RandomAccess));
        list.add("a");
        list.add(0, "b");
        list.addAll(1, Arrays.asList("c", "a"));
        System.out.println(list.get(1) + " " + list.indexOf("a") + " " + list.lastIndexOf("a"));
        System.out.println(list.set(0, "d") + " " + list.remove(1) + " " + base);
        System.out.println(list.equals(base) + " " + (list.hashCode() == base.hashCode()));
        List<String> sub = list.subList(1, 3);
        System.out.println(sub.getClass().getName() + " random=" + (sub instanceof RandomAccess));
        sub.set(0, "z");
        sub.subList(0, 1).forEach(x -> System.out.println("nested " + x + " "
                + Thread.holdsLock(list) + " " + Thread.holdsLock(sub)));
        list.replaceAll(x -> Thread.holdsLock(list) ? x + "!" : "unlocked");
        list.sort((a, b) -> {
            if (!Thread.holdsLock(list)) throw new AssertionError("sort lock");
            return a.compareTo(b);
        });
        synchronized (list) {
            ListIterator<String> it = list.listIterator(1);
            System.out.println("previous " + it.previous());
            it.set("first");
            System.out.println("next " + list.listIterator().next());
        }
        try {
            list.replaceAll(x -> { throw new IllegalArgumentException("test"); });
        } catch (IllegalArgumentException e) {
            System.out.println("released " + !Thread.holdsLock(list));
        }
        System.out.println(base);
    }

    static void contention() throws InterruptedException {
        List<String> list = Collections.synchronizedList(new ArrayList<>());
        list.add("before");
        List<String> sub = list.subList(0, 1);
        Thread worker = new Thread(() -> sub.set(0, "after"));
        synchronized (list) {
            worker.start();
            long deadline = System.nanoTime() + 5000000000L;
            while (worker.getState() != Thread.State.BLOCKED && worker.isAlive()
                    && System.nanoTime() < deadline) {
                Thread.yield();
            }
            System.out.println("blocked " + (worker.getState() == Thread.State.BLOCKED) + " " + list.get(0));
        }
        worker.join();
        System.out.println("joined " + list.get(0));
    }

    public static void main(String[] args) throws InterruptedException {
        contention();
        exercise(new ArrayList<>());
        exercise(new LinkedList<>());
        try {
            Collections.synchronizedList(null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}
