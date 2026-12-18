import java.io.InputStream;
import java.lang.invoke.*;

interface FirstDefault {
    default int value() { return 11; }
    default int unique() { return 12; }
}
interface SecondDefault {}
interface CombinedDefault extends FirstDefault, SecondDefault {}
interface ReversedDefault extends SecondDefault, FirstDefault {}
class ConflictBody implements CombinedDefault, ReversedDefault {
    public int value() { return 33; }
    public static Object create() { return new ConflictBody(); }
}
class PlainBody implements CombinedDefault {
    public static Object create() { return new PlainBody(); }
}

public class DefinedConflictProbe {
    static Class<?> define(MethodHandles.Lookup lookup, String name) throws Exception {
        try (InputStream in = DefinedConflictProbe.class.getResourceAsStream("/" + name + ".bin")) {
            return lookup.defineClass(in.readAllBytes());
        }
    }

    static void test(MethodHandles.Lookup lookup, Class<?> owner, Object receiver, String name) {
        test(lookup, owner, receiver, name, false);
        test(lookup, owner, receiver, name, true);
    }

    static void test(MethodHandles.Lookup lookup, Class<?> owner, Object receiver,
                     String name, boolean virtual) {
        String stage = "lookup";
        try {
            MethodType type = MethodType.methodType(int.class);
            MethodHandle handle;
            if (virtual) {
                handle = name.equals("value") ? lookup.findVirtual(owner, "value", type)
                    : lookup.findVirtual(owner, "unique", type);
            } else {
                handle = lookup.findSpecial(owner, name, type, lookup.lookupClass());
            }
            stage = "reveal";
            MethodHandleInfo info = lookup.revealDirect(handle);
            System.out.println(info.getDeclaringClass().getName() + "/" + info.getReferenceKind()
                + "/" + info.getModifiers() + "/" + info.getName() + "/" + info.getMethodType());
            stage = "reflect";
            System.out.println(info.reflectAs(java.lang.reflect.Method.class, lookup)
                .getDeclaringClass().getName());
            stage = "invoke";
            System.out.println((int)handle.invoke(receiver));
        } catch (Throwable error) {
            Throwable cause = error.getCause();
            System.out.println(stage + "/" + error.getClass().getName() + "/"
                + (cause == null ? "-" : cause.getClass().getName()));
        }
    }

    public static void main(String[] args) throws Exception {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        define(lookup, "FirstDefault");
        define(lookup, "SecondDefault");
        Class<?> combined = define(lookup, "CombinedDefault");
        Class<?> reversed = define(lookup, "ReversedDefault");
        Class<?> body = define(lookup, "ConflictBody");
        exercise(lookup, combined, reversed, body, define(lookup, "PlainBody"));
    }

    static void exercise(MethodHandles.Lookup lookup, Class<?> combined,
                         Class<?> reversed, Class<?> body, Class<?> plain) throws Exception {
        Object receiver = body.getMethod("create").invoke(null);
        MethodHandles.Lookup caller = MethodHandles.privateLookupIn(body, lookup);
        test(caller, combined, receiver, "value");
        test(caller, reversed, receiver, "value");
        test(caller, body, receiver, "value");
        test(caller, combined, receiver, "unique");
        test(caller, reversed, receiver, "unique");
        receiver = plain.getMethod("create").invoke(null);
        caller = MethodHandles.privateLookupIn(plain, lookup);
        test(caller, plain, receiver, "value");
        test(caller, combined, receiver, "value");
        test(caller, plain, receiver, "unique");
    }
}

class LinkedConflictProbe {
    public static void main(String[] args) throws Exception {
        DefinedConflictProbe.exercise(MethodHandles.lookup(), CombinedDefault.class,
            ReversedDefault.class, ConflictBody.class, PlainBody.class);
    }
}
