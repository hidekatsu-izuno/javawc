public class ArrayDimensionsProbe {
    static int calls;
    static int size(int n) { calls++; return n; }

    static int checkedSize(int n) {
        if (n == -2) throw new IllegalArgumentException();
        return size(n);
    }
    static int singleRead(int n) {
        long[] a = new long[checkedSize(n)];
        return a.length;
    }
    static void readDynamic(int n) {
        try {
            long[] local = new long[checkedSize(n)];
            System.out.println(local[0]);
            System.out.println((new String[n])[0] == null);
            System.out.println(Double.doubleToRawLongBits((new double[n])[0]));
            System.out.println((new byte[n])[1]);
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("bounds");
        } catch (NegativeArraySizeException expected) {
            System.out.println("negative size");
        } catch (IllegalArgumentException expected) {
            System.out.println("bad argument");
        }
    }
    static int[] published;
    static int keep(int n) {
        int[] a = new int[n];
        int length = a.length;
        published = a;
        return length;
    }
    static void initialValues() {
        System.out.println((new boolean[1])[0]);
        System.out.println((new byte[7])[6]);
        System.out.println((int)(new char[2])[0]);
        System.out.println((new short[31])[30]);
        System.out.println((new int[5])[2]);
        System.out.println((new long[8192])[8191]);
        System.out.println(Float.floatToRawIntBits((new float[1])[0]));
        System.out.println(Double.doubleToRawLongBits((new double[1])[0]));
        System.out.println((new Object[2])[1] == null);
        try { System.out.println((new int[0])[0]); }
        catch (ArrayIndexOutOfBoundsException expected) { System.out.println("empty"); }
        try { System.out.println((new int[2])[-1]); }
        catch (ArrayIndexOutOfBoundsException expected) { System.out.println("negative"); }
        for (int n : new int[]{-2, -1, 0, 1, 2, 8192, 8193}) {
            readDynamic(n);
            try { System.out.println(singleRead(n)); }
            catch (NegativeArraySizeException expected) { System.out.println("size"); }
            catch (IllegalArgumentException expected) { System.out.println("argument"); }
        }
        System.out.println(keep(4));
        System.out.println(published.length);
    }
    static void check(int n) {
        try {
            System.out.println(new long[n][3][4].length);
        } catch (NegativeArraySizeException e) {
            System.out.println(e);
        }
        try {
            System.out.println(new String[0][size(n)][1].length);
        } catch (NegativeArraySizeException e) {
            System.out.println(e);
        }
        try {
            System.out.println(new int[-1][size(n)][2].length);
        } catch (NegativeArraySizeException e) {
            System.out.println(e);
        }
        try {
            System.out.println(new byte[n == 1 ? 2 : n].length);
        } catch (NegativeArraySizeException e) {
            System.out.println(e);
        }
    }

    public static void main(String[] args) {
        System.out.println(new int[0].length);
        System.out.println(new String[2].length);
        System.out.println(new double[2][3][4].length);
        String[][] names = new String[2][3];
        System.out.println(names[0] != names[1]);
        System.out.println(names[1][2] == null);
        initialValues();
        check(-7);
        check(0);
        check(1);
        System.out.println(calls);
    }
}
