import java.io.*;
import java.util.Arrays;
import javax.crypto.*;
import javax.crypto.spec.*;

public class CipherStreamsProbe {
    static final class PlainInput extends CipherInputStream {
        PlainInput(InputStream in) { super(in); }
    }
    static final class PlainOutput extends CipherOutputStream {
        PlainOutput(OutputStream out) { super(out); }
    }
    static final class Sink extends ByteArrayOutputStream {
        int flushes;
        int closes;
        public void flush() { flushes++; }
        public void close() { closes++; }
    }

    static Cipher cipher(int mode) throws Exception {
        Cipher c = Cipher.getInstance("AES/CBC/PKCS5Padding");
        c.init(mode, new SecretKeySpec(new byte[16], "AES"), new IvParameterSpec(new byte[16]));
        return c;
    }

    public static void main(String[] args) throws Exception {
        Sink raw = new Sink();
        PlainOutput out = new PlainOutput(raw);
        out.write(255);
        out.write(new byte[]{1,2,3});
        out.write(new byte[]{0,4,5,0},1,2);
        out.flush();
        out.close();
        out.close();
        System.out.println(Arrays.toString(raw.toByteArray()));
        System.out.println(raw.flushes + " " + raw.closes);
        PlainInput in = new PlainInput(new ByteArrayInputStream(raw.toByteArray()));
        System.out.println(in.markSupported() + " " + in.available() + " " + in.skip(1));
        System.out.println(in.read() + " " + in.available() + " " + in.skip(-2) + " " + in.skip(2));
        byte[] slice = new byte[4];
        System.out.println(in.read(slice,1,2) + " " + Arrays.toString(slice));
        System.out.println(in.read(slice) + " " + slice[0] + " " + in.read() + " " + in.read());
        in.close();
        in.close();

        for (int length : new int[]{0,1,15,16,17,16387}) {
            byte[] data = new byte[length];
            for (int i = 0; i < length; i++) data[i] = (byte)(i * 13 + 9);
            Sink sink = new Sink();
            CipherOutputStream encrypted = new CipherOutputStream(sink, cipher(Cipher.ENCRYPT_MODE));
            if (length > 0) encrypted.write(data[0]);
            if (length > 1) encrypted.write(data,1,length-1);
            encrypted.flush();
            encrypted.close();
            encrypted.close();
            byte[] bytes = sink.toByteArray();
            System.out.println(bytes.length + " " + Arrays.equals(bytes, cipher(Cipher.ENCRYPT_MODE).doFinal(data)));
            try (CipherInputStream decoded = new CipherInputStream(
                    new ByteArrayInputStream(bytes), cipher(Cipher.DECRYPT_MODE))) {
                System.out.println(Arrays.equals(decoded.readAllBytes(), data));
            }
        }
        byte[] truncated = new byte[]{1,2,3};
        try (CipherInputStream bad = new CipherInputStream(
                new ByteArrayInputStream(truncated), cipher(Cipher.DECRYPT_MODE))) {
            bad.read();
            throw new AssertionError();
        } catch (IOException expected) {
            System.out.println(expected.getCause() instanceof IllegalBlockSizeException);
        }
        Sink sink = new Sink();
        try (CipherOutputStream bad = new CipherOutputStream(sink, cipher(Cipher.DECRYPT_MODE))) {
            bad.write(truncated);
        }
        System.out.println(sink.size() + " " + sink.closes);
    }
}
