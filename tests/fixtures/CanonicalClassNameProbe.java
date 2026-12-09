import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Array;
import java.util.Map;

public class CanonicalClassNameProbe {
    public static class Cash$Box {}
    public class Inner {}

    private static void show(Class<?> type) {
        Class<?> declaring = type.getDeclaringClass();
        Class<?> enclosing = type.getEnclosingClass();
        System.out.println(type.getSimpleName() + " | " + type.getCanonicalName());
        System.out.println(type.isMemberClass() + " " + type.isLocalClass() + " " + type.isAnonymousClass());
        System.out.println((declaring == null ? "-" : declaring.getName()) + " | "
                + (enclosing == null ? "-" : enclosing.getName()));
    }

    static class Loader extends ClassLoader {
        Class<?> define(String binaryName) throws Exception {
            try (InputStream input = CanonicalClassNameProbe.class.getResourceAsStream("/"
                    + binaryName + ".bin")) {
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                byte[] buffer = new byte[1024];
                int count;
                while ((count = input.read(buffer)) != -1) bytes.write(buffer, 0, count);
                byte[] data = bytes.toByteArray();
                return defineClass(binaryName, data, 0, data.length);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        show(int.class);
        show(void.class);
        show(String[][].class);
        show(Map.Entry.class);
        show(Top$Dollar.class);
        show(Top$Dollar.Part[].class);
        show(Cash$Box.class);
        show(Inner.class);
        class Local {
            class Member {}
        }
        show(Local.class);
        show(Local.Member.class);
        show(Array.newInstance(Local.class, 0).getClass());
        Object anonymous = new Object() {};
        show(anonymous.getClass());
        show(Array.newInstance(anonymous.getClass(), 0).getClass());

        Runnable lambda = () -> {};
        Class<?> lambdaClass = lambda.getClass();
        System.out.println(lambdaClass.getDeclaringClass() == null);
        System.out.println(lambdaClass.getEnclosingClass() == null);
        System.out.println(lambdaClass.getCanonicalName() == null);
        if (args.length != 0) {
            System.out.println(Class.class.getMethod("isHidden").invoke(lambdaClass));
        }

        Loader first = new Loader();
        Loader second = new Loader();
        Class<?> outer = first.define("CanonicalNamePayload");
        Class<?> member = first.define("CanonicalNamePayload$Member");
        Class<?> local = first.define("CanonicalNamePayload$1Local");
        Class<?> noName = first.define("CanonicalNamePayload$1");
        Class<?> otherOuter = second.define("CanonicalNamePayload");
        Class<?> otherMember = second.define("CanonicalNamePayload$Member");
        show(outer);
        show(member);
        show(local);
        show(noName);
        show(Array.newInstance(member, 0, 0).getClass());
        System.out.println(member.getDeclaringClass() == outer);
        System.out.println(otherMember.getDeclaringClass() == otherOuter);
        System.out.println(otherOuter != outer);
        System.out.println(local.getEnclosingClass() == outer);
        System.out.println(noName.getEnclosingClass() == outer);

        Class<?> isolated = new Loader().define("CanonicalNamePayload$Member");
        try {
            isolated.getDeclaringClass();
            throw new AssertionError();
        } catch (NoClassDefFoundError expected) {
            System.out.println(expected.getCause() instanceof ClassNotFoundException);
        }
    }
}

class Top$Dollar {
    public static class Part {}
}

class CanonicalNamePayload {
    public static class Member {}

    static void enclosingMethod() {
        class Local {}
        new Local();
        new Object() {};
    }
}
