import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

public final class LoaderVerificationProbe extends ClassLoader {
    private final String variant;

    private LoaderVerificationProbe(String variant) {
        this.variant = variant;
    }

    @Override
    protected Class<?> findClass(String name) throws ClassNotFoundException {
        String resource = name;
        if (name.equals("VerificationSource")) {
            if (variant.equals("missing")) throw new ClassNotFoundException(name);
            if (variant.equals("unrelated")) resource = "UnrelatedSource";
        }
        try (InputStream input = getResourceAsStream(resource + ".bin")) {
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

    private static void check(String variant) throws Exception {
        Class<?> type = new LoaderVerificationProbe(variant).loadClass("VerificationConsumer");
        System.out.println(variant + " loaded " + type.getName());
        try {
            type.getConstructor();
            System.out.println(variant + " constructor available");
        } catch (LinkageError failure) {
            System.out.println(variant + " " + failure.getClass().getName());
            if (failure.getCause() != null) {
                System.out.println(failure.getCause().getClass().getName() + " " + failure.getCause().getMessage());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        check("related");
        check("unrelated");
        check("missing");
    }
}

class VerificationConsumer {
    public VerificationConsumer() {}

    static VerificationTarget widen(VerificationSource value) {
        return value;
    }

    static VerificationTarget[] widenArray(VerificationSource[] value) {
        return value;
    }

    static VerificationSignatureOnly sameType(VerificationSignatureOnly value) {
        return value;
    }
}

class VerificationTarget {
    static { System.out.println("target initialized"); }
}

class VerificationSource extends VerificationTarget {
    static { System.out.println("source initialized"); }
}

class VerificationSignatureOnly {}
