import java.lang.foreign.Arena;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.util.Arrays;
import java.util.Spliterator;
import java.util.stream.Stream;
import static java.lang.foreign.ValueLayout.*;

public class ForeignElementsProbe {
    private static void attempt(String label, Runnable task) {
        try {
            task.run();
            System.out.println(label + " ok");
        } catch (RuntimeException ex) {
            System.out.println(label + " " + ex.getClass().getName());
        }
    }

    private static void state(String label, Spliterator<MemorySegment> parts) {
        System.out.println(label + " " + parts.estimateSize() + " " + parts.getExactSizeIfKnown());
    }

    private static void element(MemorySegment part) {
        System.out.println(part.address() + " " + part.byteSize() + " " + part.get(JAVA_BYTE, 0));
    }

    private static void split() {
        byte[] source = new byte[16];
        for (int i = 0; i < source.length; i++) source[i] = (byte) i;
        MemorySegment region = MemorySegment.ofArray(source).asSlice(1, 14);
        Spliterator<MemorySegment> tail = region.spliterator(JAVA_SHORT_UNALIGNED);
        state("initial", tail);
        System.out.println(tail.characteristics() + " "
                + tail.hasCharacteristics(Spliterator.ORDERED | Spliterator.SIZED | Spliterator.SUBSIZED)
                + " " + tail.hasCharacteristics(Spliterator.NONNULL | Spliterator.IMMUTABLE)
                + " " + tail.hasCharacteristics(Spliterator.SORTED));
        attempt("comparator", tail::getComparator);
        Spliterator<MemorySegment> head = tail.trySplit();
        state("head", head);
        state("tail", tail);
        Spliterator<MemorySegment> one = head.trySplit();
        state("one", one);
        state("head remainder", head);
        System.out.println(one.trySplit() == null);
        source[1] = 41;
        source[5] = 45;
        source[13] = 53;
        System.out.println(one.tryAdvance(ForeignElementsProbe::element));
        System.out.println(one.tryAdvance(ForeignElementsProbe::element));
        state("one exhausted", one);
        attempt("null exhausted advance", () -> one.tryAdvance(null));
        attempt("null exhausted remaining", () -> one.forEachRemaining(null));
        head.forEachRemaining(ForeignElementsProbe::element);
        tail.tryAdvance(part -> {
            element(part);
            part.set(JAVA_BYTE, 1, (byte) 88);
            System.out.println(part.scope() == region.scope());
        });
        state("partial", tail);
        System.out.println((tail.trySplit() == null) + " " + source[8]);
        tail.forEachRemaining(ForeignElementsProbe::element);
        state("exhausted", tail);
        System.out.println(tail.tryAdvance(ForeignElementsProbe::element) + " " + (tail.trySplit() == null));
    }

    private static void failures() {
        MemorySegment region = MemorySegment.ofArray(new byte[] {1, 2, 3, 4, 5});
        Spliterator<MemorySegment> parts = region.spliterator(JAVA_BYTE);
        attempt("null advance", () -> parts.tryAdvance(null));
        attempt("null remaining", () -> parts.forEachRemaining(null));
        attempt("advance", () -> parts.tryAdvance(part -> {
            element(part);
            throw new IllegalArgumentException();
        }));
        state("after advance failure", parts);
        System.out.println(parts.trySplit() == null);
        parts.tryAdvance(ForeignElementsProbe::element);
        attempt("remaining", () -> parts.forEachRemaining(part -> {
            element(part);
            throw new IllegalStateException();
        }));
        state("after remaining failure", parts);
        System.out.println(parts.tryAdvance(ForeignElementsProbe::element));
        parts.forEachRemaining(ForeignElementsProbe::element);
    }

    private static void streams() {
        byte[] bytes = {0, 1, 2, 3, 4, 5};
        MemorySegment segment = MemorySegment.ofArray(bytes);
        Spliterator<MemorySegment> suffix = segment.elements(JAVA_BYTE).spliterator();
        Spliterator<MemorySegment> prefix = suffix.trySplit();
        state("stream head", prefix);
        state("stream tail", suffix);
        System.out.println("stream flags " + suffix.characteristics());
        prefix.tryAdvance(ForeignElementsProbe::element);
        suffix.tryAdvance(ForeignElementsProbe::element);
        Stream<MemorySegment> stream = segment.elements(JAVA_BYTE);
        System.out.println("parallel " + stream.isParallel());
        bytes[2] = 52;
        System.out.println(stream.filter(part -> part.get(JAVA_BYTE, 0) > 2)
                .mapToInt(part -> part.get(JAVA_BYTE, 0)).sum());
        attempt("stream reused", stream::count);
        System.out.println(segment.elements(MemoryLayout.sequenceLayout(3, JAVA_BYTE)).count());
        segment.elements(MemoryLayout.paddingLayout(2)).forEach(part -> part.set(JAVA_BYTE, 0, (byte) 42));
        System.out.println(Arrays.toString(bytes));
        MemorySegment empty = segment.asSlice(6, 0);
        Spliterator<MemorySegment> none = empty.spliterator(JAVA_BYTE);
        state("empty", none);
        System.out.println((none.trySplit() == null) + " " + none.tryAdvance(ForeignElementsProbe::element)
                + " " + empty.elements(JAVA_BYTE).count());
    }

    private static void nativeViews() {
        Arena arena = Arena.ofConfined();
        MemorySegment data = arena.allocate(32, 8);
        MemorySegment view = data.asSlice(8, 16).asReadOnly();
        Spliterator<MemorySegment> parts = view.spliterator(JAVA_INT);
        data.set(JAVA_INT, 8, 123);
        parts.tryAdvance(part -> System.out.println((part.address() - data.address()) + " "
                + part.byteSize() + " " + part.isNative() + " " + part.isReadOnly() + " "
                + (part.scope() == arena.scope()) + " " + part.get(JAVA_INT, 0)));
        attempt("unaligned address", () -> data.asSlice(1, 16).spliterator(JAVA_INT));
        arena.close();
        // Traversing metadata alone does not read the underlying memory.
        parts.forEachRemaining(part -> System.out.println(part.byteSize() + " " + part.scope().isAlive()));
        System.out.println(view.elements(JAVA_LONG).count());
    }

    private static void invalid() {
        MemorySegment bytes = MemorySegment.ofArray(new byte[8]);
        attempt("null layout", () -> bytes.spliterator(null));
        attempt("null elements", () -> bytes.elements(null));
        attempt("zero", () -> bytes.spliterator(MemoryLayout.sequenceLayout(0, JAVA_INT)));
        attempt("zero group", () -> bytes.elements(MemoryLayout.structLayout()));
        attempt("stride", () -> bytes.spliterator(JAVA_BYTE.withByteAlignment(2)));
        attempt("heap alignment", () -> bytes.spliterator(JAVA_INT));
        attempt("heap elements", () -> bytes.elements(JAVA_SHORT));
        attempt("remainder", () -> bytes.spliterator(MemoryLayout.paddingLayout(3)));
        attempt("elements remainder", () -> bytes.asSlice(1).elements(JAVA_INT_UNALIGNED));
    }

    public static void main(String[] args) {
        split();
        failures();
        streams();
        nativeViews();
        invalid();
    }
}
