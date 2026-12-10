import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.NotSerializableException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.Serializable;
import java.io.WriteAbortedException;

public class ObjectStreamAbortProbe {
    static final class Failure implements Serializable {
        private static final long serialVersionUID = 1;

        private void writeObject(ObjectOutputStream output) throws IOException {
            EOFException cause = new EOFException("cause");
            cause.setStackTrace(new StackTraceElement[0]);
            IOException error = new IOException("detail", cause);
            error.setStackTrace(new StackTraceElement[] {
                new StackTraceElement("Type", "method", "Type.java", 6)
            });
            IOException suppressed = new IOException("suppressed");
            suppressed.setStackTrace(new StackTraceElement[0]);
            error.addSuppressed(suppressed);
            throw error;
        }

        private void readObject(ObjectInputStream input) throws IOException, ClassNotFoundException {
            input.readObject();
        }
    }

    private static byte[] stream(boolean reset) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        String after = new String("after");
        try (ObjectOutputStream output = new ObjectOutputStream(bytes)) {
            output.writeObject("before");
            try {
                output.writeUnshared(new Failure());
                throw new AssertionError("write failure swallowed");
            } catch (IOException error) {
                if (!"detail".equals(error.getMessage())) {
                    throw error;
                }
            }
            if (reset) output.reset();
            output.writeObject(after);
            output.writeObject(after);
            output.writeObject("done");
        }
        return bytes.toByteArray();
    }

    private static void read(byte[] bytes) throws Exception {
        try (ObjectInputStream input = new ObjectInputStream(new ByteArrayInputStream(bytes))) {
            System.out.println(input.readObject());
            try {
                input.readUnshared();
                throw new AssertionError("abort record swallowed");
            } catch (WriteAbortedException failure) {
                Throwable error = failure.getCause();
                System.out.println(failure.getMessage() + "/" + (failure.detail == error) + "/"
                        + error.getCause() + "/" + error.getStackTrace()[0] + "/"
                        + error.getSuppressed()[0].getMessage());
            }
            Object after = input.readObject();
            Object reference = input.readObject();
            if (reference instanceof ObjectStreamClass) {
                reference = ((ObjectStreamClass) reference).getName();
            }
            System.out.println(after + "/" + reference + "/" + (after == reference));
            System.out.println(input.readObject());
        }
    }

    private static void rejected() throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream output = new ObjectOutputStream(bytes)) {
            try {
                output.writeObject(new Object());
                throw new AssertionError("nonserializable object accepted");
            } catch (NotSerializableException failure) {
                System.out.println("writer=" + failure.getMessage());
            }
            output.reset();
            output.writeObject("recover");
        }
        try (ObjectInputStream input = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            try {
                input.readObject();
                throw new AssertionError("abort record swallowed");
            } catch (WriteAbortedException failure) {
                System.out.println("reader=" + failure.getCause());
            }
            System.out.println(input.readObject());
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes = stream(args.length == 0 || !"no-reset".equals(args[0]));
        if (args.length == 0) {
            System.out.write(bytes);
        } else {
            read(bytes);
            rejected();
        }
    }
}
