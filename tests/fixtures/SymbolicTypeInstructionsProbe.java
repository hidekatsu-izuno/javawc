import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public final class SymbolicTypeInstructionsProbe {
    private static int initialized;

    public static void initialized() {
        initialized++;
    }

    private static final class Loader extends ClassLoader {
        private final LinkageError initialFailure;
        int attempts;

        Loader(LinkageError initialFailure) {
            this.initialFailure = initialFailure;
        }

        @Override protected Class<?> findClass(String name) throws ClassNotFoundException {
            if (name.equals("SymbolicTypeInstructionsBody$Member") && ++attempts == 1
                    && initialFailure != null) {
                throw initialFailure;
            }
            try (InputStream input = SymbolicTypeInstructionsProbe.class
                    .getResourceAsStream("/" + name + ".bin")) {
                if (input == null) throw new ClassNotFoundException(name);
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                for (int count; (count = input.read(buffer)) != -1;) bytes.write(buffer, 0, count);
                byte[] data = bytes.toByteArray();
                return defineClass(name, data, 0, data.length);
            } catch (IOException error) {
                throw new ClassNotFoundException(name, error);
            }
        }
    }

    private static final class Body {
        final Loader loader;
        final Class<?> type;

        Body(LinkageError failure) throws ClassNotFoundException {
            loader = new Loader(failure);
            type = loader.loadClass("SymbolicTypeInstructionsBody");
        }

        Object call(String name, Class<?>[] parameters, Object... arguments) throws Exception {
            Method method = type.getDeclaredMethod(name, parameters);
            method.setAccessible(true);
            try {
                return method.invoke(null, arguments);
            } catch (InvocationTargetException failure) {
                return failure.getCause();
            }
        }
    }

    private static String kind(Object result) {
        return result == null ? "null" : result.getClass().getSimpleName();
    }

    private static void sharedElement(int operation) throws Exception {
        ClassFormatError original = new ClassFormatError("element class");
        Body body = new Body(original);
        Class<?>[] object = {Object.class};
        Class<?>[] integer = {int.class};
        Class<?>[] empty = {};
        System.out.println("null-before:" + body.call("cast", object, (Object) null)
                + ":" + body.call("test", object, (Object) null) + ":" + body.loader.attempts);
        Object first;
        switch (operation) {
            case 0: first = body.call("cast", object, new Object()); break;
            case 1: first = body.call("test", object, new Object()); break;
            case 2: first = body.call("one", integer, -1); break;
            default: first = body.call("literal", empty);
        }
        Object literal = body.call("literal", empty);
        Object cast = body.call("cast", object, new Object());
        Object test = body.call("test", object, new Object());
        Object one = body.call("one", integer, 0);
        LinkageError reflected = null;
        try {
            body.type.getDeclaredClasses();
        } catch (LinkageError error) {
            reflected = error;
        }
        System.out.println("shared:" + (first == original) + ":" + kind(literal) + ":" + kind(cast)
                + ":" + kind(test) + ":" + kind(one) + ":" + kind(reflected)
                + ":" + (literal != cast && cast != reflected) + ":" + body.loader.attempts);
        System.out.println("null-after:" + body.call("cast", object, (Object) null)
                + ":" + body.call("test", object, (Object) null) + ":" + body.loader.attempts);
    }

    private static void sharedArray(boolean multi) throws Exception {
        ClassFormatError original = new ClassFormatError("array class");
        Body body = new Body(original);
        Class<?>[] empty = {};
        String literal = multi ? "multiLiteral" : "componentLiteral";
        Object first = multi
                ? body.call("multi", new Class<?>[]{int.class, int.class}, 0, -1)
                : body.call("componentArray", new Class<?>[]{int.class}, -1);
        Object leaf = body.call("literal", empty);
        Object replay = body.call(literal, empty);
        System.out.println("array-failure:" + multi + ":" + (first == original)
                + ":" + ((Class<?>) leaf).getName() + ":" + kind(replay)
                + ":" + (replay != original) + ":" + body.loader.attempts);
    }

    private static void successful() throws Exception {
        Body body = new Body(null);
        Class<?>[] empty = {};
        Class<?>[] object = {Object.class};
        Class<?>[] integer = {int.class};
        Class<?>[] two = {int.class, int.class};
        Object[] one = (Object[]) body.call("one", integer, 3);
        Object[][][] multi = (Object[][][]) body.call("multi", two, 2, 3);
        Object[][][] byComponent = (Object[][][]) body.call("componentArray", integer, 3);
        Class<?> leaf = (Class<?>) body.call("literal", empty);
        Class<?> root = (Class<?>) body.call("multiLiteral", empty);
        Class<?> component = (Class<?>) body.call("componentLiteral", empty);
        System.out.println("array-success:" + (one.getClass().getComponentType() == leaf)
                + ":" + (multi.getClass() == root) + ":" + (byComponent.getClass() == root)
                + ":" + (multi[0].getClass() == component) + ":" + (multi[0] != multi[1])
                + ":" + one.length + ":" + multi[0].length + ":" + (multi[0][0] == null)
                + ":" + (byComponent[0] == null) + ":" + body.loader.attempts + ":" + initialized);
        Throwable negativeOne = (Throwable) body.call("one", integer, -1);
        Throwable negativeMulti = (Throwable) body.call("multi", two, 0, -1);
        System.out.println("negative:" + kind(negativeOne) + ":" + negativeOne.getMessage() + ":"
                + kind(negativeMulti) + ":" + negativeMulti.getMessage() + ":"
                + ((Object[]) body.call("multi", two, 0, 2)).length);
        Object member = leaf.getDeclaredConstructor().newInstance();
        System.out.println("check:" + (body.call("cast", object, member) == member)
                + ":" + body.call("test", object, member) + ":" + body.call("test", object, (Object) one)
                + ":" + kind(body.call("cast", object, (Object) one)) + ":" + initialized);
    }

    public static void main(String[] args) throws Exception {
        for (int operation = 0; operation < 4; operation++) sharedElement(operation);
        sharedArray(false);
        sharedArray(true);
        successful();
    }
}

class SymbolicTypeInstructionsBody {
    public static final class Member {
        static { SymbolicTypeInstructionsProbe.initialized(); }
    }

    public static Object cast(Object value) { return (Member) value; }
    public static boolean test(Object value) { return value instanceof Member; }
    public static Class<?> literal() { return Member.class; }
    public static Object one(int length) { return new Member[length]; }
    public static Object componentArray(int length) { return new Member[length][][]; }
    public static Class<?> componentLiteral() { return Member[][].class; }
    public static Object multi(int first, int second) { return new Member[first][second][]; }
    public static Class<?> multiLiteral() { return Member[][][].class; }
}
