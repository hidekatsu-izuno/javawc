import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public final class LegacySubroutineLoaderProbe extends ClassLoader {
    private Class<?> loadLegacy() throws Exception {
        try (InputStream input = LegacySubroutineLoaderProbe.class.getResourceAsStream("/LegacyFinally.bin")) {
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            int size;
            while ((size = input.read(buffer)) != -1) output.write(buffer, 0, size);
            byte[] bytes = output.toByteArray();
            return defineClass("LegacyFinally", bytes, 0, bytes.length);
        }
    }

    public static void main(String[] args) throws Exception {
        Class<?> type = new LegacySubroutineLoaderProbe().loadLegacy();
        Method shared = type.getMethod("shared", int.class);
        System.out.println(shared.invoke(null, 1));
        try {
            shared.invoke(null, -1);
        } catch (InvocationTargetException failure) {
            System.out.println(failure.getCause().getClass().getName());
        }
        type.getMethod("retry").invoke(null);
        System.out.println(type.getMethod("counterValue").invoke(null));
    }
}
