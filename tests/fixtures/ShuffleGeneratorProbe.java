import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedList;
import java.util.List;
import java.util.Random;
import java.util.random.RandomGenerator;

public class ShuffleGeneratorProbe {
    public static void main(String[] args) {
        Random backing = new Random(13);
        RandomGenerator generated = backing::nextLong;
        for (RandomGenerator rng : new RandomGenerator[]{generated, new Random(13)}) {
            List<Integer> list = Arrays.asList(1,2,3,4,5,6,7,8,9);
            Collections.shuffle(list, rng);
            System.out.println(list);
            List<Integer> linked = new LinkedList<>(list);
            Collections.shuffle(linked, rng);
            System.out.println(linked);
        }
    }
}
