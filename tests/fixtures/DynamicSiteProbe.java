import java.lang.constant.*;
import java.lang.invoke.*;
import java.util.*;
import static java.lang.constant.ConstantDescs.*;
import static java.lang.constant.DirectMethodHandleDesc.Kind.STATIC;

public class DynamicSiteProbe {
    static final MethodTypeDesc TYPE = MethodTypeDesc.of(CD_String);
    static final ClassDesc OWNER = ClassDesc.of("DynamicSiteProbe");
    static final MethodHandles.Lookup LOOKUP = MethodHandles.lookup();
    static int calls;

    public static CallSite link(MethodHandles.Lookup lookup, String name, MethodType type,
                                Object arg, int number) {
        System.out.println("link " + (++calls) + " " + (lookup == LOOKUP) + " " + name
                + " " + type + " " + arg + " " + number);
        if (number == 0) throw new IllegalStateException("bootstrap");
        return new ConstantCallSite(MethodHandles.constant(String.class, name + number));
    }
    public static CallSite zero(MethodHandles.Lookup lookup, String name, MethodType type) {
        return new ConstantCallSite(MethodHandles.constant(String.class, name));
    }
    private static Object bad(MethodHandles.Lookup lookup, String name, MethodType type) {
        return "wrong result";
    }

    interface Action { void run() throws Throwable; }
    static void check(Action action) {
        try { action.run(); System.out.println("accepted"); }
        catch (Throwable e) { System.out.println(e.getClass().getName()); }
    }
    static DirectMethodHandleDesc handle(String name, ClassDesc result, ClassDesc... extra) {
        ClassDesc[] types = new ClassDesc[3 + extra.length];
        types[0] = CD_MethodHandles_Lookup;
        types[1] = CD_String;
        types[2] = CD_MethodType;
        System.arraycopy(extra, 0, types, 3, extra.length);
        return MethodHandleDesc.ofMethod(STATIC, OWNER, name, MethodTypeDesc.of(result, types));
    }

    static int twice(int n) { return 2 * n; }

    static void adaptations() throws Throwable {
        MethodHandleDesc h = MethodHandleDesc.ofMethod(STATIC, OWNER, "twice",
                MethodTypeDesc.of(CD_int, CD_int));
        MethodTypeDesc type = MethodTypeDesc.of(CD_long, CD_byte);
        MethodHandleDesc a = h.asType(type);
        System.out.println(h.asType(h.invocationType()) == h);
        System.out.println(a + " " + a.invocationType().equals(type));
        DynamicConstantDesc<?> d = (DynamicConstantDesc<?>) a;
        System.out.println(d.constantName() + " " + d.constantType().equals(CD_MethodHandle)
                + " " + d.bootstrapMethod().equals(BSM_INVOKE));
        ConstantDesc[] operands = d.bootstrapArgs();
        System.out.println(operands[0] + " " + (operands[1] == h) + " " + (operands[2] == type));
        operands[1] = CD_int;
        System.out.println((d.bootstrapArgs()[1] == h) + " " + (d.bootstrapArgsList().get(1) == h));
        MethodHandleDesc b = h.asType(type);
        System.out.println(a.equals(b) + " " + (a.hashCode() == b.hashCode()) + " "
                + a.equals(h.asType(TYPE)) + " " + a.equals(NULL));
        System.out.println((long) ((MethodHandle) a.resolveConstantDesc(LOOKUP)).invokeExact((byte) 6));
        MethodHandle chained = (MethodHandle) ((ConstantDesc) a.asType(
                MethodTypeDesc.of(CD_double, CD_byte))).resolveConstantDesc(LOOKUP);
        System.out.println((double) chained.invokeExact((byte) 4));
        check(() -> h.asType(null));
        MethodHandleDesc invalid = h.asType(TYPE);
        check(() -> invalid.resolveConstantDesc(LOOKUP));
    }

    public static void main(String[] args) throws Throwable {
        adaptations();
        DirectMethodHandleDesc fn = ofCallsiteBootstrap(OWNER, "link", CD_CallSite, CD_Object, CD_int);
        System.out.println(fn.equals(handle("link", CD_CallSite, CD_Object, CD_int)));
        System.out.println(ofConstantBootstrap(OWNER, "create", CD_String, CD_int).lookupDescriptor());
        ConstantDesc[] inputs = {CD_String, 5};
        DynamicCallSiteDesc site = DynamicCallSiteDesc.of(fn, "test", TYPE, inputs);
        inputs[0] = "changed";
        site.bootstrapArgs()[0] = "also changed";
        DynamicCallSiteDesc copy = site.withArgs(CD_String, 5);
        System.out.println(site);
        System.out.println(site.equals(copy) + ":" + (site.hashCode() == copy.hashCode()) + ":"
                + site.equals(site.withArgs("x", 5)) + ":" + site.equals(null));
        DynamicCallSiteDesc zero = DynamicCallSiteDesc.of(handle("zero", CD_CallSite), TYPE);
        System.out.println(zero);
        System.out.println(zero.withNameAndType("renamed", TYPE));
        check(() -> site.withNameAndType("", TYPE));
        check(() -> site.withNameAndType("a/b", TYPE));
        check(() -> site.withArgs(CD_int, null));
        System.out.println((String) site.resolveCallSiteDesc(LOOKUP).dynamicInvoker().invokeExact());
        System.out.println((String) copy.withNameAndType("next", TYPE)
                .resolveCallSiteDesc(LOOKUP).getTarget().invokeExact());
        System.out.println((String) zero.resolveCallSiteDesc(LOOKUP).getTarget().invokeExact());
        check(() -> site.withArgs("x", 0).resolveCallSiteDesc(LOOKUP));
        check(() -> site.resolveCallSiteDesc(null));
        check(() -> DynamicCallSiteDesc.of(handle("missing", CD_CallSite), TYPE).resolveCallSiteDesc(LOOKUP));
        DynamicCallSiteDesc bad = DynamicCallSiteDesc.of(handle("bad", CD_Object), TYPE);
        check(() -> bad.resolveCallSiteDesc(LOOKUP));
        check(() -> bad.resolveCallSiteDesc(MethodHandles.publicLookup()));
    }
}
