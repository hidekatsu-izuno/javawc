import java.lang.reflect.Array;
import java.util.ArrayList;

public class ReflectArrayProbe {
    private static int initializations;

    public static class Payload {
        static {
            initializations++;
        }

        final int number;

        Payload(int number) {
            this.number = number;
        }
    }

    private static void dynamicArrays() {
        Object array = Array.newInstance(Payload.class, 3);
        Class<?> type = array.getClass();
        System.out.println(type.getName());
        System.out.println(type.getComponentType() == Payload.class);
        System.out.println(type == Array.newInstance(Payload.class, 0).getClass());
        System.out.println(initializations);
        System.out.println(array instanceof Cloneable);
        System.out.println(array instanceof java.io.Serializable);
        System.out.println(Object[].class.isInstance(array));
        Object[] entries = (Object[]) array;
        entries[0] = new Payload(3);
        Array.set(array, 1, new Payload(6));
        entries[2] = new Payload(9);
        System.out.println(initializations);
        System.out.println(((Payload) Array.get(array, 1)).number);

        System.arraycopy(entries, 0, entries, 1, 2);
        Object[] clone = entries.clone();
        System.out.println(clone.getClass() == type);
        System.out.println(clone != entries && clone[0] == entries[0]);
        System.out.println(((Payload) clone[1]).number + ((Payload) clone[2]).number);
        try {
            entries[0] = "wrong";
        } catch (ArrayStoreException error) {
            System.out.println("array store rejected");
        }
        try {
            Array.set(array, 0, "wrong");
        } catch (IllegalArgumentException error) {
            System.out.println(error.getMessage());
        }
        try {
            System.arraycopy(new Object[] {new Payload(7), "wrong"}, 0, array, 0, 2);
        } catch (ArrayStoreException error) {
            System.out.println(((Payload) entries[0]).number);
        }
        Object[] copy = new Object[3];
        System.arraycopy(entries, 0, copy, 0, 3);
        System.out.println(copy[0] == entries[0]);

        ArrayList<Payload> list = new ArrayList<>();
        list.add(new Payload(12));
        Object[] copied = list.toArray((Object[]) Array.newInstance(Payload.class, 0));
        System.out.println(copied.getClass() == type);
        System.out.println(((Payload) copied[0]).number);

        System.gc();
        System.out.println(type == array.getClass());
        System.out.println(((Payload) Array.get(array, 0)).number);
        Object nested = Array.newInstance(type, 2, 1);
        Object middle = Array.get(nested, 0);
        System.out.println(nested.getClass().getName());
        System.out.println(Array.getLength(middle));
        System.out.println(Array.get(middle, 0) == null);
        Class<?> maximum = Array.newInstance(Payload.class, new int[255]).getClass();
        int rank = 0;
        while (maximum.isArray()) {
            maximum = maximum.getComponentType();
            rank++;
        }
        System.out.println(rank);
        System.out.println(maximum == Payload.class);
    }

    private static void primitives() {
        int[][] matrix = (int[][]) Array.newInstance(int.class, 2, 3);
        Array.setByte(matrix[1], 2, (byte) -4);
        System.out.println(matrix[1][2]);
        Array.setShort(matrix[1], 1, (short) -7);
        System.out.println(Array.getLong(matrix[1], 1));
        System.out.println(Array.get(matrix[1], 1).getClass() == Integer.class);
        Array.set(matrix[0], 2, Character.valueOf('\uffff'));
        System.out.println(Array.getInt(matrix[0], 2));
        Array.setChar(matrix[0], 1, '\u0101');
        System.out.println(Array.getInt(matrix[0], 1));
        double[] doubles = (double[]) Array.newInstance(double.class, 1);
        Array.setFloat(doubles, 0, -0.0f);
        System.out.println(Double.doubleToRawLongBits(Array.getDouble(doubles, 0)));
        long[] longs = (long[]) Array.newInstance(long.class, 1);
        Array.setLong(longs, 0, Long.MAX_VALUE);
        System.out.println(Array.getLong(longs, 0));
        float[] floats = (float[]) Array.newInstance(float.class, 1);
        Array.setInt(floats, 0, 16777217);
        System.out.println(Float.floatToRawIntBits(Array.getFloat(floats, 0)));
        boolean[] booleans = (boolean[]) Array.newInstance(boolean.class, 1);
        Array.setBoolean(booleans, 0, true);
        System.out.println(Array.getBoolean(booleans, 0));
    }

    private static void expect(Runnable action) {
        try {
            action.run();
            System.out.println("unexpected success");
        } catch (RuntimeException error) {
            System.out.println(error.getClass().getName());
            System.out.println(error.getMessage());
        }
    }

    public static void main(String[] args) {
        dynamicArrays();
        primitives();
        expect(() -> Array.getLength("not an array"));
        expect(() -> Array.getInt(new Object[1], 0));
        expect(() -> Array.getInt(new double[0], 0));
        expect(() -> Array.getShort(new char[1], 0));
        expect(() -> Array.set(null, -1, null));
        expect(() -> Array.set(new int[1], 0, null));
        expect(() -> Array.newInstance(void.class, 0));
        expect(() -> Array.newInstance(void.class, -2));
        expect(() -> Array.newInstance(String.class, 0, -1));
        expect(() -> Array.newInstance(String.class, new int[0]));
        expect(() -> Array.newInstance(String.class, new int[256]));
    }
}
