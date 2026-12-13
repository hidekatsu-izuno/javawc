package reflectlink;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;

final class ReflectionLinkageLoader extends ClassLoader {
    Class<?> define(String suffix) throws Exception {
        return define("ReflectionLinkageProbe", suffix);
    }

    Class<?> define(String outer, String suffix) throws Exception {
        String name = "reflectlink." + outer + "$" + suffix;
        try (InputStream input = getResourceAsStream(suffix + ".classdata")) {
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] buffer = new byte[1024];
            for (int n; (n = input.read(buffer)) != -1; ) {
                output.write(buffer, 0, n);
            }
            byte[] bytes = output.toByteArray();
            Class<?> type = defineClass(name, bytes, 0, bytes.length);
            if (type.getClassLoader() != this) throw new AssertionError(name);
            return type;
        }
    }
}
