import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;
import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;

public class ReferenceStreamConcatProbe {
    static final class Sized implements Spliterator<String> {
        final long size;
        final Runnable metadata;

        Sized(long size, Runnable metadata) {
            this.size = size;
            this.metadata = metadata;
        }

        @Override public boolean tryAdvance(Consumer<? super String> consumer) {
            throw new AssertionError("metadata must not pull elements");
        }

        @Override public Spliterator<String> trySplit() { return null; }
        @Override public long estimateSize() { metadata.run(); return size; }
        @Override public int characteristics() { return ORDERED | SORTED | DISTINCT | SIZED | SUBSIZED; }
        @Override public Comparator<? super String> getComparator() { return null; }
    }

    private static void print(String label, Object result) {
        System.out.println(label + "=" + result);
    }

    private static void error(String label, Runnable action) {
        try {
            action.run();
            print(label, "returned");
        } catch (RuntimeException failure) {
            print(label, failure.getClass().getSimpleName() + "/" + failure.getMessage());
        }
    }

    public static void main(String[] arguments) {
        List<String> callbacks = new ArrayList<>();
        Stream<String> first = Stream.of("left", null).peek(value -> callbacks.add("peek-" + value));
        Stream<String> second = Stream.generate(() -> {
            callbacks.add("right-pull");
            return "right";
        });
        Stream<String> lazy = Stream.concat(first, second);
        print("lazy", callbacks);
        error("firstClaimed", first::iterator);
        error("secondClaimed", second::count);
        print("limit", Arrays.asList(lazy.limit(3).toArray()));
        print("pullOrder", callbacks);
        error("resultClaimed", lazy::count);
        print("rightUntouched", Stream.concat(Stream.of("head"),
                Stream.generate(() -> { throw new IllegalStateException("unexpected"); })).findFirst().get());

        List<String> counted = new ArrayList<>();
        long count = Stream.concat(Stream.of("a", "b"), Stream.of("c")).peek(counted::add).count();
        print("count", count + "/" + counted);
        Stream<String> parallel = Stream.concat(Stream.of("a", "b"), Stream.of("c").parallel());
        print("parallel", parallel.isParallel() + "/" + parallel.collect(Collectors.joining()));

        List<String> measured = new ArrayList<>();
        Sized big = new Sized(Long.MAX_VALUE, () -> measured.add("first"));
        Sized small = new Sized(2, () -> measured.add("second"));
        Stream<String> oversized = Stream.concat(StreamSupport.stream(big, false), StreamSupport.stream(small, false));
        print("metadataOrder", measured);
        Spliterator<String> combined = oversized.spliterator();
        print("overflow", combined.estimateSize() + "/" + combined.characteristics() + "/" + combined.getExactSizeIfKnown());
        error("comparatorBeforeSplit", combined::getComparator);
        print("prefixIdentity", combined.trySplit() == big);
        print("rightMetadata", combined.estimateSize() + "/" + combined.characteristics() + "/" + (combined.getComparator() == null));

        Spliterator<String> halves = Stream.concat(Stream.of("a", "b", "c", "d")
                .parallel().map(String::toUpperCase), Stream.of("last")).spliterator();
        Spliterator<String> mapped = halves.trySplit();
        Spliterator<String> mappedPrefix = mapped.trySplit();
        List<String> partitioned = new ArrayList<>();
        mappedPrefix.forEachRemaining(partitioned::add);
        mapped.forEachRemaining(partitioned::add);
        halves.forEachRemaining(partitioned::add);
        print("partitions", partitioned);
        Spliterator<String> unordered = Stream.concat(Stream.of("a", "b").unordered(), Stream.of("c")).spliterator();
        print("unordered", unordered.hasCharacteristics(Spliterator.ORDERED) + "/" + unordered.hasCharacteristics(Spliterator.SIZED));

        Stream<String> surviving = Stream.of("survives");
        error("nullRight", () -> Stream.concat(surviving, null));
        print("afterNull", surviving.findFirst().get());
        Stream<String> reused = Stream.of("once");
        error("sameInput", () -> Stream.concat(reused, reused));
        error("sameInputClaimed", reused::count);
        Sized broken = new Sized(1, () -> { throw new IllegalStateException("measure"); });
        Stream<String> brokenFirst = StreamSupport.stream(broken, false);
        Stream<String> claimedSecond = Stream.of("valid");
        error("estimateFailure", () -> Stream.concat(brokenFirst, claimedSecond));
        error("claimedAfterFailure", claimedSecond::iterator);

        List<String> resumed = new ArrayList<>();
        Spliterator<String> failedAction = Stream.concat(Stream.of("first", "second"), Stream.of("third")).spliterator();
        error("traversalFailure", () -> failedAction.tryAdvance(value -> { throw new IllegalStateException(value); }));
        failedAction.forEachRemaining(resumed::add);
        print("resume", resumed);

        List<String> closed = new ArrayList<>();
        Stream<String> closeBoth = Stream.concat(
                Stream.of("a").onClose(() -> { closed.add("left"); throw new IllegalStateException("L"); }),
                Stream.of("b").onClose(() -> { closed.add("right"); throw new IllegalArgumentException("R"); }))
                .onClose(() -> { closed.add("result"); throw new IllegalArgumentException("C"); });
        print("closeNotTerminal", closeBoth.findFirst().get() + "/" + closed);
        try {
            closeBoth.close();
        } catch (RuntimeException failure) {
            Throwable[] suppressed = failure.getSuppressed();
            print("suppression", failure.getMessage() + "/" + suppressed[0].getMessage() + "/" + suppressed[1].getMessage());
        }
        closeBoth.close();
        print("closeOrder", closed);

        RuntimeException shared = new IllegalStateException("same");
        try {
            Stream.concat(Stream.empty().onClose(() -> { throw shared; }),
                    Stream.empty().onClose(() -> { throw shared; })).close();
        } catch (RuntimeException failure) {
            print("noSelfSuppression", (failure == shared) + "/" + failure.getSuppressed().length);
        }
    }
}
