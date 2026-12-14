import java.util.HashMap;
import java.util.Map;
import java.util.Set;
import java.util.HashSet;

public class IntFrequencyProbe {
    static int mostFrequentCount(int[] input) {
        Map<Integer, Integer> counts = new HashMap<>();
        int best = 0;
        for (int value : input) {
            int count = counts.getOrDefault(value, 0) + 1;
            counts.put(value, count);
            if (count > best) best = count;
        }
        return best;
    }

    static int distinct(int[] input) {
        Set<Integer> seen = new HashSet<>();
        for (int value : input) seen.add(value);
        return seen.size();
    }

    static boolean duplicates(int[] input) {
        Set<Integer> seen = new HashSet<>();
        for (int value : input) if (!seen.add(value)) return true;
        return false;
    }

    static boolean unique(int[] input) {
        Set<Integer> seen = new HashSet<>();
        for (int value : input) if (!seen.add(value)) return false;
        return true;
    }

    static void check(int[] input) {
        System.out.println(mostFrequentCount(input));
        System.out.println(distinct(input));
        System.out.println(duplicates(input));
        System.out.println(unique(input));
    }

    static int differentDefault(int[] input) {
        Map<Integer, Integer> counts = new HashMap<>();
        int best = 0;
        for (int value : input) {
            int count = counts.getOrDefault(value, 1) + 1;
            counts.put(value, count);
            if (count > best) best = count;
        }
        return best;
    }

    static class Custom extends HashMap<Integer, Integer> {
        public Integer getOrDefault(Object key, Integer defaultValue) {
            return 27;
        }
    }

    static int override(int[] input) {
        Map<Integer, Integer> counts = new Custom();
        int best = 0;
        for (int value : input) {
            int count = counts.getOrDefault(value, 0) + 1;
            counts.put(value, count);
            if (count > best) best = count;
        }
        return best;
    }

    static Map<Integer, Integer> saved;

    static void escape(int[] input) {
        Map<Integer, Integer> counts = new HashMap<>();
        saved = counts;
        for (int value : input) {
            counts.put(value, counts.getOrDefault(value, 0) + 1);
        }
        counts.put(null, null);
    }

    public static void main(String[] args) {
        for (int size : new int[]{0, 1, 2, 255, 256, 257, 1025, 4096}) {
            int[] values = new int[size];
            check(values);
            for (int i = 0; i < size; i++) values[i] = (i * 31 % 197) - 130;
            check(values);
            for (int i = 0; i < size; i++) values[i] = i * 134775813;
            check(values);
            if (size > 1) {
                values[size - 1] = values[0];
                check(values);
            }
        }
        int[] extremes = {Integer.MIN_VALUE, 9, Integer.MAX_VALUE, -1, Integer.MIN_VALUE, 9, 9};
        check(extremes);
        System.out.println(differentDefault(extremes));
        System.out.println(override(extremes));
        escape(extremes);
        System.out.println(saved.containsKey(null) + "/" + saved.get(null) + "/" + saved.get(9));
        try {
            mostFrequentCount(null);
        } catch (NullPointerException expected) {
            System.out.println(expected.getStackTrace()[0]);
        }
    }
}
