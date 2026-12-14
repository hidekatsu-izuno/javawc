public class LocalSlotsProbe {
    static int calls;

    static Object produce(int i) {
        calls++;
        if (i == 3) throw new IllegalStateException("three");
        return Integer.valueOf(i);
    }

    static long run(int n) {
        long result = 0;
        Object last = null;
        for (int i = 0; i < n; i++) {
            Object previous = last;
            try {
                Object discarded = produce(i);
                int a = i + 1;
                result += a;
                int b = i + 2;
                result += b;
                long c = result << 33;
                result ^= c;
                Object first = produce(i + 10);
                result += (Integer) first;
                Object second = produce(i + 20);
                last = second;
            } catch (IllegalStateException ex) {
                System.out.println(ex.getMessage() + "/" + previous);
            } finally {
                System.out.println(i + "/" + last + "/" + result);
            }
        }
        return result;
    }

    static int divide(int input) {
        int a = input - 1;
        int b = a * 2;
        return 100 / b;
    }

    static int sum(int input) {
        int a = input + 1;
        int b = a * 2;
        int result = 0;
        for (int i = 0; i < b; ++i) result += i;
        return result;
    }

    static Object overwrite(int n) {
        Object result = produce(n);
        result = produce(n + 1);
        return result;
    }

    public static void main(String[] args) {
        System.out.println(sum(4));
        try {
            divide(1);
            throw new AssertionError();
        } catch (ArithmeticException e) {
            StackTraceElement site = e.getStackTrace()[0];
            System.out.println(site.getMethodName() + "/" + site.getLineNumber());
        }
        System.out.println(run(7));
        System.out.println(overwrite(7));
        try {
            overwrite(3);
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(calls);
    }
}
