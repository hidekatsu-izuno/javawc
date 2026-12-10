import java.io.DataInput;
import java.io.DataOutput;
import java.io.Externalizable;
import java.io.IOException;
import java.io.ObjectInput;
import java.io.ObjectOutput;
import java.io.StringWriter;
import java.lang.reflect.Method;
import java.net.URI;
import java.util.Arrays;
import java.util.Collections;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.SimpleJavaFileObject;
import javax.tools.ToolProvider;

public final class ObjectIoInterfacesProbe {
    public static void main(String[] args) throws IOException, ClassNotFoundException {
        if (args.length != 0) {
            compileSource();
            return;
        }
        for (Class<?> type : new Class<?>[] {
                Externalizable.class, ObjectInput.class, ObjectOutput.class, DataInput.class, DataOutput.class}) {
            declarations(type);
        }
        dispatch();
    }

    private static void declarations(Class<?> type) {
        System.out.print(type.getName() + ":" + type.isInterface() + ":" + type.getDeclaredConstructors().length);
        for (Class<?> parent : type.getInterfaces()) {
            System.out.print(":" + parent.getName());
        }
        System.out.println();
        Method[] methods = type.getDeclaredMethods();
        String[] lines = new String[methods.length];
        for (int index = 0; index < methods.length; index++) {
            Method method = methods[index];
            StringBuilder description = new StringBuilder(method.getName()).append('(');
            for (Class<?> parameter : method.getParameterTypes()) {
                description.append(parameter.getName()).append(',');
            }
            description.append(')').append(method.getReturnType().getName()).append(':').append(method.getModifiers());
            for (Class<?> checked : method.getExceptionTypes()) {
                description.append(':').append(checked.getName());
            }
            lines[index] = description.toString();
        }
        for (int index = 1; index < lines.length; index++) {
            String line = lines[index];
            int position = index;
            while (position > 0 && lines[position - 1].compareTo(line) > 0) {
                lines[position] = lines[position - 1];
                position--;
            }
            lines[position] = line;
        }
        for (String line : lines) {
            System.out.println(line);
        }
    }

    private static void dispatch() throws IOException, ClassNotFoundException {
        Tape tape = new Tape();
        Externalizable record = new Sample(42, "payload");
        try (ObjectOutput output = tape) {
            record.writeExternal(output);
            output.flush();
        }
        Sample restored = new Sample();
        Externalizable destination = restored;
        try (ObjectInput input = tape) {
            destination.readExternal(input);
        }
        System.out.println(restored.number + ":" + restored.value + ":" + tape.flushes + ":" + tape.closes);

        DataOutput output = tape;
        output.write(9);
        output.write(new byte[] {10, 11});
        output.write(new byte[] {12, 13, 14}, 1, 2);
        ObjectInput input = tape;
        byte[] copies = new byte[3];
        System.out.println(input.read() + ":" + input.read(copies, 1, 1) + ":" + copies[1]);
        DataInput data = tape;
        data.readFully(copies, 0, 2);
        System.out.println(copies[0] + ":" + copies[1] + ":" + input.skip(1) + ":" + input.available());
        try {
            input.readObject();
        } catch (ClassNotFoundException exception) {
            System.out.println(exception.getMessage());
        }
    }

    private static void compileSource() {
        System.out.println(check("Valid", "Object apply(ObjectInput in) throws IOException, ClassNotFoundException {return in.readObject();}"));
        System.out.println(check("MissingClass", "Object apply(ObjectInput in) throws IOException {return in.readObject();}"));
        System.out.println(check("MissingIo", "void apply(DataOutput out) {out.writeInt(42);}"));
        System.out.println(check("Closed", "void apply(ObjectOutput out) throws IOException {out.close();}"));
    }

    private static boolean check(String name, String body) {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        DiagnosticCollector<JavaFileObject> diagnostics = new DiagnosticCollector<>();
        JavaFileObject source = new SimpleJavaFileObject(URI.create("string:///" + name + ".java"), JavaFileObject.Kind.SOURCE) {
            @Override public CharSequence getCharContent(boolean ignoreEncodingErrors) {
                return "import java.io.*; class " + name + " {" + body + "}";
            }
        };
        return compiler.getTask(new StringWriter(), null, diagnostics,
                Arrays.asList("-proc:none", "-d", "classes"), null, Collections.singletonList(source)).call();
    }

    public static final class Sample implements Externalizable {
        int number;
        String value;

        public Sample() {}

        Sample(int number, String value) {
            this.number = number;
            this.value = value;
        }

        @Override public void writeExternal(ObjectOutput output) throws IOException {
            output.writeInt(number);
            output.writeObject(value);
        }

        @Override public void readExternal(ObjectInput input) throws IOException, ClassNotFoundException {
            number = input.readInt();
            value = (String) input.readObject();
        }
    }

    private static final class Tape implements ObjectInput, ObjectOutput {
        private final byte[] tape = new byte[8];
        private int cursor;
        private int end;
        private Object object;
        private boolean hasObject;
        private long number;
        private String text;
        int flushes;
        int closes;

        @Override public void writeObject(Object value) {
            object = value;
            hasObject = true;
        }

        @Override public Object readObject() throws ClassNotFoundException {
            if (!hasObject) throw new ClassNotFoundException("empty object slot");
            hasObject = false;
            return object;
        }

        @Override public void write(int value) { tape[end++] = (byte) value; }
        @Override public void write(byte[] values) { write(values, 0, values.length); }
        @Override public void write(byte[] values, int offset, int length) {
            for (int index = 0; index < length; index++) write(values[offset + index]);
        }
        @Override public void writeBoolean(boolean value) { number = value ? 1 : 0; }
        @Override public void writeByte(int value) { number = value; }
        @Override public void writeShort(int value) { number = value; }
        @Override public void writeChar(int value) { number = value; }
        @Override public void writeInt(int value) { number = value; }
        @Override public void writeLong(long value) { number = value; }
        @Override public void writeFloat(float value) { number = Float.floatToRawIntBits(value); }
        @Override public void writeDouble(double value) { number = Double.doubleToRawLongBits(value); }
        @Override public void writeBytes(String value) { text = value; }
        @Override public void writeChars(String value) { text = value; }
        @Override public void writeUTF(String value) { text = value; }
        @Override public void flush() { flushes++; }
        @Override public void close() { closes++; }

        @Override public int read() { return cursor == end ? -1 : tape[cursor++] & 0xff; }
        @Override public int read(byte[] values) { return read(values, 0, values.length); }
        @Override public int read(byte[] values, int offset, int length) {
            int count = Math.min(end - cursor, length);
            for (int index = 0; index < count; index++) values[offset + index] = (byte) read();
            return count;
        }
        @Override public void readFully(byte[] values) throws IOException { readFully(values, 0, values.length); }
        @Override public void readFully(byte[] values, int offset, int length) throws IOException {
            if (read(values, offset, length) != length) throw new IOException("short read");
        }
        @Override public long skip(long length) { return skipBytes((int) length); }
        @Override public int skipBytes(int length) {
            int count = Math.min(end - cursor, length);
            cursor += count;
            return count;
        }
        @Override public int available() { return end - cursor; }
        @Override public boolean readBoolean() { return number != 0; }
        @Override public byte readByte() { return (byte) number; }
        @Override public int readUnsignedByte() { return (int) number & 0xff; }
        @Override public short readShort() { return (short) number; }
        @Override public int readUnsignedShort() { return (int) number & 0xffff; }
        @Override public char readChar() { return (char) number; }
        @Override public int readInt() { return (int) number; }
        @Override public long readLong() { return number; }
        @Override public float readFloat() { return Float.intBitsToFloat((int) number); }
        @Override public double readDouble() { return Double.longBitsToDouble(number); }
        @Override public String readLine() { return text; }
        @Override public String readUTF() { return text; }
    }
}
