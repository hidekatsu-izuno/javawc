import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;

public class ArrayConstructionHandleProbe {
    static class Item {
        static { System.out.println("initialized"); }
    }
    public static void main(String[] args) throws Throwable {
        for (Class<?> c : new Class<?>[]{int[].class, long[].class, String[][].class, Item[].class}) {
            MethodHandle create = MethodHandles.arrayConstructor(c);
            MethodHandle length = MethodHandles.arrayLength(c);
            Object array = create.invoke((byte) 4);
            System.out.println(create.type() + " " + length.type() + " "
                    + (create == MethodHandles.arrayConstructor(c)) + " "
                    + (length == MethodHandles.arrayLength(c)));
            System.out.println((array.getClass() == c) + " " + length.invokeWithArguments(array));
        }
        MethodHandle create = MethodHandles.arrayConstructor(String[][].class);
        MethodHandle length = MethodHandles.arrayLength(String[][].class);
        String[][] matrix = (String[][]) create.invokeExact(3);
        System.out.println((int) length.invokeExact(matrix));
        System.out.println(matrix[0] == null);
        try { create.invoke(-5); } catch (NegativeArraySizeException e) { System.out.println("negative"); }
        try { length.invoke((String[][]) null); } catch (NullPointerException e) { System.out.println("null"); }
        try { length.invoke(new String[0]); } catch (ClassCastException e) { System.out.println("cast"); }
        try { MethodHandles.arrayConstructor(String.class); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { MethodHandles.arrayLength(int.class); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }
}
