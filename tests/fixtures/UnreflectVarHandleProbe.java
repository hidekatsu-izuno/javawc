import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.lang.reflect.Field;

public class UnreflectVarHandleProbe {
    private long value = 13;
    public static String shared = "start";
    public static void main(String[] args) throws Throwable {
        Field field = UnreflectVarHandleProbe.class.getDeclaredField("value");
        field.setAccessible(true);
        try {
            MethodHandles.publicLookup().unreflectVarHandle(field);
        } catch (IllegalAccessException expected) { System.out.println("lookup access"); }
        VarHandle handle = MethodHandles.lookup().unreflectVarHandle(field);
        field.setAccessible(false);
        UnreflectVarHandleProbe target = new UnreflectVarHandleProbe();
        System.out.println((long) handle.get(target));
        handle.set(target, 29L);
        System.out.println(target.value);
        VarHandle shared = MethodHandles.publicLookup().unreflectVarHandle(
                UnreflectVarHandleProbe.class.getField("shared"));
        System.out.println((String) shared.get());
        shared.set("after");
        System.out.println(UnreflectVarHandleProbe.shared);
    }
}
