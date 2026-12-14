import java.util.random.RandomGenerator;
import java.util.random.RandomGeneratorFactory;

public class RandomGeneratorAllProbe {
    private static void describe(RandomGeneratorFactory<RandomGenerator> factory) {
        String name = factory.name();
        RandomGeneratorFactory<RandomGenerator> named = RandomGeneratorFactory.of(name);
        if (!named.name().equals(name)) throw new AssertionError(name);
        RandomGenerator generator = factory.isStochastic() ? factory.create() : factory.create(42L);
        System.out.println(name + " " + factory.group() + " " + factory.stateBits()
            + " " + factory.period() + " " + factory.equidistribution()
            + " " + factory.isSplittable() + " " + factory.isStreamable()
            + " " + generator.getClass().getName()
            + " " + (factory.isStochastic() ? 0L : generator.nextLong()));
    }

    public static void main(String[] args) throws Exception {
        System.out.println(RandomGeneratorFactory.class.getMethod("all").getGenericReturnType().getTypeName());
        RandomGeneratorFactory.all().forEach(RandomGeneratorAllProbe::describe);
        System.out.println("splittable " + RandomGeneratorFactory.all()
            .filter(RandomGeneratorFactory::isSplittable).count());
    }
}
