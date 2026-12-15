import java.io.*;
import java.lang.invoke.MethodHandle;
import sun.reflect.ReflectionFactory;

public class SerializationDefaultsProbe {
    static final ReflectionFactory RF = ReflectionFactory.getReflectionFactory();
    static class Output extends ObjectOutputStream {
        Output(OutputStream out) throws IOException { super(out); }
        @Override public PutField putFields() throws IOException {
            System.out.println("putFields");
            return super.putFields();
        }
        @Override public void writeFields() throws IOException {
            System.out.println("writeFields");
            super.writeFields();
        }
    }
    static class Input extends ObjectInputStream {
        Input(InputStream in) throws IOException { super(in); }
        @Override public GetField readFields() throws IOException, ClassNotFoundException {
            System.out.println("readFields");
            return super.readFields();
        }
    }
    static class Data implements Serializable {
        private static final long serialVersionUID = 1L;
        int n = 48;
        long l = -10000000000L;
        boolean on = true;
        float f = 1.5f;
        double d = -2.5;
        byte b = -12;
        short s = 400;
        char c = 'x';
        String text = "value";
        transient int omitted = 9;
        private void writeObject(ObjectOutputStream out) throws IOException {
            try {
                RF.defaultWriteObjectForSerialization(Data.class).invokeExact(this, out);
            } catch (Throwable t) { throw new IOException(t); }
        }
        private void readObject(ObjectInputStream in) throws IOException {
            try {
                RF.defaultReadObjectForSerialization(Data.class).invokeExact(this, in);
            } catch (Throwable t) { throw new IOException(t); }
        }
    }
    static class Selected implements Serializable {
        private static final long serialVersionUID = 1L;
        private static final ObjectStreamField[] serialPersistentFields = {
            new ObjectStreamField("kept", long.class)
        };
        transient long kept = 42;
        int excluded = 17;
        private void writeObject(ObjectOutputStream out) throws IOException {
            try {
                RF.defaultWriteObjectForSerialization(Selected.class).invokeExact(this, out);
            } catch (Throwable t) { throw new IOException(t); }
        }
        private void readObject(ObjectInputStream in) throws IOException {
            try {
                RF.defaultReadObjectForSerialization(Selected.class).invokeExact(this, in);
            } catch (Throwable t) { throw new IOException(t); }
        }
    }
    static class Persistent implements Serializable {
        private static final ObjectStreamField[] serialPersistentFields = {
            new ObjectStreamField("absent", int.class)
        };
    }
    static class Empty implements Serializable {
        private static final ObjectStreamField[] serialPersistentFields = {};
    }
    abstract static class External implements Externalizable {}
    record Point(int x) implements Serializable {}
    enum Flag { ON }
    static void check(Class<?> type) {
        MethodHandle read = RF.defaultReadObjectForSerialization(type);
        MethodHandle write = RF.defaultWriteObjectForSerialization(type);
        System.out.println((read != null) + " " + (write != null));
    }
    public static void main(String[] args) throws Throwable {
        if (args.length != 0) {
            try (InputStream in = ReflectionFactory.class.getResourceAsStream("ReflectionFactory.class")) {
                System.out.write(in.readAllBytes());
                System.out.flush();
            }
            return;
        }
        check(Data.class);
        check(Object.class);
        check(Serializable.class);
        check(External.class);
        check(String.class);
        check(int[].class);
        check(Point.class);
        check(Flag.class);
        check(Persistent.class);
        check(Empty.class);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ObjectOutputStream out = new Output(bytes);
        out.writeObject(new Data());
        out.writeObject(new Selected());
        out.close();
        ObjectInputStream in = new Input(new ByteArrayInputStream(bytes.toByteArray()));
        Data v = (Data)in.readObject();
        System.out.println(v.n + " " + v.l + " " + v.on + " " + v.f + " " + v.d);
        System.out.println(v.b + " " + v.s + " " + v.c + " " + v.text + " " + v.omitted);
        Selected selected = (Selected)in.readObject();
        System.out.println(selected.kept + " " + selected.excluded);
        try {
            RF.defaultReadObjectForSerialization(Data.class).invokeExact(new Data(), in);
        } catch (NotActiveException expected) {
            System.out.println("inactive read");
        }
        try {
            RF.defaultWriteObjectForSerialization(Data.class).invokeExact(new Data(), out);
        } catch (NotActiveException expected) {
            System.out.println("inactive");
        }
    }
}
