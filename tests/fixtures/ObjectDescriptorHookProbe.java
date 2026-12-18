import java.io.*;

public class ObjectDescriptorHookProbe {
    public static final class Packet implements Externalizable {
        private static final long serialVersionUID = 29;
        int number;
        public Packet() {}
        Packet(int n) { number = n; }
        public void writeExternal(ObjectOutput out) throws IOException {
            out.writeInt(number);
        }
        public void readExternal(ObjectInput in) throws IOException {
            number = in.readInt();
        }
    }

    static class Parent implements Serializable {
        private static final long serialVersionUID = 17;
        String label;
    }

    static final class Entry extends Parent {
        private static final long serialVersionUID = 23;
        int value;
        String text;
        Entry(int n, String shared) {
            value = n;
            text = label = shared;
        }
    }

    static final class Sender extends ObjectOutputStream {
        int calls;
        final boolean compact;
        Sender(String mode) throws IOException {
            super(System.out);
            compact = mode.equals("compact");
            if (mode.equals("legacy")) useProtocolVersion(PROTOCOL_VERSION_1);
        }
        @Override protected void writeClassDescriptor(ObjectStreamClass desc) throws IOException {
            calls++;
            if (compact) {
                writeByte(desc.forClass() == Entry.class ? 1 : desc.forClass() == Parent.class ? 2 : 3);
            } else {
                writeInt(0x10203040);
                super.writeClassDescriptor(desc);
                writeLong(desc.getSerialVersionUID());
            }
        }
    }

    static final class Receiver extends ObjectInputStream {
        int calls;
        ObjectStreamClass last;
        final String mode;
        Receiver(String mode) throws IOException {
            super(System.in);
            this.mode = mode;
        }
        @Override protected ObjectStreamClass readClassDescriptor()
                throws IOException, ClassNotFoundException {
            calls++;
            if (mode.equals("missing")) throw new ClassNotFoundException("missing");
            if (mode.equals("compact")) {
                int tag = readUnsignedByte();
                if (tag == 3) return last = ObjectStreamClass.lookup(Packet.class);
                if (tag != 1 && tag != 2) throw new IOException("invalid tag");
                return last = ObjectStreamClass.lookup(tag == 1 ? Entry.class : Parent.class);
            }
            boolean marked = !mode.equals("legacy");
            if (marked && readInt() != 0x10203040) throw new IOException("bad prefix");
            last = super.readClassDescriptor();
            if (last.forClass() != null) throw new IOException("bound too early");
            if (marked && readLong() != last.getSerialVersionUID()) throw new IOException("bad UID");
            return last;
        }
        @Override protected Class<?> resolveClass(ObjectStreamClass desc)
                throws IOException, ClassNotFoundException {
            if (desc != last) throw new IOException("descriptor identity");
            System.out.println(desc.getName() + " " + desc.getFields().length);
            return super.resolveClass(desc);
        }
    }

    public static void main(String[] args) throws Exception {
        String mode = args[1];
        if (args[0].equals("write")) {
            Sender out = new Sender(mode);
            Entry first = new Entry(42, "shared");
            out.writeObject(first);
            out.writeObject(new Entry(99, first.text));
            out.writeObject(first);
            out.writeObject(new Packet(157));
            out.writeObject("after packet");
            out.flush();
            if (out.calls != (mode.equals("legacy") ? 0 : 3)) throw new IOException("hook count");
        } else {
            Receiver in = new Receiver(mode);
            try {
                Entry first = (Entry) in.readObject();
                Entry second = (Entry) in.readObject();
                System.out.println(first.value + " " + second.value + " " + second.label);
                System.out.println(first.text == second.label && second.text == first.label);
                System.out.println(first == in.readObject());
                System.out.println(((Packet) in.readObject()).number);
                System.out.println(in.readObject());
                System.out.println(in.calls);
            } catch (InvalidClassException failure) {
                if (!mode.equals("missing")) throw failure;
                System.out.println(failure.getMessage());
                System.out.println(failure.getCause().getMessage());
            }
        }
    }
}
