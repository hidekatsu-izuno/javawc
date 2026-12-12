public final class LateObjectAllocationTarget {
    static {
        System.out.println("initialize");
    }

    public final int value;

    LateObjectAllocationTarget(int value, long wide, float fraction, double precise, Object marker) {
        System.out.println("constructor:" + value + ":" + (wide == 0x123456789L)
                + ":" + (fraction == 0.75f) + ":" + (precise == -9.125)
                + ":" + (marker == LateObjectAllocationProbe.MARKER));
        if (value == -2) throw LateObjectAllocationProbe.CONSTRUCTOR;
        this.value = value;
    }
}
