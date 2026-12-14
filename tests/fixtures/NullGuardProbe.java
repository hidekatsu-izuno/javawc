import java.util.Objects;

public class NullGuardProbe {
    static int effects;

    static int positive(int[] a) {
        return Objects.nonNull(a) ? a.length : -1;
    }

    static int negative(int[] a) {
        if (Objects.isNull(a)) return -2;
        return a.length;
    }

    static int equal(int[] a, int[] b) {
        if (b == null || a != b) return -3;
        return a.length;
    }

    static int reversed(int[] a, int[] b) {
        if (b == null) return -4;
        if (b == a) return a.length;
        try {
            return a.length;
        } catch (NullPointerException expected) {
            return -5;
        }
    }

    static int unknown(int[] a, int[] b) {
        try {
            return a == b ? a.length : 0;
        } catch (NullPointerException expected) {
            return -6;
        }
    }

    static String message() {
        effects++;
        return "missing";
    }

    static int checked(int[] a, boolean lazy) {
        try {
            int[] copy = lazy ? Objects.requireNonNull(a, NullGuardProbe::message)
                              : Objects.requireNonNull(a, message());
            return copy.length + a.length;
        } catch (NullPointerException expected) {
            return expected.getMessage().length();
        }
    }

    static int replaced(int[] a) {
        try {
            Objects.requireNonNull(a, (a = null) == null ? "changed" : "other");
            return a.length;
        } catch (NullPointerException expected) {
            return -7;
        }
    }

    public static void main(String[] args) {
        int[] data = new int[13];
        for (int[] a : new int[][] { data, null, new int[9] }) {
            System.out.println(positive(a));
            System.out.println(negative(a));
            System.out.println(equal(a, data));
            System.out.println(reversed(a, data));
            System.out.println(unknown(a, null));
            System.out.println(checked(a, false));
            System.out.println(checked(a, true));
            System.out.println(replaced(a));
            System.out.println(effects);
        }
    }
}
