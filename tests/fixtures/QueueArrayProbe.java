import java.util.*;

public class QueueArrayProbe {
    public static void main(String[] args) {
        Deque<String> base = new ArrayDeque<>();
        Queue<String> lifo = Collections.asLifoQueue(base);
        Queue<String> checked = Collections.checkedQueue(lifo, String.class);
        checked.addAll(List.of("a", "b", "c"));
        for (Queue<String> view : List.of(lifo, checked)) {
            String[] values = view.toArray(n -> {
                System.out.println("requested " + n);
                return new String[n];
            });
            System.out.println(Arrays.toString(values));
            view.spliterator().tryAdvance(System.out::println);
            base.removeLast();
        }
    }
}
