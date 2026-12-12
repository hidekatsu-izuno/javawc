import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public final class LateObjectAllocationProbe {
    public static final Object MARKER = new Object();
    public static final IllegalArgumentException ARGUMENT = new IllegalArgumentException("argument");
    public static final IllegalStateException CONSTRUCTOR = new IllegalStateException("constructor");

    public static byte[] bytes(String name) throws IOException {
        try (InputStream input = LateObjectAllocationProbe.class.getResourceAsStream("/" + name + ".bin")) {
            if (input == null) throw new IOException(name);
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            for (int count; (count = input.read(buffer)) != -1;) bytes.write(buffer, 0, count);
            return bytes.toByteArray();
        }
    }

    public static int argument(int value) {
        System.out.println("argument:" + value);
        if (value == -1) throw ARGUMENT;
        return value;
    }

    public static int read(Object object) throws ReflectiveOperationException {
        return object.getClass().getField("value").getInt(object);
    }

    private static final class Loader extends ClassLoader {
        private int targetLoads;

        @Override protected Class<?> findClass(String name) throws ClassNotFoundException {
            if (name.equals("LateObjectAllocationTarget")) ++targetLoads;
            try {
                byte[] data = bytes(name);
                return defineClass(name, data, 0, data.length);
            } catch (IOException error) {
                throw new ClassNotFoundException(name, error);
            }
        }
    }

    private static void fails(Method create, int value, RuntimeException expected) throws Exception {
        try {
            create.invoke(null, value);
            throw new AssertionError("expected exception");
        } catch (InvocationTargetException failure) {
            System.out.println("same-error:" + (failure.getCause() == expected));
        }
    }

    public static void main(String[] args) throws Exception {
        Loader loader = new Loader();
        Class<?> body = loader.loadClass("LateObjectAllocationBody");
        Method create = body.getDeclaredMethod("create", int.class);
        create.setAccessible(true);
        System.out.println("unused:" + create.invoke(null, 0) + ":" + loader.targetLoads);
        fails(create, -1, ARGUMENT);
        fails(create, -2, CONSTRUCTOR);
        Object first = create.invoke(null, 7);
        Object second = create.invoke(null, 8);
        System.out.println("objects:" + (first != second) + ":" + (first.getClass() == second.getClass())
                + ":" + (first.getClass().getClassLoader() == loader) + ":" + read(first) + ":" + read(second)
                + ":" + loader.targetLoads);
    }
}

final class LateObjectAllocationBody {
    public static Object create(int value) {
        if (value == 0) return null;
        return new LateObjectAllocationTarget(LateObjectAllocationProbe.argument(value),
                0x123456789L, 0.75f, -9.125, LateObjectAllocationProbe.MARKER);
    }
}
