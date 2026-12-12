import java.util.*;

public class QueueViewProbe {
    static class Limited extends ArrayDeque<String> {
        public boolean offerFirst(String value) {
            if (size() >= 1) return false;
            return super.offerFirst(value);
        }
        public void addFirst(String value) {
            if (size() >= 1) throw new IllegalStateException("full");
            super.addFirst(value);
        }
    }

    static void lifo(Deque<String> base) {
        Queue<String> view = Collections.asLifoQueue(base);
        System.out.println(view.getClass().getName() + " " + view.isEmpty());
        System.out.println(view.peek() + " " + view.poll());
        try {
            view.remove();
        } catch (NoSuchElementException e) {
            System.out.println("empty");
        }
        base.addLast("bottom");
        System.out.println(view.add("one") + " " + view.offer("two"));
        view.addAll(Arrays.asList("three", "four"));
        System.out.println(base + " " + view.element() + " " + view.peek());
        System.out.println(view.remove() + " " + view.poll() + " " + view.size());
        System.out.println(Arrays.toString(view.toArray(new String[0])));
        Iterator<String> it = view.iterator();
        System.out.println(it.next());
        it.remove();
        view.forEach(x -> System.out.println("item " + x));
        System.out.println(view.contains("one") + " " + view.remove("one") + " " + base);
        try {
            view.addAll(view);
        } catch (IllegalArgumentException e) {
            System.out.println("self");
        }
        view.addAll(Arrays.asList("a", "b", "c"));
        System.out.println(view.containsAll(Arrays.asList("b", "a")) + " " + Arrays.toString(view.toArray()));
        System.out.println(view.removeAll(Collections.singleton("b")) + " " + view);
        System.out.println(view.retainAll(Arrays.asList("a", "c")) + " " + base);
        System.out.println(view.removeIf(x -> x.equals("a")) + " " + view);
        System.out.println(view.stream().count() + " " + view.parallelStream().isParallel());
        view.clear();
        System.out.println(base.size());
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    static void checked() {
        Deque<String> base = new LinkedList<>();
        Queue<String> view = Collections.checkedQueue(Collections.asLifoQueue(base), String.class);
        Queue raw = view;
        System.out.println(view.getClass().getName() + " " + view.equals(view));
        view.offer("first");
        try {
            raw.offer(1);
        } catch (ClassCastException e) {
            System.out.println(e.getMessage());
        }
        try {
            raw.add(2);
        } catch (ClassCastException e) {
            System.out.println(e.getMessage());
        }
        try {
            raw.addAll(Arrays.asList("partial", 3));
        } catch (ClassCastException e) {
            System.out.println("unchanged " + base);
        }
        view.addAll(Arrays.asList("second", "third"));
        view.offer(null);
        System.out.println(view.element() + " " + view.remove());
        System.out.println(view.peek() + " " + view.poll() + " " + base);
        Queue<String> fifo = Collections.checkedQueue(base, String.class);
        System.out.println(fifo.equals(base) + " " + (fifo.hashCode() == base.hashCode()));
        System.out.println(fifo.offer("end") + " " + fifo.remove() + " " + base);
    }

    public static void main(String[] args) {
        lifo(new ArrayDeque<>());
        lifo(new LinkedList<>());
        checked();
        Queue<String> limited = Collections.asLifoQueue(new Limited());
        System.out.println(limited.offer("a") + " " + limited.offer("b"));
        try {
            limited.add("c");
        } catch (IllegalStateException e) {
            System.out.println(e.getMessage());
        }
        try {
            Queue<Object> missing = Collections.asLifoQueue(null);
            System.out.println("created");
            missing.size();
        } catch (NullPointerException e) {
            System.out.println("null deque");
        }
        try {
            Collections.checkedQueue(null, String.class);
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }
        try {
            Collections.checkedQueue(new ArrayDeque<>(), null);
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }
    }
}
