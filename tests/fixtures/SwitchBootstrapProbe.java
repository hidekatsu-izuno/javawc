import java.lang.invoke.MethodHandle;
import java.lang.constant.ClassDesc;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.runtime.SwitchBootstraps;

public class SwitchBootstrapProbe {
    enum Color { RED, GREEN, BLUE }
    enum Signal { RED { @Override public String toString() { return "stop"; } }, GREEN }

    static void runColor(MethodHandle target, Color value, int restart) throws Throwable {
        try {
            System.out.println((int)target.invokeExact(value, restart));
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("bounds");
        }
    }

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
        runColor(colors, null, -1);
        var empty = SwitchBootstraps.enumSwitch(lookup, "match", enumType).getTarget();
        runColor(empty, null, 1);
        runColor(empty, Color.RED, 0);
        Object[] names = {"REMOVED", "BLUE", "RED", "BLUE"};
        var constants = SwitchBootstraps.enumSwitch(lookup, "match", enumType, names).getTarget();
        names[1] = "GREEN";
        runColor(constants, null, -1);
        runColor(constants, null, 5);
        runColor(constants, Color.BLUE, 2);
        runColor(constants, Color.BLUE, 0);
        runColor(constants, Color.RED, 0);
        runColor(constants, Color.GREEN, 0);
        runColor(constants, Color.BLUE, 0);
        runColor(constants, Color.BLUE, 4);
        runColor(constants, Color.RED, 5);
        try {
            SwitchBootstraps.enumSwitch(lookup, "match", enumType, "not/a/name");
            System.out.println("accepted invalid name");
        } catch (IllegalArgumentException expected) { System.out.println("name"); }
        try {
            Object[] typed = new String[]{"BLUE"};
            SwitchBootstraps.enumSwitch(lookup, "match", enumType, typed);
            System.out.println("typed");
        } catch (ArrayStoreException expected) { System.out.println("store"); }
        try {
            SwitchBootstraps.typeSwitch(lookup, "match", MethodType.methodType(int.class));
        } catch (RuntimeException expected) { System.out.println(expected.getClass().getName()); }
        try {
            SwitchBootstraps.typeSwitch(lookup, "match", MethodType.methodType(int.class, int.class, int.class), 1);
            System.out.println("primitive");
        } catch (IllegalArgumentException expected) { System.out.println("primitive rejected"); }
        var red = Signal.RED.describeConstable().orElseThrow();
        var missing = Enum.EnumDesc.of(ClassDesc.of("missing.Signal"), "RED");
        var removed = Enum.EnumDesc.of(red.constantType(), "REMOVED");
        Object[] qualified = {missing, removed, red, Color.RED.describeConstable().get(), red, Enum.class};
        var match = SwitchBootstraps.typeSwitch(lookup, "match", type, qualified).getTarget();
        qualified[2] = "changed";
        System.out.println((int)match.invokeExact((Object)"RED", 0));
        System.out.println((int)match.invokeExact((Object)Color.RED, 0));
        System.out.println((int)match.invokeExact((Object)Signal.GREEN, 0));
        System.out.println((int)match.invokeExact((Object)Signal.RED, 0));
        System.out.println((int)match.invokeExact((Object)Signal.RED, 3));
        System.out.println((int)match.invokeExact((Object)Signal.RED, 0));
        System.out.println((int)match.invokeExact((Object)null, 0));
        System.out.println((int)match.invokeExact((Object)Signal.RED, qualified.length));
        try {
            SwitchBootstraps.typeSwitch(lookup, "match", type, new Object());
        } catch (IllegalArgumentException expected) { System.out.println("label"); }
        try {
            SwitchBootstraps.enumSwitch(lookup, "match", type, "RED");
        } catch (IllegalArgumentException expected) { System.out.println("selector"); }
    }
}
