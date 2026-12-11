package hiddencheck;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodHandles.Lookup;
import java.lang.invoke.MethodHandles.Lookup.ClassOption;
import java.lang.reflect.InvocationTargetException;

public final class HiddenClassProbe {
    private static int secret = 37;
    public static int initializations;

    public static final class Body {
        static {
            initializations++;
        }

        public static int readPrivate() {
            return secret;
        }

        public static Class<?> self() {
            return new Body().getClass();
        }

        public static Class<?> selfArray() {
            return new Body[1].getClass().getComponentType();
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] body;
        try (InputStream input = HiddenClassProbe.class.getResourceAsStream("/hidden-body.bin")) {
            body = input.readAllBytes();
        }
        Lookup lookup = MethodHandles.lookup();
        Lookup nestmate = lookup.defineHiddenClass(body, false, ClassOption.NESTMATE);
        Class<?> hidden = nestmate.lookupClass();
        System.out.println("lazy:" + initializations);
        Lookup isolated = lookup.defineHiddenClass(body, true, ClassOption.STRONG);
        Class<?> strong = isolated.lookupClass();
        System.out.println("eager:" + initializations);
        System.out.println("identity:" + (hidden != strong) + ":" + (hidden != Body.class)
                + ":" + !hidden.getName().equals(strong.getName())
                + ":" + (Class.forName(Body.class.getName()) == Body.class));
        System.out.println("metadata:" + hidden.isHidden()
                + ":" + hidden.getName().startsWith(Body.class.getName() + "/")
                + ":" + (hidden.getCanonicalName() == null)
                + ":" + hidden.getPackageName().equals("hiddencheck")
                + ":" + (hidden.getClassLoader() == Body.class.getClassLoader())
                + ":" + (hidden.getModule() == Body.class.getModule())
                + ":" + (hidden.getProtectionDomain() == Body.class.getProtectionDomain())
                + ":" + nestmate.hasFullPrivilegeAccess() + ":" + nestmate.lookupModes());
        System.out.println("hidden member:" + (hidden.getNestHost() == HiddenClassProbe.class)
                + ":" + hidden.isNestmateOf(Body.class) + ":" + hidden.getNestMembers().length
                + ":" + (strong.getNestHost() == strong)
                + ":" + (strong.getNestMembers()[0] == strong));
        try {
            hidden.getSimpleName();
            throw new AssertionError("Hidden member matched the outer class's InnerClasses attribute");
        } catch (IncompatibleClassChangeError expected) {
            System.out.println("inconsistent InnerClasses rejected");
        }
        try {
            Class.forName(hidden.getName());
            throw new AssertionError("Hidden class found by Class.forName");
        } catch (ClassNotFoundException expected) {
            System.out.println("not found by Class.forName");
        }
        try {
            strong.getClassLoader().loadClass(strong.getName());
            throw new AssertionError("Strong hidden class found by its loader");
        } catch (ClassNotFoundException expected) {
            System.out.println("not found by ClassLoader");
        }
        System.out.println("private access:" + hidden.getMethod("readPrivate").invoke(null)
                + ":" + initializations);
        try {
            strong.getMethod("readPrivate").invoke(null);
            throw new AssertionError("Hidden class accessed a private member of another nest");
        } catch (InvocationTargetException expected) {
            System.out.println("isolated:" + (expected.getCause() instanceof IllegalAccessError));
        }
        System.out.println("self:" + (hidden.getMethod("self").invoke(null) == hidden)
                + ":" + (strong.getMethod("self").invoke(null) == strong)
                + ":" + (hidden.getMethod("selfArray").invoke(null) == hidden)
                + ":" + (strong.getMethod("selfArray").invoke(null) == strong));
        System.out.println("options:" + ClassOption.values().length
                + ":" + (ClassOption.valueOf("NESTMATE") == ClassOption.NESTMATE));
        try {
            MethodHandles.publicLookup().defineHiddenClass(body, false);
            throw new AssertionError("Public lookup defined a hidden class");
        } catch (IllegalAccessException expected) {
            System.out.println("public lookup rejected");
        }
        try {
            lookup.defineHiddenClass(body, false, (ClassOption) null);
            throw new AssertionError("Null option accepted");
        } catch (NullPointerException expected) {
            System.out.println("null option rejected");
        }
    }
}
