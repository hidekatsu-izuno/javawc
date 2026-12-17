package agentappend;

public final class LateType {
    static { System.out.println("initialized " + LateType.class.getName()); }
    public static int compute(int value) { return value * 7 + 1; }
}
