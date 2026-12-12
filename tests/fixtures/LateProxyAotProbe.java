import java.lang.invoke.MethodHandles;

public final class LateProxyAotProbe {
    public static void main(String[] args) throws Exception {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        lookup.defineClass(LateObjectAllocationProbe.bytes("LateProxyLeft"));
        lookup.defineClass(LateObjectAllocationProbe.bytes("LateProxyRight"));
        LateProxyOperations.run();
    }
}
