import java.io.BufferedOutputStream;
import java.io.ByteArrayInputStream;
import java.io.DataOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.Reader;
import java.io.Writer;

public class NullOutputStreamProbe {
    static void attempt(OutputStream out, int op) throws Exception {
        switch (op) {
            case 0: out.write(257); break;
            case 1: out.write(new byte[0]); break;
            case 2: out.write(new byte[] {1, 2, 3}, 1, 2); break;
            case 3: out.write(new byte[1], 1, 0); break;
            case 4: out.write(null); break;
            case 5: out.write(null, 0, 0); break;
            case 6: out.write(new byte[4], 3, Integer.MAX_VALUE); break;
            case 7: out.write(new byte[4], -1, 1); break;
            case 8: out.write(new byte[4], 0, -1); break;
            case 9: out.flush(); break;
            default: throw new AssertionError();
        }
    }

    public static void main(String[] args) throws Exception {
        OutputStream out = OutputStream.nullOutputStream();
        OutputStream other = OutputStream.nullOutputStream();
        System.out.println(out.getClass().getName());
        System.out.println(out == other);
        for (Class<?> type : new Class<?>[]{out.getClass(), Writer.nullWriter().getClass()}) {
            System.out.println(java.util.Arrays.toString(
                    type.getDeclaredMethod("write", int.class).getExceptionTypes()));
            System.out.println(java.util.Arrays.toString(
                    type.getDeclaredMethod("close").getExceptionTypes()));
        }
        System.out.println(InputStream.nullInputStream().transferTo(out));
        System.out.println(Reader.nullReader().transferTo(Writer.nullWriter()));
        System.out.println(new ByteArrayInputStream(new byte[8193]).transferTo(out));
        for (int round = 0; round < 2; round++) {
            for (int op = 0; op < 10; op++) {
                try {
                    attempt(out, op);
                    System.out.println(op + " ok");
                } catch (Exception e) {
                    System.out.println(op + " " + e);
                }
            }
            out.close();
            out.close();
        }
        try (DataOutputStream data = new DataOutputStream(new BufferedOutputStream(other, 8))) {
            data.writeInt(42);
            data.writeLong(-1);
            data.writeUTF("abc");
            data.flush();
            System.out.println(data.size());
        }
        try {
            other.write(0);
        } catch (Exception e) {
            System.out.println(e);
        }
    }
}
