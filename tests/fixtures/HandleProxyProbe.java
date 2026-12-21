import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import static java.lang.invoke.MethodHandleProxies.*;

public class HandleProxyProbe {
    public interface Step {
        int apply(int n);
        boolean equals(Object other);
        default int twice(int n) { return apply(apply(n)); }
    }
    public interface Overloads {
        int apply(int n);
        long apply(long n);
    }
    public interface Invalid { int a(int n); int b(int n); }
    interface Private { int apply(int n); }

    public static int inc(int n) {
        if (n < 0) throw new IllegalStateException("negative");
        return n + 1;
    }
    public static void main(String[] args) throws Throwable {
        MethodHandle plus = MethodHandles.lookup().findStatic(HandleProxyProbe.class, "inc",
                MethodType.methodType(int.class, int.class));
        Step step = asInterfaceInstance(Step.class, plus);
        System.out.println(step.apply(4));
        System.out.println(step.twice(5));
        System.out.println(step.equals(step));
        System.out.println(step.equals(plus));
        System.out.println(step.hashCode() == System.identityHashCode(step));
        System.out.println(step.toString().endsWith("@" + Integer.toHexString(step.hashCode())));
        System.out.println(isWrapperInstance(step));
        System.out.println(isWrapperInstance(null));
        System.out.println(isWrapperInstance(plus));
        System.out.println(wrapperInstanceType(step) == Step.class);
        System.out.println((int) wrapperInstanceTarget(step).invokeExact(6));
        try { step.apply(-1); } catch (IllegalStateException ex) { System.out.println(ex.getMessage()); }
        Overloads overloads = asInterfaceInstance(Overloads.class, MethodHandles.identity(Object.class));
        System.out.println(overloads.apply(42));
        System.out.println(overloads.apply(4000000000L));
        for (Class<?> type : new Class<?>[]{String.class, Private.class, Invalid.class, Runnable.class}) {
            try { asInterfaceInstance(type, plus); }
            catch (RuntimeException ex) { System.out.println(ex.getClass().getName()); }
        }
        try { wrapperInstanceType("text"); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getClass().getName()); }
    }
}
