public class TransformInput {
    public static final int DROP = 1;
    public static final int KEEP = 6;

    public static int choose(int value) {
        if (value > 0) return 2;
        return 3;
    }

    public static int arithmetic(int x) {
        int y = x + 13;
        y += 300;
        return y * 1000 + 70000;
    }

    public static int divide(int value) {
        try {
            return KEEP / value;
        } catch (ArithmeticException e) {
            return -1;
        }
    }
}
