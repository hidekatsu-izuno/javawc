import java.lang.invoke.MethodHandles;

public final class LateFieldAotProbe {
    public static void main(String[] args) throws Exception {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        for (String name : new String[] {"LateFieldParent", "LateFieldInterface", "LateFieldTarget"}) {
            if (LateFieldAotProbe.class.getResource("/" + name + ".bin") != null) {
                lookup.defineClass(LateObjectAllocationProbe.bytes(name));
            }
        }
        LateFieldOperations.run();
    }
}
