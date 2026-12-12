import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public final class FieldConstraintProbe {
    private static final class Loader extends ClassLoader {
        private final ClassLoader delegate;

        Loader(ClassLoader delegate) {
            this.delegate = delegate;
        }

        @Override protected Class<?> findClass(String name) throws ClassNotFoundException {
            if (delegate != null && name.equals("FieldConstraintTarget")) {
                return delegate.loadClass(name);
            }
            try (InputStream in = FieldConstraintProbe.class.getResourceAsStream("/" + name + ".bin")) {
                if (in == null) throw new ClassNotFoundException(name);
                byte[] bytes = in.readAllBytes();
                return defineClass(name, bytes, 0, bytes.length);
            } catch (IOException error) {
                throw new ClassNotFoundException(name, error);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Loader target = new Loader(null);
        Loader caller = new Loader(target);
        Class<?> left = Class.forName("FieldConstraintValue", true, caller);
        Class<?> right = Class.forName("FieldConstraintValue", true, target);
        System.out.println("distinct:" + (left != right));
        Method call = caller.loadClass("FieldConstraintCaller").getDeclaredMethod("read");
        call.setAccessible(true);
        for (int i = 0; i < 2; i++) {
            try {
                call.invoke(null);
                throw new AssertionError("expected linkage error");
            } catch (InvocationTargetException error) {
                System.out.println(error.getCause().getClass().getSimpleName());
            }
        }
    }
}

final class FieldConstraintCaller {
    public static Object read() {
        return FieldConstraintTarget.item;
    }
}

final class FieldConstraintValue {}
