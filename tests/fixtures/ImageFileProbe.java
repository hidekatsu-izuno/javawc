import java.io.*;
import java.nio.ByteOrder;
import javax.imageio.stream.*;

public class ImageFileProbe {
    static void save(ImageOutputStream out) throws IOException {
        try {
            out.writeInt(0x12345678);
            out.seek(1);
            out.writeByte(0);
            out.seek(0);
            System.out.println(out.readInt());
            System.out.println(out.length() + " " + out.isCachedFile());
        } finally { out.close(); }
    }

    static void load(ImageInputStream in) throws IOException {
        try {
            in.setByteOrder(ByteOrder.LITTLE_ENDIAN);
            System.out.println(in.readInt());
            in.seek(1);
            System.out.println(in.readUnsignedShort());
            System.out.println(in.length() + " " + in.isCachedFile());
        } finally { in.close(); }
    }

    public static void main(String[] args) throws Exception {
        File dir = new File(args.length == 0 ? "." : args[0]);
        File f = File.createTempFile("image", ".bin", dir);
        try {
            save(new FileImageOutputStream(f));
            load(new FileImageInputStream(f));
        } finally { f.delete(); }
        ByteArrayOutputStream sink = new ByteArrayOutputStream();
        save(new FileCacheImageOutputStream(sink, dir));
        load(new FileCacheImageInputStream(new ByteArrayInputStream(sink.toByteArray()), dir));
    }
}
