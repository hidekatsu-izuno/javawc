import java.lang.invoke.MethodHandles;

public final class LateInvocationAotProbe {
    public static void main(String[] args) throws Exception {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        for (String name : new String[] {"LateInvocationInterface", "LateInvocationMore",
                "LateInvocationParent", "LateInvocationTarget", "LateInvocationChild"}) {
            if (LateInvocationAotProbe.class.getResource("/" + name + ".bin") != null) {
                lookup.defineClass(LateObjectAllocationProbe.bytes(name));
            }
        }
        LateInvocationOperations.run();
    }
}
