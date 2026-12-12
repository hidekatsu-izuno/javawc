import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.lang.invoke.WrongMethodTypeException;

public class ArrayVarHandleExactProbe {
    public static void main(String[] args) {
        VarHandle normal = MethodHandles.arrayElementVarHandle(int[].class);
        VarHandle exact = normal.withInvokeExactBehavior();
        System.out.println(normal + " " + exact.hasInvokeExactBehavior());
        System.out.println(exact == exact.withInvokeExactBehavior());
        int[] cells = {12};
        exact.set(cells, 0, 17);
        System.out.println((int) exact.get(cells, 0));
        System.out.println(exact.compareAndSet(cells, 0, 17, 18));
        System.out.println((int) exact.compareAndExchange(cells, 0, 18, 19));
        for (int i = 0; i < 8; i++) {
            try {
                switch (i) {
                    case 0 -> exact.set((Object) cells, 0, 1);
                    case 1 -> exact.set(cells, (short) 0, 2);
                    case 2 -> exact.set(cells, 0, (byte) 3);
                    case 3 -> exact.compareAndExchange(cells, 0, 19, 20);
                    case 4 -> System.out.println(exact.compareAndSet(cells, 0, (short) 19, 20));
                    case 5 -> System.out.println((long) exact.compareAndExchange(cells, 0, 19, 20));
                    case 6 -> System.out.println((int) exact.getVolatile((Object) cells, 0));
                    default -> System.out.println((long) exact.get(cells, 0));
                }
                throw new AssertionError();
            } catch (WrongMethodTypeException expected) {
                System.out.println("rejected " + i);
            }
        }
        VarHandle adapted = exact.withInvokeBehavior();
        System.out.println((long) adapted.get((Object) cells, (byte) 0));
    }
}
