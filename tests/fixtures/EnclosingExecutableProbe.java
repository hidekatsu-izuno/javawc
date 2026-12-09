import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.lang.reflect.TypeVariable;

public class EnclosingExecutableProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @interface Mark {}

    static Class<?> staticLocal;
    Class<?> initializerLocal;
    Class<?> constructorLocal;

    static {
        class Local {}
        staticLocal = Local.class;
    }

    {
        class Local {}
        initializerLocal = Local.class;
    }

    private EnclosingExecutableProbe(int value) {
        class Local {}
        constructorLocal = Local.class;
    }

    private EnclosingExecutableProbe(String value) {
        constructorLocal = new Object() {}.getClass();
    }

    @Mark
    private static Class<?> select(int value) {
        class Local {}
        return Local.class;
    }

    private static Object select(String value) {
        return new Object() {};
    }

    private static <T extends Number> Class<?> generic(T value) {
        class Local { public T item; }
        return Local.class;
    }

    public static class LinkedOwner {
        private static int entry(int argument) {
            class Local {}
            return argument * 2;
        }

        private LinkedOwner(String ignored) {
            class Payload {}
        }
    }

    static class InaccessibleOwner {
        static void entry() {
            class Local {}
        }
    }

    static class Loader extends ClassLoader {
        // Package the runtime payload classes and the local classes of LinkedOwner
        // and InaccessibleOwner as .bin resources at the root of the test JAR.
        Class<?> define(String binaryName) throws Exception {
            try (InputStream input = EnclosingExecutableProbe.class.getResourceAsStream("/"
                    + binaryName + ".bin")) {
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                int count;
                while ((count = input.read(buffer)) != -1) bytes.write(buffer, 0, count);
                byte[] data = bytes.toByteArray();
                return defineClass(binaryName, data, 0, data.length);
            }
        }
    }

    private static void method(Class<?> type) {
        Method method = type.getEnclosingMethod();
        System.out.println(method.getDeclaringClass().getName());
        System.out.println(method.getName());
        System.out.println(method.getParameterTypes()[0].getName());
        System.out.println(method.getReturnType().getName());
        System.out.println(type.getEnclosingConstructor() == null);
    }

    private static void constructor(Class<?> type) {
        Constructor<?> constructor = type.getEnclosingConstructor();
        System.out.println(constructor.getDeclaringClass().getName());
        System.out.println(constructor.getParameterTypes()[0].getName());
        System.out.println(type.getEnclosingMethod() == null);
    }

    private static void empty(Class<?> type) {
        System.out.println(type.getEnclosingMethod() == null);
        System.out.println(type.getEnclosingConstructor() == null);
    }

    public static void main(String[] args) throws Exception {
        Class<?> local = select(1);
        method(local);
        method(select("one").getClass());
        System.out.println(local.getEnclosingMethod().isAnnotationPresent(Mark.class));
        Method copy = local.getEnclosingMethod();
        copy.setAccessible(true);
        System.out.println(local.getEnclosingMethod().equals(copy));
        System.out.println(local.getEnclosingMethod() != copy);
        System.out.println(local.getEnclosingMethod().getParameters()[0].getName());

        Class<?> generic = generic(1);
        TypeVariable<?> variable = (TypeVariable<?>) generic.getField("item").getGenericType();
        System.out.println(variable.getGenericDeclaration().equals(generic.getEnclosingMethod()));
        constructor(new EnclosingExecutableProbe(1).constructorLocal);
        constructor(new EnclosingExecutableProbe("").constructorLocal);
        empty(new EnclosingExecutableProbe(1).initializerLocal);
        empty(staticLocal);
        empty(LinkedOwner.class);
        empty(LinkedOwner[].class);
        empty(int.class);

        Loader loader = new Loader();
        Class<?> linkedChild = loader.define("EnclosingExecutableProbe$LinkedOwner$1Local");
        method(linkedChild);
        System.out.println(linkedChild.getEnclosingMethod().getDeclaringClass() == LinkedOwner.class);
        constructor(loader.define("EnclosingExecutableProbe$LinkedOwner$1Payload"));
        try {
            loader.define("EnclosingExecutableProbe$InaccessibleOwner$1Local").getEnclosingMethod();
            throw new AssertionError();
        } catch (IllegalAccessError expected) {
            System.out.println("inaccessible enclosing class");
        }

        Class<?> dynamicOwner = loader.define("EnclosingRuntimePayload");
        Class<?> dynamicChild = loader.define("EnclosingRuntimePayload$1Local");
        method(dynamicChild);
        Method dynamic = dynamicChild.getEnclosingMethod();
        System.out.println(dynamic.getDeclaringClass() == dynamicOwner);
        System.out.println(dynamic.getParameters()[0].getName());
        empty(loader.define("EnclosingRuntimePayload$1Initializer"));
    }
}

class EnclosingRuntimePayload {
    static { class Initializer {} }

    private static int compute(int value) {
        class Local {}
        return value + 1;
    }

    private static int compute(long value) {
        return 0;
    }
}
