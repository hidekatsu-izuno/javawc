package elimports;

public final class Deferred {
    static {
        System.out.println("initialized");
    }
    public static int value = 7;
}
