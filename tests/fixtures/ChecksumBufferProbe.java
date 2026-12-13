import java.nio.ByteBuffer;
import java.util.zip.*;

public final class ChecksumBufferProbe {
    static class Custom implements Checksum {
        long value;
        public void update(int b) { value += b & 255; }
        public void update(byte[] bytes, int off, int len) {
            System.out.println("range " + off + " " + len);
            for (int i=off; i<off+len; i++) update(bytes[i]);
        }
        public long getValue() { return value; }
        public void reset() { value = 0; }
    }

    static void compare(Checksum sum, ByteBuffer buffer) {
        buffer.position(5);
        buffer.limit(36001);
        sum.reset();
        sum.update(buffer);
        sum.update(buffer);
        System.out.println(sum.getValue() + " " + buffer.position() + " " + buffer.limit());
    }

    public static void main(String[] args) throws Exception {
        byte[] data = new byte[40017];
        for (int i=0; i<data.length; i++) data[i]=(byte)(i*97);
        System.arraycopy(data, 0, CheckedStreamProbe.data, 0, data.length);
        CheckedStreamProbe.streams(new CRC32C());
        for (Checksum sum : new Checksum[]{new Adler32(),new CRC32(),new CRC32C(),new Custom()}) {
            sum.update("123456789".getBytes("UTF-8"));
            System.out.println(sum.getValue());
            ByteBuffer slice = ByteBuffer.wrap(data, 7, data.length-7).slice();
            compare(sum, slice);
            compare(sum, slice.asReadOnlyBuffer());
            ByteBuffer direct = ByteBuffer.allocateDirect(data.length-7);
            direct.put(data,7,data.length-7);
            compare(sum, direct);
        }
    }
}
