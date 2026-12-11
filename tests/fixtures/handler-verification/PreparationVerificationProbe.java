package handlerverification;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

public final class PreparationVerificationProbe {
    private static int initialized;

    public static void handlerInitialized() {
        initialized++;
    }

    private static final class Loader extends ClassLoader {
        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            if (name.equals("handlerverification.RejectedHandler")) {
                throw new UnsupportedClassVersionError("handler rejected by loader");
            }
            String path = "/" + name.replace('.', '/') + ".bin";
            try (InputStream input = PreparationVerificationProbe.class.getResourceAsStream(path)) {
                if (input == null) throw new ClassNotFoundException(name);
                ByteArrayOutputStream output = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                int count;
                while ((count = input.read(buffer)) != -1) output.write(buffer, 0, count);
                byte[] bytes = output.toByteArray();
                return defineClass(name, bytes, 0, bytes.length);
            } catch (IOException failure) {
                throw new ClassNotFoundException(name, failure);
            }
        }
    }

    private static Class<?> load(ClassLoader loader, String name) throws ClassNotFoundException {
        return loader.loadClass("handlerverification." + name);
    }

    private static void rejected(ClassLoader loader, String name) throws Exception {
        Class<?> target = load(loader, name);
        System.out.println("loaded " + target.getSimpleName());
        try {
            target.getConstructor();
            System.out.println("constructor lookup succeeded");
        } catch (LinkageError failure) {
            System.out.println(failure.getClass().getName());
            if (!(failure instanceof VerifyError)) {
                System.out.println(failure.getMessage());
                Throwable cause = failure.getCause();
                if (cause != null) {
                    System.out.println(cause.getClass().getName() + " " + cause.getMessage());
                }
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Loader loader = new Loader();
        rejected(loader, "MissingHandlerConsumer");
        rejected(loader, "InvalidHandlerConsumer");
        rejected(loader, "RejectedHandlerConsumer");
        Class<?> valid = load(loader, "ValidHandlerConsumer");
        valid.getConstructor();
        System.out.println("initialized before invocation " + initialized);
        System.out.println("caught " + valid.getMethod("parse").invoke(null));
        System.out.println("initialized after invocation " + initialized);
    }
}

final class MissingHandlerConsumer {
    public MissingHandlerConsumer() {}

    static int parse(String text) {
        try {
            return Integer.parseInt(text);
        } catch (MissingHandler failure) {
            return 0;
        }
    }
}

final class InvalidHandlerConsumer {
    public InvalidHandlerConsumer() {}

    static int parse(String text) {
        try {
            return Integer.parseInt(text);
        } catch (InvalidHandler failure) {
            return 0;
        }
    }
}

final class RejectedHandlerConsumer {
    public RejectedHandlerConsumer() {}

    static int parse(String text) {
        try {
            return Integer.parseInt(text);
        } catch (RejectedHandler failure) {
            return 0;
        }
    }
}

final class MissingHandler extends RuntimeException {}
final class InvalidHandler extends RuntimeException {}
final class RejectedHandler extends RuntimeException {}
