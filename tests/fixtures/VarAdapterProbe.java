import java.lang.invoke.*;
import java.util.List;
import static java.lang.invoke.MethodHandles.*;
import static java.lang.invoke.VarHandle.AccessMode.*;

public class VarAdapterProbe {
    static final class Key {
        Key(int i) throws Exception {}
    }

    static int checked(int x) throws IllegalArgumentException, Exception { return x; }
    static int unchecked(int x) throws RuntimeException, Error { return x; }
    static int mayFail(int offset, int x) throws Exception {
        if (x < 0) throw new Exception("checked");
        if (x == 0) throw new IllegalArgumentException("unchecked");
        if (x == 1) throw new AssertionError("error");
        return x - offset;
    }

    static int index(long x) { return (int)x - 1; }
    static int sum(int x, int y) { return x + y; }
    static int narrow(long x) { return (int)x; }
    static long widen(int x) { return x; }
    static int encode(int bias, long x) { return bias + (int)x; }
    static long decode(int bias, int x) { return x - bias; }

    static MethodHandle handle(String name, Class<?> result, Class<?>... args) throws Exception {
        return lookup().findStatic(VarAdapterProbe.class, name, MethodType.methodType(result, args));
    }

    public static void main(String[] args) throws Throwable {
        int[] data = {4, 8, 12};
        VarHandle array = arrayElementVarHandle(int[].class);
        Object[] bound = {1};
        VarHandle at = insertCoordinates(array, 1, bound);
        bound[0] = 2;
        System.out.println(at.accessModeType(GET));
        System.out.println((int) at.get(data));
        bound[0] = 1;
        System.out.println((int) at.get(data));
        at.set(data, 9);
        bound[0] = 2;
        System.out.println(data[1]);
        VarHandle drop = dropCoordinates(at, 0, String.class);
        System.out.println((int) drop.get("unused", data));
        VarHandle reverse = permuteCoordinates(array, List.of(int.class, int[].class), 1, 0);
        reverse.set(2, data, 33);
        System.out.println((int) reverse.toMethodHandle(GET).invokeExact(2, data));
        VarHandle filtered = filterCoordinates(array, 1, handle("index", int.class, long.class));
        System.out.println((int) filtered.get(data, 3L));
        VarHandle collected = collectCoordinates(array, 1, handle("sum", int.class, int.class, int.class));
        System.out.println((int) collected.get(data, 1, 1));
        VarHandle value = filterValue(at, handle("narrow", int.class, long.class),
                handle("widen", long.class, int.class));
        System.out.println(value.varType());
        System.out.println(value.isAccessModeSupported(GET_AND_ADD));
        System.out.println((long) value.get(data));
        System.out.println(value.compareAndSet(data, 9L, 17L));
        System.out.println((long) value.getAndSet(data, 25L));
        System.out.println(data[1]);
        VarHandle extra = filterValue(array, handle("encode", int.class, int.class, long.class),
                handle("decode", long.class, int.class, int.class));
        System.out.println(extra.coordinateTypes());
        extra.set(data, 0, 3, 40L);
        System.out.println(data[0]);
        System.out.println((long) extra.get(data, 0, 3));
        System.out.println((long) extra.compareAndExchange(data, 0, 3, 40L, 22L));
        System.out.println(data[0]);
        System.out.println((long) value.getAndAdd(data, 2L));
        System.out.println(data[1]);
        System.out.println(insertCoordinates(array.withInvokeExactBehavior(), 1, 0).hasInvokeExactBehavior());
        try { filterCoordinates(array, 1, (MethodHandle) null); }
        catch (NullPointerException expected) { System.out.println("null filter"); }
        try { long x = (long) at.withInvokeExactBehavior().get(data); }
        catch (WrongMethodTypeException expected) { System.out.println("exact"); }
        try { permuteCoordinates(array, List.of(int.class), 0, 0); }
        catch (IllegalArgumentException expected) { System.out.println("bad permutation"); }

        MethodHandle checked = handle("checked", int.class, int.class);
        MethodHandle unchecked = handle("unchecked", int.class, int.class);
        try { filterCoordinates(array, 1, checked); }
        catch (IllegalArgumentException expected) { System.out.println("checked coordinate"); }
        try { collectCoordinates(array, 1, checked); }
        catch (IllegalArgumentException expected) { System.out.println("checked collector"); }
        try { filterValue(array, checked, unchecked); }
        catch (IllegalArgumentException expected) { System.out.println("checked write"); }
        try { filterValue(array, unchecked, checked); }
        catch (IllegalArgumentException expected) { System.out.println("checked read"); }
        MethodHandle ctor = lookup().findConstructor(Key.class, MethodType.methodType(void.class, int.class));
        try { filterCoordinates(dropCoordinates(array, 0, Key.class), 0, ctor); }
        catch (IllegalArgumentException expected) { System.out.println("checked constructor"); }
        System.out.println((int) filterCoordinates(array, 1, unchecked).get(data, 0));

        MethodHandle boundFilter = insertArguments(handle("mayFail", int.class, int.class, int.class), 0, 2);
        VarHandle direct = filterCoordinates(array, 1, boundFilter);
        try { int x = (int) direct.get(data, -1); }
        catch (Exception expected) {
            System.out.println(expected.getClass().getName());
            System.out.println(expected.getMessage());
        }
        VarHandle guarded = collectCoordinates(array, 1, boundFilter);
        System.out.println((int) guarded.get(data, 2));
        try { int x = (int) guarded.get(data, -1); }
        catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
            System.out.println(expected.getCause().getMessage());
        }
        try { int x = (int) guarded.get(data, 0); }
        catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
        try { int x = (int) guarded.get(data, 1); }
        catch (AssertionError expected) { System.out.println(expected.getMessage()); }
        VarHandle guardedValue = filterValue(array, boundFilter, unchecked);
        try { guardedValue.set(data, 0, -1); }
        catch (IllegalStateException expected) { System.out.println(expected.getCause().getMessage()); }
    }
}
