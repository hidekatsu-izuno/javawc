public class LateFieldParent {
    public static int shared = 5;
    public int inherited;

    static {
        System.out.println("parent-initialize");
    }
}
