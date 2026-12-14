import java.util.Random;
import java.util.random.RandomGenerator;

public class RandomDeprecatedProbe {
    @Deprecated
    static class Source implements RandomGenerator {
        public long nextLong() { return 0; }
    }

    static class Child extends Source {}

    public static void main(String[] args) {
        for (RandomGenerator generator : new RandomGenerator[]{new Source(), new Child(), new Random()}) {
            System.out.println(generator.isDeprecated());
        }
    }
}
