import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedList;
import java.util.List;
import java.util.Random;

public class ShuffleProbe {
    static final class InterruptedRandom extends Random {
        int calls;
        @Override public int nextInt(int bound) {
            if (++calls == 3) throw new IllegalStateException("stop");
            return 0;
        }
    }

    static void attempt(List<Integer> items, Random rng) {
        try {
            Collections.shuffle(items, rng);
            System.out.println("ok");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName());
        }
        System.out.println(items);
    }

    public static void main(String[] args) throws Exception {
        try {
            Class<?> type = Class.forName("java.util.random.RandomGenerator");
            System.out.println("generator " + type.isAssignableFrom(Random.class));
            System.out.println(Collections.class.getMethod("shuffle", List.class, type).getName());
        } catch (ClassNotFoundException | NoSuchMethodException expected) {
            System.out.println(expected.getClass().getName());
        }
        for (int n : new int[]{0, 1, 2, 4, 5, 9, 32}) {
            List<Integer> values = new ArrayList<>();
            for (int i = 0; i < n; i++) values.add(i);
            for (long seed : new long[]{0, 42, -1, Long.MAX_VALUE}) {
                Random random = new Random(seed);
                List<Integer> indexed = new ArrayList<>(values);
                List<Integer> linked = new LinkedList<>(values);
                Collections.shuffle(indexed, random);
                Collections.shuffle(linked, random);
                System.out.println(indexed + " " + linked + " " + random.nextInt());
            }
            attempt(new LinkedList<>(values), new InterruptedRandom());
            attempt(new ArrayList<>(values), new InterruptedRandom());
            attempt(Collections.unmodifiableList(values), new Random(1));
            attempt(new LinkedList<>(values), null);
            Collections.shuffle(values);
            Collections.sort(values);
            for (int i = 0; i < n; i++) if (values.get(i) != i) throw new AssertionError();
        }
        List<Integer> fixed = Arrays.asList(1, 2, null, 4, 5, 6);
        Collections.class.getMethod("shuffle", List.class, Random.class)
                .invoke(null, fixed.subList(1, 5), new Random(5));
        System.out.println(fixed);
    }
}
