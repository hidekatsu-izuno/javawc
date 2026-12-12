import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import static java.lang.invoke.MethodHandles.*;
import static java.lang.invoke.MethodType.methodType;

public class HandleExceptionProbe {
    static final IllegalArgumentException failure = new IllegalArgumentException("bad");
    static final IllegalStateException other = new IllegalStateException("other");
    static int calls;
    public static int run(int n, String label) {
        if (n < 0) throw failure;
        if (n == 0) throw other;
        return n + label.length();
    }
    public static int recover(RuntimeException error, int n) {
        calls++;
        if (n == -2) throw other;
        return (error == failure ? 100 : 200) + n;
    }
    public static int fallback(Throwable error) { return error == other ? 77 : 88; }
    public static void report(Throwable error) { System.out.println(error == failure); }
    public static int badPrefix(Throwable error, long n) { return 0; }

    static MethodHandle find(String name, Class<?> result, Class<?>... params) throws Exception {
        return lookup().findStatic(HandleExceptionProbe.class, name, methodType(result, params));
    }
    @SuppressWarnings({"rawtypes", "unchecked"})
    static void reject(MethodHandle target, Class type, MethodHandle handler) {
        try {
            catchException(target, type, handler);
            System.out.println("accepted");
        } catch (IllegalArgumentException | ClassCastException | NullPointerException expected) {
            System.out.println(expected.getClass().getName());
        }
    }
    public static void main(String[] args) throws Throwable {
        MethodHandle run = find("run", int.class, int.class, String.class);
        MethodHandle recover = find("recover", int.class, RuntimeException.class, int.class);
        MethodHandle fallback = find("fallback", int.class, Throwable.class);
        MethodHandle report = find("report", void.class, Throwable.class);
        MethodHandle wrapped = catchException(run, IllegalArgumentException.class, recover);
        System.out.println(wrapped.type() == run.type());
        System.out.println((int) wrapped.invokeExact(2, "abc"));
        System.out.println((int) wrapped.invokeExact(-1, "abc"));
        for (int n : new int[] {0, -2}) {
            try {
                System.out.println((int) wrapped.invokeExact(n, "abc"));
            } catch (IllegalStateException e) {
                System.out.println(e == other);
            }
        }
        MethodHandle nested = catchException(wrapped, Exception.class, fallback);
        System.out.println((int) nested.invokeExact(-2, "abc"));
        System.out.println((int) nested.invokeExact(0, "abc"));
        System.out.println(calls);
        MethodHandle raise = throwException(int.class, IllegalArgumentException.class);
        System.out.println((int) catchException(raise, RuntimeException.class, fallback).invokeExact(failure));
        try {
            System.out.println((int) raise.invokeExact((IllegalArgumentException) null));
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
        MethodHandle failVoid = throwException(void.class, RuntimeException.class);
        catchException(failVoid, Throwable.class, report).invokeExact((RuntimeException) failure);
        MethodHandle bound = throwException(String.class, IllegalArgumentException.class).bindTo(failure);
        try {
            System.out.println((String) bound.invokeExact());
        } catch (IllegalArgumentException e) {
            System.out.println(e == failure);
        }
        reject(run, Throwable.class, recover);
        reject(run, Exception.class, report);
        reject(run, Exception.class, find("badPrefix", int.class, Throwable.class, long.class));
        reject(run, Exception.class, constant(int.class, 5));
        reject(run, String.class, fallback);
        reject(constant(Object.class, null), String.class, identity(Object.class));
        reject(run, null, fallback);
    }
}
