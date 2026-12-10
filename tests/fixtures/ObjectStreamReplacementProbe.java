import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.InvalidObjectException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;

public class ObjectStreamReplacementProbe {
    private static int firstCalls;
    private static int secondCalls;
    private static int sameClassCalls;
    private static int nullWriteCalls;
    private static int resolveCalls;
    private static final byte[] ARRAY = {14};

    static final class First implements Serializable {
        private static final long serialVersionUID = 1;
        private Object writeReplace() {
            firstCalls++;
            return new Second();
        }
    }

    static final class Second implements Serializable {
        private static final long serialVersionUID = 2;
        private Object writeReplace() {
            secondCalls++;
            return "chain";
        }
    }

    static final class Stable implements Serializable {
        private static final long serialVersionUID = 3;
        int value;
        Stable(int value) {
            this.value = value;
        }
        private Object writeReplace() {
            sameClassCalls++;
            return new Stable(value + 1);
        }
    }

    static final class NullWrite implements Serializable {
        private static final long serialVersionUID = 4;
        private Object writeReplace() {
            nullWriteCalls++;
            return null;
        }
    }

    static class Parent {
        protected Object writeReplace() {
            return "inherited";
        }
    }

    static final class Child extends Parent implements Serializable {
        private static final long serialVersionUID = 5;
    }

    interface Hook<T> {
        T writeReplace();
    }

    static final class Covariant implements Hook<String>, Serializable {
        private static final long serialVersionUID = 6;
        public String writeReplace() {
            throw new AssertionError("covariant hook called");
        }
    }

    static final class Resolved implements Serializable {
        private static final long serialVersionUID = 7;
        int kind;
        Resolved(int kind) {
            this.kind = kind;
        }
        private Object readResolve() throws Exception {
            resolveCalls++;
            switch (kind) {
                case 1: return "resolved";
                case 2: return null;
                case 3: return ARRAY;
                case 4: throw new InvalidObjectException("invalid hook");
                default: throw new Exception("checked hook");
            }
        }
    }

    private static void write(ObjectOutputStream output) throws Exception {
        First first = new First();
        Stable stable = new Stable(28);
        NullWrite absent = new NullWrite();
        Resolved resolved = new Resolved(1);
        Resolved nullRead = new Resolved(2);
        Resolved array = new Resolved(3);
        output.writeObject(first);
        output.writeObject(first);
        output.writeUnshared(first);
        output.writeObject(stable);
        output.writeObject(stable);
        output.writeObject(absent);
        output.writeObject(absent);
        output.writeObject(new Child());
        output.writeObject(new Covariant());
        output.writeObject(resolved);
        output.writeObject(resolved);
        output.writeObject(nullRead);
        output.writeObject(nullRead);
        output.writeObject(array);
        output.writeObject(array);
        output.writeObject(new Resolved(2));
        output.writeObject(new Resolved(4));
        output.writeObject(new Resolved(5));
        output.reset();
        output.writeObject(first);
    }

    private static void read(ObjectInputStream input) throws Exception {
        Object chain = input.readObject();
        System.out.println("chain=" + chain + "/" + (chain == input.readObject()) + "/" + input.readUnshared());
        Stable stable = (Stable) input.readObject();
        System.out.println("sameClass=" + stable.value + "/" + (stable == input.readObject()));
        System.out.println("nullWrite=" + input.readObject() + "/" + input.readObject());
        System.out.println("access=" + input.readObject() + "/" + (input.readObject() instanceof Covariant));
        Object resolved = input.readObject();
        System.out.println("resolved=" + resolved + "/" + (resolved == input.readObject()));
        System.out.println("nullRead=" + input.readObject() + "/" + input.readObject());
        byte[] array = (byte[]) input.readUnshared();
        System.out.println("array=" + array[0] + "/" + (array != ARRAY) + "/" + (array == input.readObject()));
        for (int attempt = 0; attempt < 3; attempt++) {
            try {
                input.readUnshared();
                System.out.println("unexpected");
            } catch (Exception failure) {
                Throwable cause = failure.getCause();
                String message = failure instanceof NullPointerException ? "null replacement" : failure.getMessage();
                System.out.println(failure.getClass().getName() + "/" + message + "/"
                        + (cause == null ? "none" : cause.getClass().getName() + ":" + cause.getMessage()));
            }
        }
        System.out.println("reset=" + input.readObject());
    }

    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream output = new ObjectOutputStream(bytes)) {
            write(output);
        }
        byte[] written = bytes.toByteArray();
        if (args.length == 0) {
            System.out.write(written);
            return;
        }
        try (ObjectInputStream input = new ObjectInputStream(new ByteArrayInputStream(written))) {
            read(input);
        }
        System.out.println("calls=" + firstCalls + "/" + secondCalls + "/" + sameClassCalls + "/"
                + nullWriteCalls + "/" + resolveCalls);
    }
}
