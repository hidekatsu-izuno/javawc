public final class LateFieldTarget extends LateFieldParent implements LateFieldInterface {
    static long own = 12L;
    private static int initialized;
    public byte small;
    public long wide;
    public float fraction;
    public double precise;
    public Object reference;

    static {
        initialized = 1;
        System.out.println("target-initialize:" + initialized);
    }

    public LateFieldTarget() {
        reference = LateObjectAllocationProbe.MARKER;
    }
}

interface LateFieldInterface {
    int INTERFACE_VALUE = initialize();

    static int initialize() {
        System.out.println("interface-initialize");
        return 13;
    }
}
