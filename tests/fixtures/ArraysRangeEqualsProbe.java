import java.util.Arrays;
import java.util.Comparator;

public class ArraysRangeEqualsProbe {
    static int calls;

    public static void main(String[] args) {
        check(Arrays.equals(new byte[] { 1, 2, 3 }, 1, 3, new byte[] { 2, 3 }, 0, 2));
        check(!Arrays.equals(new int[] { 1, 2 }, 0, 1, new int[] { 1, 2 }, 0, 2));
        check(Arrays.equals(new long[] { Long.MIN_VALUE, 2 }, 0, 1, new long[] { 1, Long.MIN_VALUE }, 1, 2));
        check(Arrays.equals(new float[] { Float.NaN }, 0, 1, new float[] { Float.NaN }, 0, 1));
        check(!Arrays.equals(new double[] { -0.0, 1.0 }, 0, 1, new double[] { 0.0 }, 0, 1));
        check(Arrays.equals(new Object[1], 1, 1, new String[0], 0, 0));
        Comparator<String> byLength = (a, b) -> {
            calls++;
            return a.length() - b.length();
        };
        String[] left = { "outside", "ab", "x" };
        String[] right = { "zz", "q", "outside" };
        check(!Arrays.equals(left, right, byLength) && calls == 1);
        check(Arrays.equals(left, left, byLength) && calls == 1);
        check(Arrays.equals(left, 1, 3, right, 0, 2, byLength) && calls == 3);
        check(Arrays.equals(left, 1, 2, left, 1, 2, byLength) && calls == 4);
        check(!Arrays.equals(left, 1, 3, right, 2, 3, byLength) && calls == 4);
        report(() -> Arrays.equals(left, -1, -2, right, 0, 1));
        report(() -> Arrays.equals(left, -1, 1, right, 0, 1));
        report(() -> Arrays.equals(left, 0, 1, right, 0, 6));
        report(() -> Arrays.equals(left, left, null));
        report(() -> Arrays.equals(left, -1, -2, right, 0, 1, null));
        System.out.println("ranged comparisons");
    }

    private static void report(Runnable action) {
        try {
            action.run();
            throw new AssertionError();
        } catch (RuntimeException failure) {
            System.out.println(failure.getClass().getSimpleName() + ": " + failure.getMessage());
        }
    }

    private static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }
}
