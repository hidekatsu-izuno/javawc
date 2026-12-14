import java.util.random.RandomGenerator;
import java.util.random.RandomGenerator.SplittableGenerator;
import java.util.random.RandomGenerator.StreamableGenerator;
import java.util.random.RandomGeneratorFactory;

public class RandomGeneratorFactoryProbe {
    private static void describe(String name) {
        RandomGeneratorFactory<RandomGenerator> factory = RandomGeneratorFactory.of(name);
        System.out.println(factory.name());
        System.out.println(factory.group());
        System.out.println(factory.period());
        System.out.println(factory.stateBits());
        System.out.println(factory.equidistribution());
        System.out.println(factory.isStatistical());
        System.out.println(factory.isStochastic());
        System.out.println(factory.isHardware());
        System.out.println(factory.isDeprecated());
        System.out.println(factory.isArbitrarilyJumpable());
        System.out.println(factory.isJumpable());
        System.out.println(factory.isLeapable());
        System.out.println(factory.isStreamable());
        System.out.println(factory.isSplittable());
        System.out.println(factory.create().getClass().getName());
        System.out.println(RandomGenerator.of(name).getClass().getName());
        try {
            RandomGenerator seeded = factory.create(1234L);
            System.out.println(seeded.getClass().getName());
            if (factory.isStatistical()) System.out.println(seeded.nextLong());
        } catch (UnsupportedOperationException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            System.out.println(factory.create(new byte[] {3, 5, 7}).getClass().getName());
        } catch (UnsupportedOperationException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            factory.create((byte[]) null);
        } catch (NullPointerException expected) {
            System.out.println("null seed");
        }
        try {
            System.out.println(SplittableGenerator.of(name).getClass().getName());
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            System.out.println(StreamableGenerator.of(name).getClass().getName());
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }

    public static void main(String[] args) {
        describe("Random");
        describe("SplittableRandom");
        describe("SecureRandom");
        try {
            RandomGeneratorFactory.of("random");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            RandomGenerator.of(null);
        } catch (NullPointerException expected) {
            System.out.println("null algorithm");
        }
    }
}
