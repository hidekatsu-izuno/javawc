import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.IOException;
import java.lang.invoke.*;
import java.lang.reflect.*;

public class DefinedArchiveMemberProbe extends ClassLoader {
    private final int base;
    public DefinedArchiveMemberProbe() { this(0); }
    public DefinedArchiveMemberProbe(int base) { this.base = base; }
    public int plus(int value) throws IOException { return base + value; }
    public static int twice(int value) { return 2 * value; }
    private int hidden() { return base; }

    // The application class is resolved through the parent loader at execution time.
    public static class Reader {
        public static void visit() throws Throwable {
            Class<?> type = DefinedArchiveMemberProbe.class;
            System.out.println(type.getDeclaredConstructors().length);
            Constructor<?> ctor = type.getConstructor(int.class);
            System.out.println(ctor.getDeclaringClass() == type);
            Object instance = ctor.newInstance(9);
            Method method = type.getMethod("plus", int.class);
            System.out.println(method.getExceptionTypes()[0].getName());
            System.out.println(method.invoke(instance, 3));
            System.out.println(type.getDeclaredMethod("twice", int.class).invoke(null, 7));
            // main has no further uses of Reader. Its active frame must
            // retain the defining class across a collection.
            System.gc();
            Method hidden = type.getDeclaredMethod("hidden");
            try { hidden.invoke(instance); }
            catch (IllegalAccessException expected) { System.out.println("private"); }
            hidden.setAccessible(true);
            System.out.println(hidden.invoke(instance));
            MethodHandles.Lookup lookup = MethodHandles.lookup();
            MethodType signature = MethodType.methodType(int.class, int.class);
            System.out.println((int) lookup.findStatic(type, "twice", signature).invokeExact(11));
            System.out.println((int) lookup.findVirtual(type, "plus", signature).invoke(instance, 15));
        }
    }

    private Class<?> reader() throws Exception {
        try (InputStream source = getResourceAsStream("Reader.bin")) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] block = new byte[4096];
            int n;
            while ((n = source.read(block)) != -1) bytes.write(block, 0, n);
            byte[] data = bytes.toByteArray();
            return defineClass("DefinedArchiveMemberProbe$Reader", data, 0, data.length);
        }
    }

    public static void main(String[] args) throws Exception {
        Class<?> reader = new DefinedArchiveMemberProbe().reader();
        reader.getMethod("visit").invoke(null);
    }
}
