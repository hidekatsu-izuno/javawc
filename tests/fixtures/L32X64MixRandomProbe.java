import java.util.Spliterator;
import java.util.SplittableRandom;
import java.util.random.RandomGenerator;
import java.util.random.RandomGenerator.SplittableGenerator;
import java.util.random.RandomGeneratorFactory;

public class L32X64MixRandomProbe {
    static void draw(RandomGenerator generator) {
        System.out.println(generator.nextInt());
        System.out.println(generator.nextLong());
    }

    public static void main(String[] args) {
        RandomGeneratorFactory<RandomGenerator> factory = RandomGeneratorFactory.getDefault();
        System.out.println(factory.name());
        System.out.println(factory.group());
        System.out.println(factory.stateBits());
        System.out.println(factory.equidistribution());
        System.out.println(factory.period());
        System.out.println(factory.isSplittable());
        System.out.println(factory.isStreamable());
        System.out.println(factory.isStatistical());
        System.out.println(RandomGenerator.getDefault().getClass().getName());
        System.out.println(RandomGenerator.of(factory.name()).getClass() == factory.create().getClass());
        System.out.println(SplittableGenerator.of(factory.name()).getClass() == factory.create().getClass());

        for (long seed : new long[] {0, -1, 1234, Long.MIN_VALUE, 7640891576956012809L}) {
            RandomGenerator generator = factory.create(seed);
            draw(generator);
            System.out.println(generator.nextInt(99));
            System.out.println(generator.nextLong(1234567890L));
            System.out.println(generator.nextBoolean());
            System.out.println(Double.doubleToLongBits(generator.nextDouble()));
        }

        for (int size : new int[] {0, 1, 3, 4, 5, 8, 9, 12, 13, 16, 24}) {
            byte[] bytes = new byte[size];
            for (int i = 0; i < size; i++) bytes[i] = (byte) (i * 71 + 200);
            draw(factory.create(bytes));
        }
        draw(factory.create(new byte[16]));

        SplittableGenerator generator = RandomGeneratorFactory
                .<SplittableGenerator>of("L32X64MixRandom").create(13L);
        SplittableRandom source = new SplittableRandom(33);
        draw(generator.split());
        draw(generator.split(source));
        draw(source);
        generator.splits(3).forEach(L32X64MixRandomProbe::draw);
        generator.rngs().limit(2).forEach(L32X64MixRandomProbe::draw);
        Spliterator<SplittableGenerator> tail = generator.splits(32, source).spliterator();
        Spliterator<SplittableGenerator> head = tail.trySplit();
        head.tryAdvance(L32X64MixRandomProbe::draw);
        tail.tryAdvance(L32X64MixRandomProbe::draw);
        System.out.println(tail.estimateSize());
        draw(source);
        draw(generator);
    }
}
