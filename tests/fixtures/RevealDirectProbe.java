import java.lang.invoke.*;
import java.lang.reflect.*;

public class RevealDirectProbe {
    public transient volatile int value;
    public static String shared;
    public RevealDirectProbe(int n) { value = n; }
    public int read() { return value; }
    private static void secret() {}
    public static void log(String... values) {}
    public interface Getter { int read(); }

    static void check(MethodHandle handle) throws Exception {
        MethodHandleInfo info = MethodHandles.lookup().revealDirect(handle);
        Member member = info.reflectAs(Member.class, MethodHandles.lookup());
        int kind = info.getReferenceKind();
        System.out.println(kind + "/" + info.getName() + "/" + info.getMethodType().toMethodDescriptorString()
                + "/" + info.isVarArgs() + "/" + (member.getDeclaringClass() == info.getDeclaringClass())
                + "/" + (member.getModifiers() == info.getModifiers()));
        System.out.println(MethodHandleInfo.referenceKindToString(kind));
        System.out.println(info.toString());
        System.out.println(MethodHandleInfo.toString(kind, info.getDeclaringClass(), info.getName(), info.getMethodType()));
    }

    public static void main(String[] args) throws Throwable {
        System.out.println(MethodHandleInfo.class.getField("REF_invokeSpecial").getInt(null));
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        Class<RevealDirectProbe> c = RevealDirectProbe.class;
        MethodType read = MethodType.methodType(int.class);
        check(lookup.findGetter(c, "value", int.class));
        check(lookup.findStaticGetter(c, "shared", String.class));
        check(lookup.findSetter(c, "value", int.class));
        check(lookup.findStaticSetter(c, "shared", String.class));
        check(lookup.findVirtual(c, "read", read));
        check(lookup.findStatic(c, "log", MethodType.methodType(void.class, String[].class)));
        check(lookup.findSpecial(c, "read", read, c));
        check(lookup.findConstructor(c, MethodType.methodType(void.class, int.class)));
        check(lookup.findVirtual(Getter.class, "read", read));
        MethodHandle secret = lookup.findStatic(c, "secret", MethodType.methodType(void.class));
        try {
            MethodHandles.publicLookup().revealDirect(secret);
            throw new AssertionError();
        } catch (IllegalArgumentException e) { System.out.println(e.getCause() instanceof IllegalAccessException); }
        try {
            lookup.revealDirect(secret).reflectAs(Method.class, MethodHandles.publicLookup());
            throw new AssertionError();
        } catch (IllegalArgumentException e) { System.out.println(e.getCause() instanceof IllegalAccessException); }
        try {
            lookup.revealDirect(MethodHandles.identity(int.class));
            throw new AssertionError();
        } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        for (int bad : new int[]{0, 10, -1, 257}) {
            try { System.out.println(MethodHandleInfo.referenceKindToString(bad)); }
            catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        }
    }
}
