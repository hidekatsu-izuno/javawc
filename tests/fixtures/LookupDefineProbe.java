package lookup.fixture;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodHandles.Lookup;
import java.lang.reflect.Method;

public class LookupDefineProbe {
    static final class Anchor {}

    interface Action {
        void run() throws Exception;
    }

    private static void check(Action action, boolean message) {
        try {
            action.run();
            System.out.println("unexpected success");
        } catch (Throwable expected) {
            System.out.println(expected.getClass().getSimpleName() + (message ? "|" + expected.getMessage() : ""));
        }
    }

    private static byte[] data(String name) throws Exception {
        try (InputStream input = LookupDefineProbe.class.getResourceAsStream(name)) {
            return input.readAllBytes();
        }
    }

    public static void main(String[] args) throws Exception {
        Lookup lookup = MethodHandles.lookup();
        Lookup privateLookup = MethodHandles.privateLookupIn(Anchor.class, lookup);
        System.out.println((privateLookup.lookupClass() == Anchor.class) + "|" + privateLookup.lookupModes()
                + "|" + privateLookup);
        check(() -> MethodHandles.privateLookupIn(int.class, lookup), true);
        check(() -> MethodHandles.privateLookupIn(String[].class, lookup), true);
        check(() -> MethodHandles.privateLookupIn(Anchor.class, MethodHandles.publicLookup()), false);
        check(() -> MethodHandles.privateLookupIn(String.class, lookup), false);

        byte[] body = data("/lookup-body.bin");
        byte[] broken = data("/lookup-broken.bin");
        byte[] wrong = data("/lookup-wrong.bin");
        check(() -> MethodHandles.publicLookup().defineClass(body), true);
        check(() -> privateLookup.defineClass(wrong), true);
        Class<?> type = privateLookup.defineClass(body);
        System.out.println(type.getName() + "|" + type.getPackageName() + "|"
                + (type.getClassLoader() == Anchor.class.getClassLoader()) + "|"
                + (type.getModule() == Anchor.class.getModule()) + "|"
                + (type.getProtectionDomain() == Anchor.class.getProtectionDomain()));
        System.out.println(Class.forName(type.getName(), false, type.getClassLoader()) == type);
        System.out.println(type.getMethod("answer").invoke(null));
        check(() -> privateLookup.defineClass(body), false);
        Class<?> lazy = privateLookup.defineClass(broken);
        System.out.println(lazy.getName());
        check(() -> lazy.getMethod("answer").invoke(null), false);
        Method define = Lookup.class.getMethod("defineClass", byte[].class);
        System.out.println(define.getExceptionTypes()[0].getName());
    }
}
