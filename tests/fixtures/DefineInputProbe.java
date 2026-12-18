import java.io.InputStream;
import java.nio.ByteBuffer;

public class DefineInputProbe extends ClassLoader {
    public static class Body {
        public static int value() { return 42; }
    }

    private static void report(Throwable error) {
        System.out.println(error.getClass().getName() + " " + error.getMessage());
    }

    private void bytes(String name, byte[] data, int offset, int length) {
        try {
            System.out.println(defineClass(name, data, offset, length));
        } catch (Throwable error) {
            report(error);
        }
    }

    private void buffer(String name, ByteBuffer data) throws Exception {
        try {
            Class<?> type = defineClass(name, data, null);
            System.out.println(type.getMethod("value").invoke(null));
        } catch (LinkageError | SecurityException error) {
            report(error);
        }
        System.out.println(data.position() == data.limit() ? "consumed" : "position " + data.position());
    }

    public static void main(String[] args) throws Exception {
        DefineInputProbe loader = new DefineInputProbe();
        byte[] data = new byte[8];
        for (String name : new String[]{"java.lang.Bad/Name", "[I", "java.lang.Bad", "ok.Name", null}) {
            loader.bytes(name, null, 0, 0);
            loader.bytes(name, data, -1, 1);
            loader.bytes(name, data, 8, 1);
            loader.bytes(name, data, 1, -1);
            loader.bytes(name, data, Integer.MAX_VALUE, 2);
            loader.bytes(name, data, 0, 0);
        }
        byte[] padded = new byte[8192];
        int end = 5;
        String name = Body.class.getName();
        try (InputStream in = loader.getResourceAsStream(name + ".class")) {
            int n;
            while ((n = in.read(padded, end, padded.length - end)) > 0) end += n;
        }
        for (boolean direct : new boolean[]{false, true}) {
            ByteBuffer base = direct ? ByteBuffer.allocateDirect(end + 3) : ByteBuffer.allocate(end + 3);
            base.put(padded, 0, end);
            base.position(3);
            ByteBuffer slice = base.slice();
            slice.position(2);
            slice.limit(end - 3);
            for (boolean readOnly : new boolean[]{false, true}) {
                ByteBuffer view = readOnly ? slice.asReadOnlyBuffer() : slice.duplicate();
                new DefineInputProbe().buffer("java.lang.Bad/Name", view);
                view.position(2);
                new DefineInputProbe().buffer(name, view);
            }
        }
    }
}
