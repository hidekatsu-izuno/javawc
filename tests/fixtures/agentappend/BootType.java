package agentappend;

public final class BootType {
    static { System.out.println("initialized " + BootType.class.getName()); }
    public static int compute(int value) { return value * 5 - 1; }
}
