import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public final class LateConstructorConstraintProbe {
    private static final class Loader extends ClassLoader {
        private final ClassLoader targetLoader;

        Loader(ClassLoader targetLoader) {
            this.targetLoader = targetLoader;
        }

        @Override protected Class<?> findClass(String name) throws ClassNotFoundException {
            if (targetLoader != null && name.equals("ConstructorConstraintTarget")) {
                return targetLoader.loadClass(name);
            }
            try (InputStream input = LateConstructorConstraintProbe.class.getResourceAsStream("/" + name + ".bin")) {
                if (input == null) throw new ClassNotFoundException(name);
                byte[] bytes = input.readAllBytes();
                return defineClass(name, bytes, 0, bytes.length);
            } catch (IOException error) {
                throw new ClassNotFoundException(name, error);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Loader target = new Loader(null);
        Loader caller = new Loader(target);
        Class<?> left = Class.forName("ConstructorConstraintValue", true, caller);
        Class<?> right = Class.forName("ConstructorConstraintValue", true, target);
        System.out.println("distinct:" + (left != right));
        Method create = caller.loadClass("ConstructorConstraintCaller").getDeclaredMethod("create");
        create.setAccessible(true);
        for (int iteration = 0; iteration < 2; iteration++) {
            try {
                create.invoke(null);
                throw new AssertionError("expected constraint failure");
            } catch (InvocationTargetException error) {
                System.out.println(error.getCause().getClass().getSimpleName());
            }
        }
    }
}

final class ConstructorConstraintCaller {
    public static Object create() {
        return new ConstructorConstraintTarget(null);
    }
}
