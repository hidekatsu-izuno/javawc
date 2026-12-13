import java.util.Arrays;
import java.util.function.IntUnaryOperator;

public class ArrayGenerateProbe {
    static final class Shift implements IntUnaryOperator {
        private final int offset;
        Shift(int offset) { this.offset = offset; }
        public int applyAsInt(int index) { return index + offset; }
    }

    public static void main(String[] args) {
        int count = 0;
        for (java.lang.reflect.Method method : Arrays.class.getDeclaredMethods()) {
            String name = method.getName();
            if (name.equals("setAll") || name.equals("parallelSetAll") || name.equals("parallelPrefix")) count++;
        }
        if (count != 16) throw new AssertionError(count);
        System.out.println(count);

        int[] ints = new int[6];
        long[] longs = new long[6];
        double[] doubles = new double[6];
        String[] words = new String[6];
        Arrays.setAll(ints, new Shift(1));
        Arrays.setAll(longs, i -> 5000000000L + i);
        Arrays.setAll(doubles, i -> i * 0.5);
        Arrays.setAll(words, i -> "[" + i + "]");
        Arrays.parallelPrefix(ints, 1, 5, Integer::sum);
        Arrays.parallelPrefix(longs, 1, 5, Long::sum);
        Arrays.parallelPrefix(doubles, 1, 5, Double::sum);
        Arrays.parallelPrefix(words, 1, 5, String::concat);
        show(ints, longs, doubles, words);

        Arrays.parallelSetAll(ints, i -> i * i);
        Arrays.parallelSetAll(longs, i -> Long.MAX_VALUE - i);
        Arrays.parallelSetAll(doubles, i -> 1.0 + i);
        Arrays.parallelSetAll(words, i -> i == 2 ? null : Integer.toString(i));
        Arrays.parallelPrefix(ints, (a, b) -> a + b);
        Arrays.parallelPrefix(longs, (a, b) -> a + b);
        Arrays.parallelPrefix(doubles, (a, b) -> a * b);
        Arrays.parallelPrefix(words, (a, b) -> a + ":" + b);
        show(ints, longs, doubles, words);

        Arrays.parallelPrefix(new int[0], (a, b) -> { throw new AssertionError(); });
        Arrays.parallelPrefix(ints, 6, 6, (a, b) -> { throw new AssertionError(); });
        Arrays.parallelPrefix(words, 2, 3, (a, b) -> { throw new AssertionError(); });
        Arrays.setAll(new long[0], i -> { throw new AssertionError(); });
        for (int mode = 0; mode < 10; mode++) {
            try {
                switch (mode) {
                    case 0: Arrays.setAll(ints, i -> { if (i == 3) throw new IllegalStateException(); return -i; }); break;
                    case 1: Arrays.setAll((Object[]) words, i -> new Object()); break;
                    case 2: Arrays.parallelPrefix((Object[]) words, (a, b) -> new Object()); break;
                    case 3: Arrays.parallelPrefix(ints, 4, 3, Integer::sum); break;
                    case 4: Arrays.parallelPrefix(longs, -1, 0, Long::sum); break;
                    case 5: Arrays.parallelPrefix(doubles, 0, 7, Double::sum); break;
                    case 6: Arrays.parallelPrefix(words, 4, 3, null); break;
                    case 7: Arrays.parallelSetAll(new double[0], null); break;
                    case 8: Arrays.setAll((int[]) null, new Shift(1)); break;
                    default: Arrays.parallelPrefix(ints, (a, b) -> { throw new ArithmeticException(); });
                }
                throw new AssertionError("missing exception " + mode);
            } catch (RuntimeException ex) {
                System.out.println(mode + " " + ex.getClass().getName());
            }
        }
        System.out.println(Arrays.toString(ints));
        int[] large = new int[16385];
        Arrays.parallelSetAll(large, i -> i);
        Arrays.parallelPrefix(large, Integer::sum);
        System.out.println(Arrays.hashCode(large));
    }

    private static void show(int[] a, long[] b, double[] c, String[] d) {
        System.out.println(Arrays.toString(a));
        System.out.println(Arrays.toString(b));
        System.out.println(Arrays.toString(c));
        System.out.println(Arrays.toString(d));
    }
}
