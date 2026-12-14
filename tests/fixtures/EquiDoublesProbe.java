import java.util.Random;
import java.util.random.RandomGenerator;
import java.util.stream.DoubleStream;

public class EquiDoublesProbe {
    static final class Edge implements RandomGenerator {
        int calls;
        public long nextLong() { throw new AssertionError(); }
        public long nextLong(long bound) {
            System.out.print("bound=" + bound + " ");
            return (calls++ & 1) == 0 ? 0 : bound - 1;
        }
    }

    static void check(RandomGenerator rng, double a, double b, int flags) {
        try (DoubleStream stream = rng.equiDoubles(a, b, (flags & 1) != 0, (flags & 2) != 0)) {
            System.out.println("parallel=" + stream.isParallel());
            for (double v : stream.limit(4).toArray())
                System.out.println(Double.doubleToRawLongBits(v));
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }

    public static void main(String[] args) {
        Edge edge = new Edge();
        double min = Double.MIN_VALUE, max = Double.MAX_VALUE;
        Random seeded = new Random(7845);
        for (int flags = 0; flags < 4; flags++) {
            check(edge, 1, Math.nextUp(1.0), flags);
            check(edge, -0.0, 0, flags);
            check(edge, -min, 2 * min, flags);
            check(edge, -min, max, flags);
            check(edge, -max, min, flags);
            check(edge, -max, max, flags);
            check(edge, -4, -1, flags);
            check(edge, 1, 1, flags);
            check(seeded, -1.25, 4.5, flags);
        }
        check(edge, 5, 4, 3);
        check(edge, Double.NaN, 4, 3);
        check(edge, 0, Double.POSITIVE_INFINITY, 3);
        check(edge, Double.NEGATIVE_INFINITY, 0, 3);
        System.out.println(edge.calls);
    }
}
