import java.util.Spliterator;
import java.util.random.RandomGenerator;
import java.util.random.RandomGenerator.SplittableGenerator;
import java.util.random.RandomGeneratorFactory;
import java.util.stream.Stream;

public class L64X128MixRandomProbe {
    // Exercise the zero-state repair in split(source), separately from byte[] seeds.
    static final class ZeroSource implements SplittableGenerator {
        public long nextLong() { return 0; }
        public SplittableGenerator split() { throw new AssertionError(); }
        public SplittableGenerator split(SplittableGenerator source) { throw new AssertionError(); }
        public Stream<SplittableGenerator> splits(long n) { throw new AssertionError(); }
        public Stream<SplittableGenerator> splits(SplittableGenerator source) { throw new AssertionError(); }
        public Stream<SplittableGenerator> splits(long n, SplittableGenerator source) { throw new AssertionError(); }
    }

    static void draw(RandomGenerator generator) {
        System.out.println(generator.nextLong());
        System.out.println(generator.nextInt());
        System.out.println(generator.nextLong());
    }

    public static void main(String[] args) {
        check("L64X128MixRandom");
        check("L64X128StarStarRandom");
        check("L64X256MixRandom");
        check("L64X1024MixRandom");
        check128("L128X128MixRandom", 48);
        check128("L128X256MixRandom", 64);
        check128("L128X1024MixRandom", 160);

        RandomGeneratorFactory<SplittableGenerator> ring = RandomGeneratorFactory.of("L64X1024MixRandom");
        // Cross the 16-word ring boundary repeatedly for initial and split states.
        SplittableGenerator parent = ring.create(42L);
        SplittableGenerator ringChild = parent.split();
        for (int i = 0; i < 51; i++) {
            System.out.println(parent.nextLong());
            System.out.println(ringChild.nextLong());
        }
        for (int size : new int[] {136, 143, 144, 145, 152}) {
            byte[] seed = new byte[size];
            seed[size - 1] = 1;
            RandomGenerator sparseRing = ring.create(seed);
            for (int i = 0; i < 33; i++) System.out.println(sparseRing.nextLong());
        }

        // Identical state layouts still require distinct class and child identities.
        SplittableGenerator mix = RandomGeneratorFactory
                .<SplittableGenerator>of("L64X128MixRandom").create(23L);
        SplittableGenerator star = RandomGeneratorFactory
                .<SplittableGenerator>of("L64X128StarStarRandom").create(23L);
        System.out.println(mix.getClass() != star.getClass());
        draw(star.split(mix));
        draw(mix.split(star));
        star.splits(2, mix).forEach(child -> {
            System.out.println(child.getClass() == star.getClass());
            draw(child);
        });
    }

    private static boolean usesDefaultSeed(String name) {
        // OpenJDK 17 constructs six long words here but reads eight. The
        // factory catches the failure and retries with the no-arg constructor.
        return name.equals("L128X256MixRandom") && System.getProperty("java.specification.version").equals("17");
    }

    private static void check128(String name, int bytes) {
        check(name);
        RandomGeneratorFactory<SplittableGenerator> factory = RandomGeneratorFactory.of(name);
        if (usesDefaultSeed(name)) {
            byte[] seed = new byte[bytes];
            RandomGenerator a = factory.create(seed);
            RandomGenerator b = factory.create(seed);
            System.out.println(a.nextLong() != b.nextLong() || a.nextLong() != b.nextLong());
            return;
        }
        // All-ones low halves force carries across the 64-bit boundary.
        // The last byte distinguishes zero-state repair from a sparse xor state.
        for (int size : new int[] {bytes - 1, bytes, bytes + 1}) {
            byte[] seed = new byte[size];
            for (int i = 0; i < 32; i++) seed[i] = (byte) -1;
            seed[size - 1] = 1;
            SplittableGenerator parent = factory.create(seed);
            SplittableGenerator child = parent.split();
            for (int i = 0; i < 35; i++) {
                System.out.println(parent.nextLong());
                System.out.println(child.nextLong());
            }
        }
    }

    private static void check(String name) {
        RandomGeneratorFactory<SplittableGenerator> factory = RandomGeneratorFactory.of(name);
        System.out.println(factory.name());
        System.out.println(factory.group());
        System.out.println(factory.stateBits());
        System.out.println(factory.equidistribution());
        System.out.println(factory.period());
        System.out.println(factory.isSplittable());
        System.out.println(factory.isStreamable());
        System.out.println(factory.isStatistical());
        System.out.println(factory.create().getClass().getName());
        System.out.println(RandomGenerator.of(factory.name()).getClass() == factory.create().getClass());
        System.out.println(SplittableGenerator.of(factory.name()).getClass() == factory.create().getClass());

        for (long seed : new long[] {0, -1, Long.MIN_VALUE, Long.MAX_VALUE, 7640891576956012809L}) {
            RandomGenerator generator = factory.create(seed);
            draw(generator);
            System.out.println(generator.nextInt(19825));
            System.out.println(generator.nextLong(-123456789012L, 765432100L));
            System.out.println(generator.nextBoolean());
            System.out.println(Double.doubleToLongBits(generator.nextDouble()));
        }

        if (!usesDefaultSeed(name)) {
            for (int size : new int[] {0, 1, 7, 8, 9, 16, 17, 24, 25, 32, 33, 40, 41, 47, 48, 56}) {
                byte[] seed = new byte[size];
                for (int i = 0; i < size; i++) seed[i] = (byte) (i * 71 + 200);
                draw(factory.create(seed));
            }
            draw(factory.create(new byte[32]));
            draw(factory.create(new byte[48]));
            // Only x3 is nonzero in the 256-bit generator. The first two zero
            // words alone must not trigger the all-zero replacement sequence.
            byte[] lastWord = new byte[48];
            lastWord[47] = 1;
            RandomGenerator sparse = factory.create(lastWord);
            for (int i = 0; i < 8; i++) System.out.println(sparse.nextLong());
        }
        SplittableGenerator generator = factory.create(99L);
        SplittableGenerator source = RandomGeneratorFactory
                .<SplittableGenerator>of("L32X64MixRandom").create(13L);
        draw(generator.split(new ZeroSource()));
        draw(generator.split());
        draw(generator.split(source));
        draw(source.split(generator));
        generator.splits(3).forEach(L64X128MixRandomProbe::draw);
        generator.rngs().limit(2).forEach(L64X128MixRandomProbe::draw);
        Spliterator<SplittableGenerator> tail = generator.splits(32, source).spliterator();
        Spliterator<SplittableGenerator> prefix = tail.trySplit();
        prefix.tryAdvance(L64X128MixRandomProbe::draw);
        tail.tryAdvance(L64X128MixRandomProbe::draw);
        System.out.println(tail.estimateSize());
        draw(source);
        draw(generator);
    }
}
