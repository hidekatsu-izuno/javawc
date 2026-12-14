public class IndexedHelperProbe {
    static int initialized, calls;
    static final class Access {
        static { initialized++; }
        static boolean at(boolean[] a, int i) { return a[i]; }
        static int at(byte[] a, int i) { return a[i]; }
        static char at(char[] a, int i) { return a[i]; }
        static short at(short[] a, int i) { return a[i]; }
        static int at(int[] a, int i) { return a[i]; }
        static long at(long[] a, int i) { return a[i]; }
        static float at(float[] a, int i) { return a[i]; }
        static double at(double[] a, int i) { return a[i]; }
        static int branch(int[] a, int i) {
            calls++;
            if ((i & 1) == 0) return a[i] * 31 + i;
            calls += 3;
            return a[i] ^ 7;
        }
        static int guarded(int[] a, int i) {
            try { return a[i] + a[i+1]; }
            catch (ArrayIndexOutOfBoundsException e) { return a[i] - 1; }
        }
        static int replace(int[] a, int i) {
            if (i > 0) a = new int[0];
            return a[i];
        }
        static int changeIndex(int[] a, int i) {
            if (i > 0) i++;
            return a[i];
        }
        static int length(String[] a, int i) { return a[i].length(); }
        static int next(int[] a, int i) { return a[i+1]; }
        static int observed(int[] a, int i) { calls++; return a[i]; }
    }
    static int mixed(int[] a) {
        int s = 0;
        for (int i = 0; i < a.length; i++) {
            s += Access.branch(a, i);
            s ^= Access.guarded(a, i);
        }
        return s;
    }
    static int texts(String[] a) {
        int s = 0;
        for (int i = 0; i < a.length; i++) s += Access.length(a, i);
        return s;
    }
    static void invalid(int[] a, boolean replace) {
        if (replace) {
            for (int i = 0; i < a.length; i++) Access.replace(a, i);
        } else {
            for (int i = 0; i < a.length; i++) Access.changeIndex(a, i);
        }
    }
    static int sum(int[] a) {
        int s = 0;
        for (int i = 0; i < a.length; i++) s += Access.at(a, i);
        return s;
    }
    static int changed(int[] a, int[] b) {
        int s = 0;
        for (int i = 0; i < a.length; i++) {
            a = b;
            s += Access.at(a, i);
        }
        return s;
    }
    static int different(int[] a, int[] b) {
        int s = 0;
        for (int i = 0; i < a.length; i++) s += Access.at(b, i);
        return s;
    }
    static int shifted(int[] a) {
        int s = 0;
        for (int i = 0; i < a.length; i++) s += Access.at(a, ++i);
        return s;
    }
    static int negative(int[] a) {
        int s = 0;
        for (int i = -1; i < a.length; i++) s += Access.at(a, i);
        return s;
    }
    static int unsafe(int[] a) {
        int s = 0;
        for (int i = 0; i < a.length; i++) {
            s += Access.observed(a, i);
            s += Access.next(a, i);
        }
        return s;
    }
    static void primitives() {
        boolean[] z = {true, false, true};
        byte[] b = {-128, 1, 127};
        char[] c = {0, 32768, 65535};
        short[] h = {-32768, 4, 32767};
        long[] l = {Long.MIN_VALUE, 47, Long.MAX_VALUE};
        float[] f = {-0.0f, Float.NaN, 0.125f};
        double[] d = {-0.0, Double.NaN, -0.75};
        for (int i = 0; i < z.length; i++) System.out.println(Access.at(z, i));
        for (int i = 0; i < b.length; i++) System.out.println(Access.at(b, i));
        for (int i = 0; i < c.length; i++) System.out.println((int) Access.at(c, i));
        for (int i = 0; i < h.length; i++) System.out.println(Access.at(h, i));
        for (int i = 0; i < l.length; i++) System.out.println(Access.at(l, i));
        for (int i = 0; i < f.length; i++) System.out.println(Float.floatToRawIntBits(Access.at(f, i)));
        for (int i = 0; i < d.length; i++) System.out.println(Double.doubleToRawLongBits(Access.at(d, i)));
    }
    public static void main(String[] args) {
        int[] a = {2, 5, Integer.MAX_VALUE};
        System.out.println(mixed(new int[0]));
        System.out.println(sum(new int[0]));
        try { sum(null); } catch (NullPointerException e) { System.out.println("null"); }
        System.out.println(initialized);
        System.out.println(sum(a));
        System.out.println(initialized);
        primitives();
        System.out.println(mixed(a));
        System.out.println(calls);
        System.out.println(texts(new String[] {"a", "xyz"}));
        try { texts(new String[] {null}); } catch (NullPointerException e) {
            System.out.println(e.getStackTrace()[0].getMethodName());
        }
        try { Access.branch(a, -1); } catch (ArrayIndexOutOfBoundsException e) { System.out.println(calls); }
        try { invalid(a, true); } catch (ArrayIndexOutOfBoundsException e) { System.out.println("replace"); }
        try { invalid(a, false); } catch (ArrayIndexOutOfBoundsException e) { System.out.println("changeIndex"); }
        try { changed(a, null); } catch (NullPointerException e) { System.out.println("replaced"); }
        try { changed(a, new int[0]); } catch (ArrayIndexOutOfBoundsException e) { System.out.println("empty"); }
        try { different(a, new int[1]); } catch (ArrayIndexOutOfBoundsException e) { System.out.println("different"); }
        try { shifted(a); } catch (ArrayIndexOutOfBoundsException e) { System.out.println("shifted"); }
        try { negative(a); } catch (ArrayIndexOutOfBoundsException e) { System.out.println("negative"); }
        try { unsafe(a); } catch (ArrayIndexOutOfBoundsException e) { System.out.println(calls); }
        try { Access.at(a, a.length); } catch (ArrayIndexOutOfBoundsException e) { System.out.println("direct"); }
    }
}
