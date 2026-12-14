import java.io.*;

public class ObjectStreamAnnotationProbe {
    static class Parent implements Serializable {
        private static final long serialVersionUID = 1;
        int number = 41;
    }

    static final class Value extends Parent {
        private static final long serialVersionUID = 2;
        Object shared;

        Value(Object shared) {
            this.shared = shared;
        }
    }

    static final class Annotated extends ObjectOutputStream {
        final byte[] payload = {1, 2, 3};

        Annotated(OutputStream out) throws IOException {
            super(out);
        }

        @Override
        protected void annotateClass(Class<?> type) throws IOException {
            super.annotateClass(type);
            writeUTF(type.getName());
            if (type == Value.class) {
                write(new byte[1200]);
                writeObject(payload);
                writeObject(null);
                writeInt(123);
            }
        }
    }

    static final class Inspecting extends ObjectInputStream {
        Object shared;

        Inspecting(InputStream input) throws IOException {
            super(input);
        }

        @Override
        protected Class<?> resolveClass(ObjectStreamClass descriptor)
                throws IOException, ClassNotFoundException {
            String annotation = readUTF();
            System.out.println(annotation + " " + descriptor.getName().equals(annotation)
                    + " " + (descriptor.forClass() == null));
            if (annotation.equals(Value.class.getName())) {
                readFully(new byte[1200]);
                shared = readObject();
                // Leave a null token and a block of primitive data unread.
            }
            return super.resolveClass(descriptor);
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0 && args[0].equals("write")) {
            try (Annotated out = new Annotated(System.out)) {
                for (int i = 0; i < 2; i++) {
                    Value first = new Value(out.payload);
                    out.writeObject(first);
                    out.writeObject(new Value(out.payload));
                    out.writeObject(out.payload);
                    out.writeObject(first);
                    out.reset();
                }
            }
            return;
        }
        try (ObjectInputStream in = args.length == 0
                ? new ObjectInputStream(System.in) : new Inspecting(System.in)) {
            Object previous = null;
            for (int i = 0; i < 2; i++) {
                Value first = (Value) in.readObject();
                Value next = (Value) in.readObject();
                byte[] payload = (byte[]) in.readObject();
                System.out.println(first.number + " " + payload[2] + " " + (first.shared == payload)
                        + " " + (next.shared == payload) + " " + (first == in.readObject())
                        + " " + (previous != payload));
                if (in instanceof Inspecting) {
                    System.out.println("from annotation " + (((Inspecting) in).shared == payload));
                }
                previous = payload;
            }
        }
    }
}
