import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public final class DefinedReferenceMethodProbe {
    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] classfile) {
            return defineClass(null, classfile, 0, classfile.length);
        }
    }

    private static byte[] classfile() throws Exception {
        try (InputStream input = DefinedReferenceMethodProbe.class.getResourceAsStream("/reference-module.bin")) {
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            int read;
            while ((read = input.read(buffer)) != -1) {
                output.write(buffer, 0, read);
            }
            return output.toByteArray();
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] classfile = classfile();
        Class<?> module = new Loader().define(classfile);
        Class<?> other = new Loader().define(classfile);
        System.out.println("loaders:" + (module != other)
                + ":" + (module.getClassLoader() != other.getClassLoader()));

        Method echo = module.getMethod("echo", Object.class);
        Object marker = new DefinedReferenceMethodProbe();
        System.out.println("echo:" + (echo.invoke(null, marker) == marker)
                + ":" + (echo.invoke(null, (Object) null) == null)
                + ":" + (echo.getReturnType() == Object.class)
                + ":" + (echo.getParameterTypes()[0] == Object.class));
        module.getMethod("remember", Object.class).invoke(null, marker);
        Method recall = module.getMethod("recall");
        System.out.println("retained:" + (recall.invoke(null) == marker)
                + ":" + (other.getMethod("recall").invoke(null) == null));

        StringBuilder builder = new StringBuilder("wasm");
        Method append = module.getDeclaredMethod("append", StringBuilder.class, String.class);
        System.out.println("builder:" + (append.invoke(null, builder, "gc") == builder)
                + ":" + builder + ":" + (append.getReturnType() == StringBuilder.class));

        byte[] bytes = { 9 };
        Method increment = module.getMethod("increment", byte[].class);
        System.out.println("bytes:" + (increment.invoke(null, bytes) == bytes)
                + ":" + bytes[0] + ":" + (increment.getReturnType() == byte[].class));
        Object[] values = { null };
        Method replace = module.getMethod("replace", Object[].class, Object.class);
        System.out.println("array:" + (replace.invoke(null, values, marker) == values)
                + ":" + (values[0] == marker)
                + ":" + (replace.getReturnType() == Object[].class));

        Method count = module.getMethod("count", String.class, int.class);
        System.out.println("widen:" + count.invoke(null, "wasm", (byte) 3));
        reject(count, new Object[] { marker, 3 });
        reject(increment, new Object[] { new int[1] });

        Method self = module.getMethod("self", module);
        System.out.println("declaring:" + (self.getParameterTypes()[0] == module)
                + ":" + (self.getReturnType() == module)
                + ":" + (self.invoke(null, (Object) null) == null));
        try {
            module.getMethod("self", other);
            throw new AssertionError("expected NoSuchMethodException");
        } catch (NoSuchMethodException expected) {
            System.out.println("same name:" + expected.getClass().getSimpleName());
        }

        RuntimeException failure = new UnsupportedOperationException("original cause");
        try {
            module.getMethod("raise", RuntimeException.class).invoke(null, failure);
            throw new AssertionError("expected InvocationTargetException");
        } catch (InvocationTargetException expected) {
            System.out.println("throwable:" + (expected.getCause() == failure)
                    + ":" + (expected.getTargetException() == failure)
                    + ":" + expected.getCause().getMessage());
        }
    }

    private static void reject(Method method, Object[] arguments) throws Exception {
        try {
            method.invoke(null, arguments);
            throw new AssertionError("expected IllegalArgumentException");
        } catch (IllegalArgumentException expected) {
            System.out.println("argument:" + expected.getClass().getSimpleName());
        }
    }
}
