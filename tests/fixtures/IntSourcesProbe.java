import java.nio.CharBuffer;
import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.BitSet;
import java.util.Spliterator;
import java.util.stream.IntStream;
import java.util.stream.StreamSupport;

public class IntSourcesProbe {
    static void split(IntStream stream) {
        Spliterator.OfInt tail = stream.spliterator();
        System.out.println(tail.characteristics() + "/" + tail.estimateSize());
        Spliterator.OfInt prefix = tail.trySplit();
        if (prefix != null) {
            System.out.println(prefix.characteristics() + "/" + prefix.getExactSizeIfKnown());
            prefix.forEachRemaining((int n) -> System.out.println("left " + n));
        }
        System.out.println(tail.characteristics() + "/" + tail.getExactSizeIfKnown());
        tail.forEachRemaining((int n) -> System.out.println("right " + n));
    }

    static void deferredDoubles() {
        int[] calls = {0};
        Spliterator.OfDouble cursor = StreamSupport.doubleStream(() -> {
            calls[0]++;
            return Arrays.spliterator(new double[]{-1.0, 0.5, 0.0, 3.5});
        }, Spliterator.ORDERED | Spliterator.SIZED | Spliterator.SUBSIZED, false).spliterator();
        System.out.println(calls[0]);
        System.out.println(cursor.characteristics() + "/" + cursor.getExactSizeIfKnown());
        cursor.trySplit().forEachRemaining((double n) -> System.out.println(n));
        System.out.println(cursor.tryAdvance((double n) -> System.out.println(n)));
        System.out.println(cursor.estimateSize());
        cursor.forEachRemaining((double n) -> System.out.println(n));
        System.out.println(calls[0]);
    }

    public static void main(String[] args) {
        deferredDoubles();
        BitSet bits = new BitSet();
        split(bits.stream());
        bits.set(2);
        bits.set(63, 66);
        bits.set(512);
        IntStream pending = bits.stream();
        bits.clear(2);
        bits.set(0);
        bits.set(777);
        System.out.println(Arrays.toString(pending.toArray()));
        System.out.println(bits.stream().count());
        System.out.println(bits.stream().spliterator().getComparator() == null);
        split(bits.stream());
        System.out.println(bits.stream().filter(i -> i > 63).sum());
        CharBuffer chars = CharBuffer.wrap("ab\ud83d\ude00cd");
        IntStream units = chars.chars();
        chars.position(1);
        chars.limit(5);
        System.out.println(Arrays.toString(units.toArray()));
        split(chars.chars());
        System.out.println(chars.position() + "/" + chars.limit());
        CharBuffer view = ByteBuffer.allocate(8).asCharBuffer();
        view.put(0, 'A').put(1, 'B').put(2, 'C').put(3, 'D');
        view.position(1);
        Spliterator.OfInt cursor = view.chars().spliterator();
        System.out.println(cursor.estimateSize());
        view.position(2);
        view.put(2, 'Z');
        cursor.forEachRemaining((int n) -> System.out.println(n));
    }
}
