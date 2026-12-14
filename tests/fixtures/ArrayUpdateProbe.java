public class ArrayUpdateProbe {
    static int count;
    static int[] values;
    static int index;

    static int rhs() {
        count++;
        return 7;
    }

    static int change() {
        values[index] = 55;
        index = 10;
        values = null;
        return 3;
    }

    static void update(int[] array, int i, boolean compound) {
        count = 0;
        try {
            if (compound) array[i] += rhs();
            else array[i] = rhs();
        } catch (RuntimeException failure) {
            System.out.println(failure.getClass().getName() + "/" + count);
        }
    }

    public static void main(String[] args) {
        int[] a = {10, 20};
        values = a;
        System.out.println(values[index] += change());
        System.out.println(a[0] + "/" + index);
        System.out.println(a[0]++);
        System.out.println(--a[0]);
        System.out.println(a[1] += a[0]++);
        System.out.println(a[0] + "/" + a[1]);
        long[] l = {Long.MAX_VALUE};
        System.out.println(l[0]++);
        System.out.println(l[0]);
        double[] d = {3.5};
        System.out.println(d[0]--);
        System.out.println(d[0]);
        byte[] b = {127};
        System.out.println(++b[0]);
        boolean[] flags = {true};
        System.out.println(flags[0] ^= true);
        for (int n = 0; n < 2; n++) {
            update(null, 1, n == 0);
            update(new int[0], 1, n == 0);
            update(a, -1, n == 0);
        }
        try {
            a[1] /= Integer.parseInt("0");
            throw new AssertionError();
        } catch (ArithmeticException e) {
            System.out.println(a[1]);
        }
        try {
            Object[] strings = new String[1];
            strings[0] = Integer.valueOf(1);
            throw new AssertionError();
        } catch (ArrayStoreException e) {
            System.out.println(e.getClass().getName());
        }
    }
}
