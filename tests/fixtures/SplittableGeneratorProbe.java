import java.util.Spliterator;
import java.util.SplittableRandom;
import java.util.random.RandomGenerator;
import java.util.random.RandomGenerator.SplittableGenerator;
import java.util.random.RandomGenerator.StreamableGenerator;
import java.util.stream.Stream;

public class SplittableGeneratorProbe {
    static void draw(RandomGenerator g) {
        System.out.println(g.nextLong());
    }

    public static void main(String[] args) {
        SplittableRandom seed = new SplittableRandom(199);
        SplittableGenerator generator = new SplittableRandom(99);
        draw(seed.split(generator));
        draw(seed);
        draw(generator.split());
        draw(generator.split(seed));
        draw(generator);
        Stream<SplittableGenerator> children = generator.splits(3, seed);
        draw(seed);
        children.forEach(SplittableGeneratorProbe::draw);
        draw(seed);
        generator.splits(2).forEach(SplittableGeneratorProbe::draw);
        generator.splits(seed).limit(2).forEach(SplittableGeneratorProbe::draw);
        generator.splits().limit(1).forEach(SplittableGeneratorProbe::draw);
        StreamableGenerator parent = generator;
        parent.rngs(2).forEach(SplittableGeneratorProbe::draw);
        parent.rngs().limit(2).forEach(SplittableGeneratorProbe::draw);
        System.out.println(generator.splits(0).count());
        draw(generator);
        Spliterator<SplittableGenerator> rest = seed.splits(5, generator).spliterator();
        System.out.println(rest.characteristics());
        Spliterator<SplittableGenerator> prefix = rest.trySplit();
        System.out.println(prefix.estimateSize());
        System.out.println(rest.estimateSize());
        prefix.tryAdvance(SplittableGeneratorProbe::draw);
        prefix.forEachRemaining(SplittableGeneratorProbe::draw);
        rest.forEachRemaining(SplittableGeneratorProbe::draw);
        System.out.println(rest.tryAdvance(SplittableGeneratorProbe::draw));
        draw(generator);
        try { generator.splits(-1); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { generator.splits(1, null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { seed.split(null); }
        catch (NullPointerException e) { System.out.println("null source"); }
    }
}
