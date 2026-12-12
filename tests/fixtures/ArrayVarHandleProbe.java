import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;

public class ArrayVarHandleProbe {
    static void fails(Runnable action) {
        try {
            action.run();
            throw new AssertionError("expected exception");
        } catch (RuntimeException | LinkageError e) {
            Throwable cause = e.getCause();
            System.out.println(e.getClass().getName() + "/" +
                    (cause == null ? "-" : cause.getClass().getName()));
        }
    }

    static void element(Object array, Object value) {
        VarHandle handle = MethodHandles.arrayElementVarHandle(array.getClass());
        handle.set(array, Integer.valueOf(0), value);
        System.out.println(handle.varType().getName() + " " + handle.coordinateTypes()
                + " " + handle.get(array, (byte) 0));
    }

    public static void main(String[] args) {
        element(new boolean[1], true);
        element(new byte[1], (byte) -56);
        element(new short[1], (short) -12345);
        element(new char[1], '猫');
        element(new int[1], 3456789);
        element(new long[1], -9876543210L);
        element(new float[1], -1.25f);
        element(new double[1], 2.75);
        element(new String[1], "text");
        VarHandle ints = ArrayVariables.ints();
        System.out.println("same " + (ints == ArrayVariables.ints()));
        int[] values = {5, 6};
        ints.set(values, 1, (short) -5);
        System.out.println("changed " + values[1]);
        values[0] = 42;
        System.out.println((long) ints.get(values, 0));
        VarHandle rows = ArrayVariables.rows();
        int[][] matrix = {null};
        rows.set(matrix, 0, values);
        System.out.println(matrix[0] == values && (int[]) rows.get(matrix, 0) == values);
        VarHandle strings = MethodHandles.arrayElementVarHandle(String[].class);
        VarHandle objects = MethodHandles.arrayElementVarHandle(Object[].class);
        String[] words = {"abc"};
        objects.set(words, 0, "updated");
        System.out.println((String) strings.get(words, 0));
        strings.set(words, 0, (String) null);
        System.out.println(words[0] == null);
        fails(() -> objects.set(words, 0, new Object()));
        fails(() -> strings.set(words, 0, new Object()));
        fails(() -> ints.get((int[]) null, 0));
        fails(() -> ints.get(values, -1));
        fails(() -> ints.set(values, 2, 0));
        fails(() -> ints.get(words, 0));
        fails(() -> ints.get(values, 1L));
        fails(() -> ints.set(values, 0, 1L));
        fails(() -> ints.get(values));
        fails(() -> MethodHandles.arrayElementVarHandle(String.class));
        fails(() -> MethodHandles.arrayElementVarHandle(null));
        fails(() -> ArrayVariables.invalid());
        fails(() -> ArrayVariables.invalid());
        fails(() -> ArrayVariables.wrongResult());
    }
}

class ArrayVariables {
    static native VarHandle ints();
    static native VarHandle rows();
    static native VarHandle invalid();
    static native Object wrongResult();
}
