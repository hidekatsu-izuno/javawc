public class ScalarPairProbe {
    static int calls;
    static Pair retained;
    static Pair alias;

    static int conditional(int n, int mask) {
        int result = 0;
        for (int i = 0; i < n; i++) {
            Pair p = new Pair(i, i + 9);
            result = 31 * result + (p.x ^ p.y);
            if ((i & mask) == mask) {
                if (p == retained) return -17;
                retained = p;
                alias = p;
            }
        }
        return result;
    }

    static int joined(int n) {
        Pair p = new Pair(n, 13);
        int result = p.x + p.y;
        if (n > 0) retained = p;
        else alias = p;
        // The join is reachable from both sides.
        return result + (p == retained ? p.x : p.y);
    }

    static int sideEffect(int n) {
        Pair p = new Pair(n, n - 1);
        int result = p.x + p.y;
        calls++;
        if (n > 0) retained = p;
        return result;
    }

    static final class Pair {
        static { System.out.println("initialized"); }
        final int y, x;
        Pair(int x, int y) { this.x = x; this.y = y; }
        int getX() { return x; }
        int getY() { return y; }
        int observeX() { calls++; return x; }
        synchronized int lockedY() { return y; }
    }

    static final class View {
        final String text;
        final int[] values;
        View(String text, int[] values) { this.text = text; this.values = values; }
    }

    static final class Wide {
        final long id;
        final double value;
        Wide(long id, double value) { this.id = id; this.value = value; }
    }

    static final class Mixed {
        final float value;
        final Object owner;
        Mixed(float value, Object owner) { this.value = value; this.owner = owner; }
    }

    static boolean refs(String text, int[] values) {
        View view = new View(text, values);
        view.values[0] += view.text.length();
        String original = view.text;
        int[] first = view.values;
        return first == values && original == text;
    }

    static int[] nullable(int[] values) {
        View view = new View(null, values);
        return view.values;
    }

    static String onlyText(String text, int[] values) {
        View view = new View(text, values);
        return view.text;
    }

    static long wide(long n, double d) {
        Wide pair = new Wide(n, d);
        return pair.id ^ Double.doubleToRawLongBits(pair.value);
    }

    static int mixed(float x, Object obj) {
        Mixed p = new Mixed(x, obj);
        int bits = Float.floatToRawIntBits(p.value);
        return p.owner == obj ? bits : -1;
    }

    static final class Counter {
        final int x, y;
        Counter(int x, int y) {
            calls++;
            this.x = x;
            this.y = y;
        }
    }

    static int sum(int n) {
        int result = 0;
        for (int i = 0; i < n; ++i) {
            Pair pair = new Pair(i, i + 1);
            result += pair.x * 3 + pair.y + pair.x;
        }
        return result;
    }

    static int getters(int n) {
        Pair p = new Pair(n, n + 1);
        return p.getY() + p.getX() + p.getX();
    }

    static int withEffects(int n) {
        Pair p = new Pair(n, n + 1);
        return p.observeX() + p.lockedY();
    }

    static int division(int n) {
        Pair pair = new Pair(24 / n, n);
        return pair.y - pair.x;
    }

    static int publish(int n) {
        Pair pair = new Pair(n, n + 1);
        if (n > 0) retained = pair;
        return pair.x + pair.y;
    }

    static int observe(int n) {
        Counter pair = new Counter(n, n + 1);
        return pair.x + pair.y;
    }

    public static void main(String[] args) {
        System.out.println(sum(0));
        try {
            division(0);
        } catch (ArithmeticException expected) {
            System.out.println("division");
        }
        System.out.println(division(3));
        System.out.println(getters(8));
        System.out.println(getters(Integer.MAX_VALUE));
        System.out.println(withEffects(4));
        System.out.println(sum(10000));
        for (int mask : new int[]{0, 1, 7, 127, 255, 1023, -1}) {
            retained = alias = null;
            System.out.println(conditional(513, mask));
            System.out.println(retained == alias);
            if (retained != null) System.out.println(retained.x + "/" + alias.y);
        }
        System.out.println(joined(3));
        System.out.println(joined(-3));
        System.out.println(sideEffect(0));
        System.out.println(sideEffect(4));
        System.out.println(publish(8));
        Pair previous = retained;
        System.out.println(publish(8));
        System.out.println(previous != retained);
        System.out.println(retained.y);
        int[] values = { 7 };
        System.out.println(refs(new String("abc"), values));
        System.out.println(values[0]);
        System.out.println(onlyText("first", values));
        System.out.println(nullable(values) == values);
        System.out.println(nullable(null) == null);
        System.out.println(wide(37L, -0.0));
        System.out.println(wide(Long.MIN_VALUE, 0.03125));
        System.out.println(mixed(-0.0f, values));
        System.out.println(mixed(12.25f, null));
        System.out.println(observe(4));
        System.out.println(calls);
    }
}
