import java.io.*;

public class FileTransferProbe {
    static final class Source extends FileInputStream {
        int reads;
        Source() throws IOException { super("source"); }
        public int read(byte[] bytes, int start, int length) throws IOException {
            reads++;
            return super.read(bytes, start, length);
        }
    }
    public static void main(String[] args) throws Exception {
        byte[] data = new byte[20001];
        for (int i = 0; i < data.length; i++) data[i] = (byte) (i * 31);
        try (FileOutputStream out = new FileOutputStream("source")) { out.write(data); }
        try (Source in = new Source(); FileOutputStream out = new FileOutputStream("dest")) {
            in.getChannel().position(17);
            out.write(99);
            System.out.println(in.transferTo(out));
            System.out.println(in.getChannel().position() + " " + out.getChannel().position());
            System.out.println(in.transferTo(out));
            System.out.println(in.reads == 0);
            in.getChannel().position(20000);
            ByteArrayOutputStream memory = new ByteArrayOutputStream();
            System.out.println(in.transferTo(memory));
            System.out.println(memory.toByteArray()[0]);
            System.out.println(in.reads > 0);
            try { in.transferTo(null); }
            catch (NullPointerException expected) { System.out.println("null"); }
        }
    }
}
