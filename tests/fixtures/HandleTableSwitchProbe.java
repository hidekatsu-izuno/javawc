import java.lang.invoke.*;

public class HandleTableSwitchProbe {
    static String fallback(int index, long value) {
        return index + " default " + value;
    }

    static String first(int index, long value) {
        return index + " first " + value;
    }

    static String second(int index, long value) {
        if (value == 0) throw new IllegalStateException("second");
        return index + " second " + value;
    }

    static void invalid(MethodHandle fallback, MethodHandle... cases) {
        try {
            MethodHandles.tableSwitch(fallback, cases);
            throw new AssertionError();
        } catch (NullPointerException | IllegalArgumentException expected) {
            System.out.println(expected.getClass().getName());
        }
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodType type = MethodType.methodType(String.class, int.class, long.class);
        MethodHandle fallback = lookup.findStatic(HandleTableSwitchProbe.class, "fallback", type);
        MethodHandle first = lookup.findStatic(HandleTableSwitchProbe.class, "first", type);
        MethodHandle second = lookup.findStatic(HandleTableSwitchProbe.class, "second", type);
        SwitchPoint point = new SwitchPoint();
        MethodHandle[] cases = { point.guardWithTest(first, second), second };
        MethodHandle select = MethodHandles.tableSwitch(fallback, cases);
        cases[0] = null;
        cases[1] = first;
        for (int index : new int[]{Integer.MIN_VALUE, -2, -1, 0, 1, 2, Integer.MAX_VALUE}) {
            System.out.println((String) select.invokeExact(index, 5000000000L));
        }
        try {
            System.out.println((String) select.invokeExact(1, 0L));
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
        SwitchPoint.invalidateAll(new SwitchPoint[]{point});
        System.out.println((String) select.invokeExact(0, 17L));
        System.out.println((String) select.invoke((byte) 1, 42));
        MethodHandle bound = MethodHandles.insertArguments(select, 0, 1);
        System.out.println((String) bound.invokeExact(81L));
        invalid(null, first);
        invalid(first, (MethodHandle[]) null);
        invalid(first, first, null);
        invalid(first);
        invalid(first, MethodHandles.identity(int.class));
        invalid(MethodHandles.identity(long.class), first);
        invalid(MethodHandles.constant(String.class, "no index"), first);
    }
}
