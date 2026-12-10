import java.util.AbstractCollection;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;
import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;

public final class CollectionStreamSpliteratorProbe {
    private static final class Source extends AbstractCollection<String> {
        int splits;
        int iterators;
        int advances;

        @Override public int size() { return 3; }

        @Override public Iterator<String> iterator() {
            iterators++;
            return Arrays.asList("a", "b", "c").iterator();
        }

        @Override public Spliterator<String> spliterator() {
            splits++;
            return new ProbeSplit(3, true, () -> advances++);
        }
    }

    private static final class ProbeSplit implements Spliterator<String> {
        int count;
        final boolean sized;
        final Runnable action;

        ProbeSplit(int count, boolean sized, Runnable action) {
            this.count = count;
            this.sized = sized;
            this.action = action;
        }

        @Override public boolean tryAdvance(Consumer<? super String> consumer) {
            if (count == 0) return false;
            action.run();
            consumer.accept("abc".substring(3 - count, 4 - count));
            count--;
            return true;
        }

        @Override public Spliterator<String> trySplit() { return null; }
        @Override public long estimateSize() { return sized ? count : Long.MAX_VALUE; }
        @Override public int characteristics() { return ORDERED | (sized ? SIZED : 0); }
    }

    public static void main(String[] args) {
        Source source = new Source();
        Stream<String> stream = source.stream();
        System.out.println("creation " + source.splits + " " + source.iterators + " " + source.advances);
        System.out.println("ordered " + stream.collect(Collectors.joining(" "))
                + " " + source.splits + " " + source.iterators + " " + source.advances);
        Stream<String> parallel = source.parallelStream();
        List<String> seen = new ArrayList<>();
        long exact = parallel.peek(seen::add).count();
        System.out.println("sized " + parallel.isParallel() + " " + exact + " " + seen
                + " " + source.advances);

        List<String> unknownValues = new ArrayList<>();
        long unknown = StreamSupport.stream(new ProbeSplit(3, false, () -> {}), false)
                .peek(unknownValues::add).count();
        System.out.println("unknown " + unknown + " " + unknownValues);
        List<String> backing = new ArrayList<>(Arrays.asList("a", "b"));
        Stream<String> viewStream = backing.subList(0, 1).stream();
        backing.set(0, "replaced");
        System.out.println("view " + viewStream.findFirst().get());
        Stream<String> late = backing.stream();
        backing.add("c");
        System.out.println("late " + late.count());
    }
}
