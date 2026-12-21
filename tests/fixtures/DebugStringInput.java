public class DebugStringInput<T> implements Runnable {
    public static final String TEXT = "hi\n'!";
    public static final long NEGATIVE = -4294967297L;
    public static final double SCALE = 1.5;
    public static final String UNICODE = "文字列";
    private int count;
    private T value;
    public void run() { count++; }
    public String label() { return "count=" + count; }
    public T value(int index) throws java.io.IOException {
        index += 300;
        if (index == count) throw new java.io.IOException();
        return value;
    }
    public static long choose(long a, double b, int[] data) {
        return switch (data.length) {
            case 1 -> a;
            case 20 -> (long) b;
            default -> 0;
        };
    }
    public static int divide(int n) {
        try {
            return n > 0 ? 10 / n : -1;
        } catch (ArithmeticException ex) {
            return 0;
        }
    }
}
