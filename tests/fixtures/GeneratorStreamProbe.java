import java.util.random.RandomGenerator;
import java.util.stream.IntStream;

public class GeneratorStreamProbe implements RandomGenerator {
    int draws;
    public long nextLong() { return ++draws * 0x3478953261abcdefL; }
    public int nextInt(int origin, int bound) { draws++; return origin; }
    public IntStream ints() { return IntStream.range(1, 10); }

    public static void main(String[] args) {
        GeneratorStreamProbe g = new GeneratorStreamProbe();
        System.out.println(g.ints(4).sum());
        System.out.println(g.ints(5, 15, 24).sum());
        System.out.println(g.longs(3).count());
        System.out.println(g.draws);
        System.out.println(g.longs(-17, 22).limit(4).sum());
        for (double d : g.doubles(3, -2, 1).toArray())
            System.out.println(Double.doubleToLongBits(d));
        System.out.println(g.draws);
        try { g.doubles(-2, 1, 1); } catch (IllegalArgumentException e) { System.out.println(e); }
        try { g.ints(1, 1); } catch (IllegalArgumentException e) { System.out.println(e); }
    }
}
