import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;

public final class ProxyResultErrorsProbe {
    public interface Values {
        boolean flag();
        byte narrow();
        char letter();
        short small();
        int count();
        long wide();
        float fraction();
        double precise();
        String text();
        int[] array();
    }

    static void check(Runnable call) {
        try {
            call.run();
            throw new AssertionError("invalid proxy return value accepted");
        } catch (ClassCastException | NullPointerException ex) {
            System.out.println(ex.getClass().getName() + ": " + ex.getMessage());
        }
    }

    public static void main(String[] args) {
        Object[] valid = {true, (byte) -1, 'é', (short) -3, 42, 1L << 40, 0.5f, 0.25d};
        int[] index = {0};
        Values good = (Values) Proxy.newProxyInstance(Values.class.getClassLoader(),
                new Class<?>[]{Values.class}, (p, m, a) -> valid[index[0]++]);
        if (!good.flag() || good.narrow() != -1 || good.letter() != 'é' || good.small() != -3
                || good.count() != 42 || good.wide() != (1L << 40)
                || good.fraction() != 0.5f || good.precise() != 0.25d) {
            throw new AssertionError("wrong unboxed value");
        }
        for (int i = 0; i < 2; i++) {
            Object value = i == 0 ? null : new Object();
            InvocationHandler handler = (proxy, method, arguments) -> value;
            Values v = (Values) Proxy.newProxyInstance(Values.class.getClassLoader(),
                    new Class<?>[]{Values.class}, handler);
            check(() -> v.flag());
            check(() -> v.narrow());
            check(() -> v.letter());
            check(() -> v.small());
            check(() -> v.count());
            check(() -> v.wide());
            check(() -> v.fraction());
            check(() -> v.precise());
            if (value == null) {
                if (v.text() != null || v.array() != null) throw new AssertionError();
            } else {
                check(() -> v.text());
                check(() -> v.array());
            }
        }
    }
}
