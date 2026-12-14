public class ArrayDimensionsProbe {
    static int calls;
    static int size(int n) { calls++; return n; }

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
        check(-7);
        check(0);
        check(1);
        System.out.println(calls);
    }
}
