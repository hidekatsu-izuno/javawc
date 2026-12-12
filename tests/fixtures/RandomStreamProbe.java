import java.util.Random;
import java.util.Spliterator;
import java.util.stream.IntStream;

public class RandomStreamProbe {
    public static void main(String[] args) {
        Random r = new Random(122);
        IntStream pending = r.ints(8, -3, 5);
        System.out.println(r.nextInt());
        for (int i : pending.skip(2).limit(3).toArray()) System.out.println(i);
        for (int i : r.ints(-19, 44).limit(3).toArray()) System.out.println(i);
        System.out.println(r.ints(3, Integer.MIN_VALUE, 0).sum());
        System.out.println(r.ints(3, Integer.MIN_VALUE, 1111).sum());
        System.out.println(r.ints(4).sum());
        System.out.println(r.ints().limit(2).sum());
        System.out.println(r.longs(4).sum());
        System.out.println(r.longs().limit(3).sum());
        System.out.println(r.longs(-8, 8).limit(4).sum());
        System.out.println(r.longs(5, Long.MIN_VALUE, 101).sum());
        for (double d : r.doubles(3, -3, 15).toArray())
            System.out.println(Double.doubleToLongBits(d));
        System.out.println(Double.doubleToLongBits(r.doubles().limit(1).sum()));
        System.out.println(Double.doubleToLongBits(r.doubles(-4, 5).limit(1).sum()));
        System.out.println(r.doubles(0).count());
        System.out.println(r.ints(7).count());
        System.out.println(r.nextLong());
        try { r.ints(-1, 2, 1); } catch (IllegalArgumentException e) { System.out.println(e); }
        try { r.longs(0, 2, 2); } catch (IllegalArgumentException e) { System.out.println(e); }
        try { r.doubles(2, 0, -1); } catch (IllegalArgumentException e) { System.out.println(e); }
        try { System.out.println(Double.doubleToLongBits(
                r.doubles(1, -Double.MAX_VALUE, Double.MAX_VALUE).toArray()[0])); }
        catch (IllegalArgumentException e) { System.out.println(e); }
        System.out.println(r.nextInt());

        Spliterator.OfLong tail = r.longs(7, 1, 100).spliterator();
        Spliterator.OfLong prefix = tail.trySplit();
        System.out.println(tail.characteristics());
        System.out.println(prefix.estimateSize());
        System.out.println(tail.estimateSize());
        tail.tryAdvance((long n) -> System.out.println(n));
        prefix.forEachRemaining((long n) -> System.out.println(n));
        System.out.println(tail.estimateSize());
        System.out.println(prefix.estimateSize());
        System.out.println(r.nextLong());
    }
}
