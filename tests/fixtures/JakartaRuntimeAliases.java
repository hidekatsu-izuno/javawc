import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.invoke.MethodType;
import java.util.Arrays;

public class JakartaRuntimeAliases {
    private static byte[] bytes(InputStream stream) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buffer = new byte[4096];
        int count;
        while ((count = stream.read(buffer)) != -1) {
            out.write(buffer, 0, count);
        }
        return out.toByteArray();
    }

    public static void main(String[] names) throws Exception {
        ClassLoader loader = JakartaRuntimeAliases.class.getClassLoader();
        for (int i = 0; i < names.length; i++) {
            String name = names[i];
            String legacy = "javax." + name.substring("jakarta.".length());
            Class<?> type = Class.forName(name, false, loader);
            Class<?> array = Class.forName("[L" + name + ";", false, loader);
            boolean accessible = java.lang.reflect.Modifier.isPublic(type.getModifiers());
            if (LegacyLiterals.types[i] != (accessible ? type : null)
                    || LegacyLiterals.arrays[i] != (accessible ? array : null)
                    || !type.getName().equals(name) || loader.loadClass(legacy) != type
                    || Class.forName(legacy) != type
                    || Class.forName(legacy, false, loader) != type
                    || Class.forName("[L" + legacy + ";", false, loader)
                        != array) {
                throw new AssertionError(legacy);
            }
            String item = "L" + legacy.replace('.', '/') + ";";
            MethodType method = MethodType.fromMethodDescriptorString(
                "(I[[" + item + ")" + item, loader);
            Class<?> matrix = Class.forName("[[L" + legacy + ";", false, loader);
            if (matrix.getComponentType() != array || method.parameterType(1) != matrix
                    || method.returnType() != type) {
                throw new AssertionError(legacy + " descriptor");
            }
            try (InputStream api = loader.getResourceAsStream(name.replace('.', '/') + ".class");
                 InputStream alias = loader.getResourceAsStream(legacy.replace('.', '/') + ".class");
                 InputStream absolute = type.getResourceAsStream("/" + legacy.replace('.', '/') + ".class")) {
                byte[] expected = api == null ? null : bytes(api);
                if (expected == null || alias == null || absolute == null
                        || !Arrays.equals(expected, bytes(alias)) || !Arrays.equals(expected, bytes(absolute))) {
                    throw new AssertionError(legacy + " resource");
                }
            }
        }
        System.out.println(names.length);
    }
}
