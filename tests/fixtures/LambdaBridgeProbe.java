package evolution;

import java.lang.reflect.Method;

public class LambdaBridgeProbe {
    interface Wide { Object get(); }
    interface Narrow { String get(); }
    public static void main(String[] args) throws Exception {
        Wide both = (Narrow & Wide) () -> "bridge";
        System.out.println(both.get());
        System.out.println(((Narrow) both).get());
        Class<?> type = both.getClass();
        for (Class<?> result : new Class<?>[] {String.class, Object.class}) {
            for (Method m : type.getDeclaredMethods()) {
                if (m.getReturnType() == result) {
                    System.out.println(m.getName() + " " + result.getName() + " " + m.getModifiers()
                            + " " + m.isBridge() + " " + m.isSynthetic());
                }
            }
        }
    }
}
