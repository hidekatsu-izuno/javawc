import java.lang.invoke.*;

public class CallSiteProbe extends ConstantCallSite {
    private static final MethodType TYPE = MethodType.methodType(String.class, String.class);

    CallSiteProbe(MethodHandle hook) throws Throwable {
        super(TYPE, hook);
    }

    public static MethodHandle create(CallSiteProbe site) {
        System.out.println(site.type().equals(TYPE));
        try {
            site.getTarget();
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println("initializing");
        }
        return MethodHandles.identity(String.class);
    }

    public static String decorate(String value) {
        return "[" + value + "]";
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle hook = lookup.findStatic(CallSiteProbe.class, "create",
                MethodType.methodType(MethodHandle.class, CallSiteProbe.class));
        CallSiteProbe fixed = new CallSiteProbe(hook);
        System.out.println(fixed.dynamicInvoker() == fixed.getTarget());
        System.out.println((String) fixed.dynamicInvoker().invokeExact("constant"));
        try {
            fixed.setTarget(fixed.getTarget());
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }

        MutableCallSite site = new MutableCallSite(fixed.getTarget());
        MethodHandle bound = site.dynamicInvoker().bindTo("bound");
        System.out.println((String) bound.invokeExact());
        site.setTarget(lookup.findStatic(CallSiteProbe.class, "decorate", TYPE));
        System.out.println((String) bound.invokeExact());
        try {
            MutableCallSite.syncAll(new MutableCallSite[] { site, null });
        } catch (NullPointerException expected) {
            System.out.println("null site");
        }
    }
}
