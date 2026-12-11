import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

public final class FrameVerificationProbe extends ClassLoader {
    private final String resource;

    private FrameVerificationProbe(String resource) {
        this.resource = resource;
    }

    @Override
    protected Class<?> findClass(String name) throws ClassNotFoundException {
        if (!name.equals("FrameVerificationCases")) throw new ClassNotFoundException(name);
        try (InputStream input = FrameVerificationProbe.class.getResourceAsStream("/" + resource + ".bin")) {
            if (input == null) throw new ClassNotFoundException(name);
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            int size;
            while ((size = input.read(buffer)) != -1) output.write(buffer, 0, size);
            byte[] bytes = output.toByteArray();
            return defineClass(name, bytes, 0, bytes.length);
        } catch (IOException failure) {
            throw new ClassNotFoundException(name, failure);
        }
    }

    private static void check(String resource, boolean invoke) throws Exception {
        ClassLoader loader = new FrameVerificationProbe(resource);
        Class<?> type = Class.forName("FrameVerificationCases", false, loader);
        System.out.println(resource + " loaded " + type.getName());
        try {
            type.getConstructor();
            System.out.println(resource + " constructor available");
            if (invoke) System.out.println("result " + type.getMethod("run").invoke(null));
        } catch (VerifyError failure) {
            System.out.println(resource + " " + failure.getClass().getName());
            try {
                Class.forName("FrameVerificationCases", true, loader);
                System.out.println(resource + " initialization succeeded");
            } catch (VerifyError repeated) {
                System.out.println(resource + " initialization " + repeated.getClass().getName());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        check("return", false);
        check("branch", false);
        check("array", false);
        check("reference", false);
        check("reference-array", false);
        check("interface", false);
        check("constructor", false);
        check("valid", true);
    }
}
