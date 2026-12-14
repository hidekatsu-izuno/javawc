// Normal exits, multiple back edges, writes on a single path and exceptions.
public class LoopGuardProbe {
    static int steps;

    static int stable(int[] a, int d) {
        if (a == null || d <= 0) return -1;
        int sum = 0;
        for (int j = 0; j < 5; j++) {
            if ((j & 1) != 0) continue;
            for (int i = 0; i < a.length; i++) {
                sum += a[i] / d + a[i] % d;
            }
        }
        return sum;
    }

    static int changed(int[] a, int d, int change) {
        if (a == null || d <= 0) return -2;
        int sum = 0;
        for (int i = 0; i < 4; i++) {
            steps++;
            sum += a.length + Integer.MIN_VALUE / d;
            if (i != 1) continue;
            switch (change) {
                case 0: a = null; continue;
                case 1: d = -1; break;
                case 2: d = 0; continue;
                default: break;
            }
        }
        return sum;
    }

    static long decrement(long d) {
        if (d <= 0) return -3;
        long sum = 0;
        for (int i = 0; i < 4; i++) {
            steps++;
            sum += Long.MIN_VALUE / d--;
        }
        return sum;
    }

    static int handler(int[] a) {
        if (a == null) return -4;
        int sum = 0;
        for (int i = 0; i < 3; i++) {
            try {
                sum += a.length + 3 / i;
            } catch (ArithmeticException e) {
                a = null;
            } catch (NullPointerException e) {
                return -5;
            }
        }
        return sum;
    }

    public static void main(String[] args) {
        for (int[] a : new int[][] { null, {}, { Integer.MIN_VALUE, -1, 17, 42 } }) {
            System.out.println(handler(a));
            for (int d : new int[] { -1, 0, 1, 2, Integer.MAX_VALUE }) {
                System.out.println(stable(a, d));
                for (int change = 0; change < 4; change++) {
                    try { System.out.println(changed(a, d, change)); }
                    catch (NullPointerException e) { System.out.println("null " + steps); }
                    catch (ArithmeticException e) { System.out.println("zero " + steps); }
                }
                try { System.out.println(decrement(d)); }
                catch (ArithmeticException e) { System.out.println("long " + steps); }
            }
        }
    }
}
