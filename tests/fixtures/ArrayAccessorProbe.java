import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class ArrayAccessorProbe {
    interface Action { void run() throws Throwable; }

    static void failure(Action action) throws Throwable {
        try {
            action.run();
            throw new AssertionError();
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    static void element(Object array, Object value) throws Throwable {
        Class<?> type = array.getClass();
        MethodHandle get = MethodHandles.arrayElementGetter(type);
        MethodHandle set = MethodHandles.arrayElementSetter(type);
        System.out.println(get.type() + " " + set.type() + " "
                + (get == MethodHandles.arrayElementGetter(type)) + " "
                + (set == MethodHandles.arrayElementSetter(type)));
        set.invoke(array, (byte) 0, value);
        System.out.println(get.invokeWithArguments(array, 0));
    }

    public static void main(String[] args) throws Throwable {
        element(new boolean[1], true);
        element(new byte[1], (byte) -128);
        element(new char[1], 'A');
        element(new short[1], (short) -257);
        element(new int[1], 65537);
        element(new long[1], 9876543210L);
        element(new float[1], 1.25f);
        element(new double[1], -8.75);
        element(new String[1], "text");
        int[] numbers = {1, 2};
        MethodHandle get = MethodHandles.arrayElementGetter(int[].class);
        MethodHandle set = MethodHandles.arrayElementSetter(int[].class);
        set.invokeExact(numbers, 1, 71);
        System.out.println(numbers[1]);
        numbers[1] = 19;
        System.out.println((int) get.invokeExact(numbers, 1));
        System.out.println((long) get.invoke(numbers, (short) 1));
        MethodHandle bound = get.bindTo(numbers);
        System.out.println((int) bound.invokeExact(1));
        MethodHandle converted = get.asType(MethodType.methodType(long.class, Object.class, int.class));
        System.out.println((long) converted.invokeExact((Object) numbers, 1));
        String[][] rows = new String[1][];
        String[] row = {"before"};
        MethodHandles.arrayElementSetter(String[][].class).invokeExact(rows, 0, row);
        System.out.println((String[]) MethodHandles.arrayElementGetter(String[][].class)
                .invokeExact(rows, 0) == row);
        MethodHandle objects = MethodHandles.arrayElementSetter(Object[].class);
        objects.invoke(row, 0, "after");
        System.out.println(row[0]);
        failure(() -> objects.invoke(row, 0, new Object()));
        failure(() -> objects.invoke(row, 2, new Object()));
        failure(() -> get.invoke(numbers, -1));
        failure(() -> get.invoke((int[]) null, 0));
        failure(() -> get.invoke(row, 0));
        failure(() -> set.invoke(numbers, 0, 4L));
        failure(() -> get.invokeExact(numbers, 0));
        failure(() -> MethodHandles.arrayElementGetter(null));
        failure(() -> MethodHandles.arrayElementSetter(String.class));
    }
}
