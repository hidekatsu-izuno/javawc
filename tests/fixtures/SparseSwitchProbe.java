public class SparseSwitchProbe {
    static int dispatch(int x) {
        switch (x) {
            case Integer.MIN_VALUE:
            case Integer.MAX_VALUE: return 1000;
            case 0: return -1;
            // GENERATED_SPARSE_CASES
            default: return 777;
        }
    }
    static int small(int x) {
        switch (x) {
            case Integer.MIN_VALUE: return 5;
            case -10007: return 4;
            case -1:
            case 0: return 3;
            case 1: return 7;
            case 10007: return 9;
            case 20014: return 12;
            case 30021: return 42;
            case Integer.MAX_VALUE: return 77;
            default: return -1;
        }
    }
    public static void main(String[] args) {
        int[] keys = new int[515];
        keys[0] = Integer.MIN_VALUE;
        keys[1] = Integer.MAX_VALUE;
        for (int i = 1; i <= 512; i++) keys[i + 2] = i * 10007;
        long sum = 0;
        for (int k : keys) {
            sum = 31 * sum + small(k);
            sum = 31 * sum + small(-k);
            sum = 31 * sum + small(k + 1);
            sum = 31 * sum + small(k - 1);
            sum = 31 * sum + dispatch(k);
            sum = 31 * sum + dispatch(k - 1);
            sum = 31 * sum + dispatch(k + 1);
        }
        int state = 42;
        for (int i = 0; i < 4096; i++) {
            state = state * 1664525 + 1013904223;
            sum = 31 * sum + dispatch(state);
        }
        System.out.println(sum);
    }
}
