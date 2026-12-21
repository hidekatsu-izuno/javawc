import java.lang.constant.*;
import java.lang.constant.DirectMethodHandleDesc.Kind;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import static java.lang.constant.ConstantDescs.*;

public class SymbolicHandleProbe {
    public static int count;
    public int value;
    public SymbolicHandleProbe(int n) { value = n; }
    public int read() { return value; }
    public static int add(int i, int j) { return i+j; }

    static void show(DirectMethodHandleDesc d) {
        System.out.println(d);
        System.out.println(d.refKind() + ":" + d.isOwnerInterface() + ":" + d.lookupDescriptor()
            + ":" + d.invocationType().descriptorString());
        var copy = MethodHandleDesc.of(d.kind(), d.owner(), d.methodName(), d.lookupDescriptor());
        if (!d.equals(copy) || d.hashCode() != copy.hashCode()) throw new AssertionError();
    }

    public static void main(String[] args) throws Throwable {
        var owner = ClassDesc.of("SymbolicHandleProbe");
        for (Kind kind : Kind.values()) {
            if (kind.refKind <= 4) {
                show(MethodHandleDesc.ofField(kind, owner, "value", CD_int));
            } else if (kind == Kind.CONSTRUCTOR) {
                show(MethodHandleDesc.ofConstructor(owner, CD_int));
            } else {
                show(MethodHandleDesc.ofMethod(kind, owner, "read", MethodTypeDesc.of(CD_int)));
            }
        }
        try { MethodHandleDesc.ofMethod(Kind.GETTER, owner, "x", MethodTypeDesc.of(CD_int)); }
        catch (IllegalArgumentException e) { System.out.println("bad kind"); }
        try { MethodHandleDesc.ofField(Kind.GETTER, CD_int, "x", CD_int); }
        catch (IllegalArgumentException e) { System.out.println("bad owner"); }
        try { MethodHandleDesc.of(Kind.CONSTRUCTOR, owner, "_", "()I"); }
        catch (IllegalArgumentException e) { System.out.println("bad constructor"); }
        var lookup = MethodHandles.lookup();
        for (VarHandle handle : new VarHandle[] {
                lookup.findVarHandle(SymbolicHandleProbe.class, "value", int.class),
                lookup.findStaticVarHandle(SymbolicHandleProbe.class, "count", int.class),
                MethodHandles.arrayElementVarHandle(int[].class)}) {
            VarHandle.VarHandleDesc desc = handle.describeConstable().orElseThrow();
            System.out.println(desc + " " + desc.varType().descriptorString());
            VarHandle resolved = desc.resolveConstantDesc(lookup);
            System.out.println(resolved.varType() == handle.varType());
            System.out.println(resolved.coordinateTypes().equals(handle.coordinateTypes()));
        }
        System.out.println(MethodHandles.byteArrayViewVarHandle(int[].class,
                java.nio.ByteOrder.BIG_ENDIAN).describeConstable().isPresent());
        var constructor = MethodHandleDesc.ofConstructor(owner, CD_int).resolveConstantDesc(lookup);
        show((DirectMethodHandleDesc)constructor.describeConstable().orElseThrow());
        show((DirectMethodHandleDesc)lookup.findSetter(SymbolicHandleProbe.class, "value", int.class)
                .describeConstable().orElseThrow());
        show((DirectMethodHandleDesc)lookup.findStaticGetter(SymbolicHandleProbe.class, "count", int.class)
                .describeConstable().orElseThrow());
        show((DirectMethodHandleDesc)lookup.findStaticSetter(SymbolicHandleProbe.class, "count", int.class)
                .describeConstable().orElseThrow());
        var receiver = (SymbolicHandleProbe) constructor.invokeExact(21);
        var getter = MethodHandleDesc.ofField(Kind.GETTER, owner, "value", CD_int).resolveConstantDesc(lookup);
        var read = MethodHandleDesc.of(Kind.VIRTUAL, owner, "read", "()I").resolveConstantDesc(lookup);
        var add = MethodHandleDesc.of(Kind.STATIC, owner, "add", "(II)I").resolveConstantDesc(lookup);
        show((DirectMethodHandleDesc)getter.describeConstable().orElseThrow());
        show((DirectMethodHandleDesc)read.describeConstable().orElseThrow());
        show((DirectMethodHandleDesc)add.describeConstable().orElseThrow());
        System.out.println(read.bindTo(receiver).describeConstable().isPresent());
        System.out.println(MethodHandles.identity(int.class).describeConstable().isPresent());
        System.out.println((int)add.invokeExact((int)getter.invokeExact(receiver), (int)read.invokeExact(receiver)));
    }
}
