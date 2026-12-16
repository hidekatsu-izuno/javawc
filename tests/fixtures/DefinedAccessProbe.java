package special;

import java.io.InputStream;
import java.lang.invoke.*;
import special.base.SpecialBase;

class LocalParent extends SpecialBase {
    protected int protectedLocal() { return 21; }
    int packageLocal() { return 22; }
    private int privateLocal() { return 23; }
    public int publicLocal() { return 24; }
}

public class DefinedAccessProbe extends LocalParent {
    int packageMember() { return 41; }
    protected int protectedMember() { return 42; }
    private int privateMember() { return 43; }

    static final class Loader extends ClassLoader {
        Class<?> define(byte[] bytes) { return defineClass(null, bytes, 0, bytes.length); }
    }

    public static class Child extends DefinedAccessProbe {
        public static Object create() { return new Child(); }
        public int protectedMember() { return 44; }
    }

    public static class Body extends LocalParent {
        public static Object create() { return new Body(); }
        public int protectedBase() { return 31; }
        public int protectedLocal() { return 32; }
        public int packageLocal() { return 33; }
    }

    static void check(MethodHandles.Lookup lookup, Object receiver, Class<?> owner, String name)
            throws Throwable {
        try {
            Class<?> caller = lookup.lookupClass();
            MethodHandle handle = lookup.findSpecial(owner, name, MethodType.methodType(int.class), caller);
            System.out.println(name + "/" + (int)handle.invoke(receiver) + "/"
                + (handle.type().parameterType(0) == caller) + "/"
                + lookup.revealDirect(handle).getDeclaringClass().getSimpleName());
        } catch (ReflectiveOperationException failure) {
            System.out.println(name + "/" + failure.getClass().getName());
        }
    }

    static void exercise(MethodHandles.Lookup lookup) throws Throwable {
        Object receiver = lookup.lookupClass().getMethod("create").invoke(null);
        check(lookup, receiver, LocalParent.class, "publicLocal");
        check(lookup, receiver, LocalParent.class, "protectedLocal");
        check(lookup, receiver, LocalParent.class, "packageLocal");
        check(lookup, receiver, LocalParent.class, "privateLocal");
        check(lookup, receiver, LocalParent.class, "protectedBase");
        check(lookup, receiver, LocalParent.class, "packageBase");
        check(lookup, receiver, SpecialBase.class, "protectedBase");
        check(lookup, receiver, SpecialBase.class, "packageBase");
        check(lookup, receiver, SpecialBase.class, "privateBase");
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        // The same archive search also serves ordinary linked callers.
        check(lookup, new DefinedAccessProbe(), LocalParent.class, "packageLocal");
        check(lookup, new DefinedAccessProbe(), SpecialBase.class, "protectedBase");
        try (InputStream in = DefinedAccessProbe.class.getResourceAsStream("/body.bin")) {
            byte[] bytes = in.readAllBytes();
            exercise(lookup.defineHiddenClass(bytes, true));
            exercise(MethodHandles.privateLookupIn(lookup.defineClass(bytes), lookup));
        }
        // Equal package names do not imply the same runtime package.
        try (InputStream in = DefinedAccessProbe.class.getResourceAsStream("/loader.bin")) {
            Class<?> child = new Loader().define(in.readAllBytes());
            MethodHandles.Lookup foreign = MethodHandles.privateLookupIn(child, lookup);
            Object receiver = child.getMethod("create").invoke(null);
            check(foreign, receiver, DefinedAccessProbe.class, "packageMember");
            check(foreign, receiver, DefinedAccessProbe.class, "protectedMember");
            check(foreign, receiver, DefinedAccessProbe.class, "privateMember");
        }
    }
}
