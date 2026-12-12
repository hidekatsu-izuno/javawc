import java.lang.invoke.MethodHandles;

public final class LateObjectAllocationAotProbe {
    private static Object create(int value) {
        return new LateObjectAllocationTarget(LateObjectAllocationProbe.argument(value < 0 ? value : value + 1),
                0x123456789L, 0.75f, -9.125, LateObjectAllocationProbe.MARKER);
    }

    public static void main(String[] args) throws Exception {
        Class<?> target = MethodHandles.lookup().defineClass(
                LateObjectAllocationProbe.bytes("LateObjectAllocationTarget"));
        System.out.println("defined:" + (Class.forName(target.getName(), false, target.getClassLoader()) == target));
        try {
            create(-1);
            throw new AssertionError("expected argument exception");
        } catch (IllegalArgumentException error) {
            System.out.println("same-error:" + (error == LateObjectAllocationProbe.ARGUMENT));
        }
        try {
            create(-2);
            throw new AssertionError("expected constructor exception");
        } catch (IllegalStateException error) {
            System.out.println("same-error:" + (error == LateObjectAllocationProbe.CONSTRUCTOR));
        }
        Object first = create(7);
        Object second = create(8);
        System.out.println("objects:" + (first != second) + ":" + (first.getClass() == target)
                + ":" + (second.getClass() == target) + ":" + LateObjectAllocationProbe.read(first)
                + ":" + LateObjectAllocationProbe.read(second));
        System.out.println("type:" + (LateObjectAllocationTarget.class == target) + ":"
                + (first instanceof LateObjectAllocationTarget)
                + ":" + (((LateObjectAllocationTarget) second) == second));
    }
}
