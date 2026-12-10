import java.io.IOException;

public class LegacyFrameProbe {
    public static void main(String[] args) {
        System.out.println("arrays=" + arrays(true) + "/" + arrays(false));
        System.out.println("catch=" + guarded(0) + "/" + guarded(1) + "/" + guarded(2));
        System.out.println("loop=" + loop(0) + "/" + loop(7));
        System.out.println("switch=" + select(1) + "/" + select(5) + "/" + select(18));
        System.out.println("stack=" + merge(true) + "/" + merge(false));
    }

    private static int arrays(boolean strings) {
        return (strings ? new String[2] : new Integer[7]).length;
    }

    private static String guarded(int mode) {
        try {
            if (mode == 1) throw new IOException("io");
            if (mode == 2) throw new IndexOutOfBoundsException("bounds");
            return "ok";
        } catch (IOException | IndexOutOfBoundsException error) {
            return error.getClass().getName() + "/" + error.getMessage();
        }
    }

    private static long loop(int remaining) {
        long sum = 0;
        for (int value = 1; value <= remaining; value++) {
            sum += value * 3L;
        }
        return sum;
    }

    private static int select(int value) {
        switch (value) {
            case 1: return 11;
            case 5: return 55;
            case 90: return 99;
            default: return -3;
        }
    }

    private static int merge(boolean left) {
        return left ? 1 : 2;
    }
}
