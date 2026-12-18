import java.io.*;

public class ExternalizableProbe {
    static int constructed;
    static boolean skipTail;

    public static class Parent implements Serializable {
        private static final long serialVersionUID = 100;
        int inherited = 7;
        private void writeObject(ObjectOutputStream out) { throw new AssertionError(); }
        private void readObject(ObjectInputStream in) { throw new AssertionError(); }
    }

    public static class Packet extends Parent implements Externalizable {
        private static final long serialVersionUID = 101;
        int number;
        Object shared;
        Object self;

        public Packet() { constructed++; }

        @Override
        public void writeExternal(ObjectOutput out) throws IOException {
            try {
                ((ObjectOutputStream) out).defaultWriteObject();
                throw new AssertionError("unexpected active writeObject");
            } catch (NotActiveException expected) {}
            out.writeInt(number);
            out.writeUTF("日本語");
            out.writeObject(this);
            out.writeObject(shared);
            out.writeLong(456L);
            if (skipTail) {
                out.write(new byte[1200]);
                out.writeObject("discarded");
            }
        }

        @Override
        public void readExternal(ObjectInput in) throws IOException, ClassNotFoundException {
            try {
                ((ObjectInputStream) in).defaultReadObject();
                throw new AssertionError("unexpected active readObject");
            } catch (NotActiveException expected) {}
            number = in.readInt();
            if (!"日本語".equals(in.readUTF())) throw new AssertionError();
            self = in.readObject();
            shared = in.readObject();
            if (in.readLong() != 456L) throw new AssertionError();
        }
    }

    public static final class Child extends Packet {
        private static final long serialVersionUID = 102;
    }

    public static final class NoPublic extends Packet {
        private static final long serialVersionUID = 103;
        private NoPublic() {}
    }

    public static final class Replacement extends Packet {
        private static final long serialVersionUID = 105;
        private Object readResolve() { return shared; }
    }

    public static final class Broken extends Packet {
        private static final long serialVersionUID = 106;
        public Broken() { throw new IllegalStateException("constructor"); }
        Broken(int unused) {}
    }

    static final class Envelope implements Serializable {
        private static final long serialVersionUID = 104;
        int marker = 57;
        transient Packet nested;

        private void writeObject(ObjectOutputStream out) throws IOException {
            out.writeObject(new Packet());
            out.defaultWriteObject();
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            nested = (Packet) in.readObject();
            in.defaultReadObject();
        }
    }

    public static void main(String[] args) throws Exception {
        int protocol = Integer.parseInt(args[1]);
        skipTail = protocol == 2;
        if ("write".equals(args[0]) || "broken".equals(args[0])) {
            try (ObjectOutputStream out = new ObjectOutputStream(System.out)) {
                out.useProtocolVersion(protocol);
                Packet packet = new Child();
                packet.inherited = 42;
                packet.number = 123;
                packet.shared = new byte[]{3, 4};
                out.writeObject(packet);
                out.writeObject(packet.shared);
                out.writeObject(packet);
                out.writeInt(789);
                out.writeObject(new Envelope());
                Replacement replacement = new Replacement();
                replacement.shared = packet.shared;
                out.writeObject(replacement);
                out.writeObject(replacement);
                out.writeObject("broken".equals(args[0]) ? new Broken(1) : new NoPublic());
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(System.in)) {
                Packet packet = (Child) in.readObject();
                System.out.println(constructed + " " + packet.inherited + " " + packet.number
                        + " " + (packet == packet.self) + " " + (packet.shared == in.readObject())
                        + " " + (in.readObject() == packet) + " " + in.readInt());
                Envelope envelope = (Envelope) in.readObject();
                System.out.println(envelope.marker + " " + (envelope.nested.self == envelope.nested));
                System.out.println("resolved " + (in.readObject() == packet.shared)
                        + " " + (in.readObject() == packet.shared));
                try {
                    in.readObject();
                    throw new AssertionError("accepted invalid constructor");
                } catch (InvalidClassException expected) {
                    System.out.println(expected.classname);
                    System.out.println(expected.getMessage());
                    expected.classname = null;
                    System.out.println(expected.getMessage());
                    if (expected.getCause() != null) {
                        System.out.println(expected.getCause().getClass().getName() + " "
                                + expected.getCause().getCause().getClass().getName());
                    }
                }
            }
        }
    }
}
