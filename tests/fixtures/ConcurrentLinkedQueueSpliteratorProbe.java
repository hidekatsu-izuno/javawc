import java.util.Arrays;
import java.util.Spliterator;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.stream.Collectors;

public class ConcurrentLinkedQueueSpliteratorProbe {
    public static void main(String[] args) {
        ConcurrentLinkedQueue<String> queue = new ConcurrentLinkedQueue<>();
        Spliterator<String> late = queue.spliterator();
        System.out.println("meta=" + late.characteristics() + "/" + late.estimateSize() + "/" + late.getExactSizeIfKnown());
        queue.offer("after");
        System.out.println("late=" + consume(late) + "/" + late.tryAdvance(System.out::println));

        Spliterator<String> empty = new ConcurrentLinkedQueue<String>().spliterator();
        ConcurrentLinkedQueue<String> refill = new ConcurrentLinkedQueue<>();
        Spliterator<String> thenEmpty = refill.spliterator();
        System.out.println("empty=" + (empty.trySplit() == null) + "/" + thenEmpty.tryAdvance(System.out::println));
        refill.offer("refill");
        System.out.println("refill=" + consume(thenEmpty));
        try {
            empty.tryAdvance(null);
        } catch (NullPointerException expected) {
            System.out.println("null-consumer");
        }

        queue.clear();
        queue.addAll(Arrays.asList("a", "b", "c"));
        Spliterator<String> remaining = queue.spliterator();
        Spliterator<String> first = remaining.trySplit();
        Spliterator<String> second = remaining.trySplit();
        System.out.println("batches=" + first.estimateSize() + "/" + second.estimateSize()
                + "/" + first.characteristics());
        System.out.println("split=" + consume(first) + "/" + consume(second) + "/" + consume(remaining));

        Spliterator<String> live = queue.spliterator();
        StringBuilder actual = new StringBuilder();
        live.tryAdvance(value -> {
            actual.append(value);
            queue.remove("b");
            queue.offer("d");
        });
        System.out.println("live=" + actual + "/" + consume(live));
        System.out.println("stream=" + queue.stream().collect(Collectors.joining(",")));
    }

    private static String consume(Spliterator<String> spliterator) {
        StringBuilder text = new StringBuilder();
        spliterator.forEachRemaining(text::append);
        return text.toString();
    }
}
