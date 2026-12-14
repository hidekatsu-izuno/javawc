import static java.lang.invoke.ConstantBootstraps.explicitCast;

public class ConstantCastProbe {
    public static void main(String[] args) {
        for (Class<?> target : new Class<?>[]{byte.class, short.class, int.class, long.class,
                char.class, boolean.class, float.class, double.class}) {
            System.out.println(explicitCast(null, null, target, 321));
            System.out.println(explicitCast(null, null, target, null).equals(
                    explicitCast(null, null, target, 0)));
        }
        System.out.println(explicitCast(null, null, String.class, "x"));
        System.out.println(explicitCast(null, null, Runnable.class, 12));
        System.out.println(explicitCast(null, null, int.class, true));
        try { explicitCast(null, null, String.class, 3); }
        catch (ClassCastException e) { System.out.println("bad cast"); }
        try { explicitCast(null, null, void.class, null); }
        catch (ClassCastException e) { System.out.println(e.getMessage()); }
    }
}
