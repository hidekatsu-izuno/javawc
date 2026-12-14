import java.util.Arrays;
import java.util.Random;
import java.util.random.RandomGenerator;
import java.util.stream.IntStream;

public class RandomWrapperProbe {
    @Deprecated
    static class Source implements RandomGenerator {
        long state;

        public long nextLong() { return ++state * 0x123456789abcdefL; }
        public int nextInt(int bound) { return bound - 1; }
        public int nextInt(int origin, int bound) { return origin + 1; }
        public float nextFloat(float bound) { return bound / 2; }
        public double nextDouble(double origin, double bound) { return origin + 0.125; }
        public double nextGaussian() { return 3.25; }
        public double nextGaussian(double mean, double stddev) { return mean - 2 * stddev; }
        public double nextExponential() { return 0.375; }
        public IntStream ints(long size) { return IntStream.of(7, 8, 9).limit(size); }
        public String toString() { return "source"; }
    }

    static class Child extends Source {}
    static class Derived extends Random {}

    public static void main(String[] args) throws Exception {
        System.out.println(new Source().isDeprecated());
        System.out.println(new Child().isDeprecated());
        System.out.println(new Random().isDeprecated());

        Random random = new Random(1234);
        System.out.println(Random.from(random) == random);
        Derived derived = new Derived();
        System.out.println(Random.from(derived) == derived);
        Source source = new Source();
        Random wrapped = Random.from(source);
        System.out.println(wrapped.getClass().getName());
        System.out.println(wrapped);
        System.out.println(wrapped.isDeprecated());
        System.out.println(wrapped == Random.from(wrapped));
        System.out.println(wrapped != Random.from(source));
        try {
            Random.from(null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
        try {
            wrapped.setSeed(12);
        } catch (UnsupportedOperationException expected) {
            System.out.println("seed");
        }
        System.out.println(wrapped.nextLong());
        System.out.println(wrapped.nextInt());
        System.out.println(wrapped.nextInt(100));
        System.out.println(wrapped.nextInt(-10, 100));
        System.out.println(wrapped.nextLong(100));
        System.out.println(wrapped.nextLong(-10, 100));
        System.out.println(wrapped.nextBoolean());
        byte[] bytes = new byte[11];
        wrapped.nextBytes(bytes);
        System.out.println(Arrays.toString(bytes));
        System.out.println(Float.floatToRawIntBits(wrapped.nextFloat()));
        System.out.println(Float.floatToRawIntBits(wrapped.nextFloat(23)));
        System.out.println(Float.floatToRawIntBits(wrapped.nextFloat(-20, 23)));
        System.out.println(Double.doubleToRawLongBits(wrapped.nextDouble()));
        System.out.println(Double.doubleToRawLongBits(wrapped.nextDouble(12)));
        System.out.println(Double.doubleToRawLongBits(wrapped.nextDouble(-20, 12)));
        System.out.println(Arrays.toString(wrapped.ints(2).toArray()));
        System.out.println(Arrays.toString(wrapped.longs(3, 10, 100).toArray()));
        System.out.println(wrapped.nextGaussian());
        System.out.println(wrapped.nextGaussian(20, 4));
        System.out.println(wrapped.nextExponential());
        System.out.println(source.state);
        try (java.io.ObjectOutputStream out = new java.io.ObjectOutputStream(new java.io.ByteArrayOutputStream())) {
            out.writeObject(wrapped);
            throw new AssertionError("Random wrapper must reject serialization");
        } catch (java.io.NotSerializableException | NullPointerException expected) {
            System.out.println(expected.getClass().getName() + " " + expected.getMessage());
        }
    }
}
