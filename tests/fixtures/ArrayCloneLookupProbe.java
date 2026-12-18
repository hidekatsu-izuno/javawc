import java.lang.invoke.*;

public class ArrayCloneLookupProbe {
    public static void main(String[] args) throws Throwable {
        MethodType type = MethodType.methodType(Object.class);
        for (MethodHandles.Lookup lookup : new MethodHandles.Lookup[]{
                MethodHandles.lookup(), MethodHandles.publicLookup()}) {
            try {
                MethodHandle handle = lookup.findVirtual(int[].class, "clone", type);
                System.out.println(handle.type());
                int[] data = {3, 5};
                int[] copy = (int[]) (Object) handle.invokeExact(data);
                copy[0]++;
                System.out.println(data[0] + " " + copy[0]);
                MethodHandleInfo info = lookup.revealDirect(handle);
                System.out.println(info + " " + info.getModifiers());
                System.out.println(info.reflectAs(java.lang.reflect.Method.class, lookup));
            } catch (ReflectiveOperationException | RuntimeException ex) {
                System.out.println(ex.getClass().getName());
            }
        }
        try {
            MethodHandle clone = MethodHandles.publicLookup().findVirtual(String[][].class, "clone", type);
            String[][] value = {{"example"}};
            String[][] result = (String[][]) (Object) clone.invokeExact(value);
            System.out.println(result != value && result[0] == value[0]);
        } catch (ReflectiveOperationException ex) {
            System.out.println(ex.getClass().getName());
        }
        try {
            MethodHandles.publicLookup().findVirtual(Object.class, "clone", type);
            System.out.println("unexpected public access");
        } catch (IllegalAccessException denied) {
            System.out.println("protected");
        }
        try {
            MethodHandles.lookup().findVirtual(int[].class, "clone", MethodType.methodType(int[].class));
        } catch (ReflectiveOperationException ex) {
            System.out.println(ex.getClass().getName());
        }
    }
}
