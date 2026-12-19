import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.runtime.SwitchBootstraps;

public class SwitchBootstrapProbe {
    enum Color { RED, GREEN, BLUE }

    public static void main(String[] args) throws Throwable {
        var lookup = MethodHandles.lookup();
        var type = MethodType.methodType(int.class, Object.class, int.class);
        Object[] labels = {"red", String.class, 65, Number.class};
        MethodHandle target = SwitchBootstraps.typeSwitch(lookup, "match", type, labels).dynamicInvoker();
        labels[0] = "changed";
        System.out.println((int)target.invokeExact((Object)"red", 0));
        System.out.println((int)target.invokeExact((Object)"red", 1));
        System.out.println((int)target.invokeExact((Object)Long.valueOf(65), 0));
        System.out.println((int)target.invokeExact((Object)Character.valueOf('A'), 0));
        System.out.println((int)target.invokeExact((Object)Integer.valueOf(55), 0));
        System.out.println((int)target.invokeExact((Object)null, 0));
        System.out.println((int)target.invokeExact((Object)"red", 4));
        try {
            System.out.println((int)target.invokeExact((Object)"red", -1));
        } catch (IndexOutOfBoundsException expected) { System.out.println("bounds"); }
        var enumType = MethodType.methodType(int.class, Color.class, int.class);
        var colors = SwitchBootstraps.enumSwitch(lookup, "match", enumType, "BLUE", "RED", Color.class).getTarget();
        System.out.println((int)colors.invokeExact(Color.RED, 0));
        System.out.println((int)colors.invokeExact(Color.RED, 2));
        System.out.println((int)colors.invokeExact(Color.BLUE, 0));
        System.out.println((int)colors.invokeExact((Color)null, 1));
        try {
            SwitchBootstraps.typeSwitch(lookup, "match", type, new Object());
        } catch (IllegalArgumentException expected) { System.out.println("label"); }
        try {
            SwitchBootstraps.enumSwitch(lookup, "match", type, "RED");
        } catch (IllegalArgumentException expected) { System.out.println("selector"); }
    }
}
