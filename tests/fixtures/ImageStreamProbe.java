import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.nio.ByteOrder;
import java.util.Arrays;
import javax.imageio.stream.*;

public class ImageStreamProbe {
    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream sink = new ByteArrayOutputStream();
        ImageOutputStream out = new MemoryCacheImageOutputStream(sink);
        System.out.println(out.isCached() + " " + out.isCachedMemory() + " " + out.isCachedFile());
        out.writeInt(0x12345678);
        out.setByteOrder(ByteOrder.LITTLE_ENDIAN);
        out.writeShort(0xcafe);
        out.writeLong(0x1122334455667788L);
        out.writeFloat(3.5f);
        out.writeDouble(-1.25);
        out.writeUTF("X\u0000\u3042");
        out.writeInts(new int[]{0, -1, 12345}, 1, 2);
        out.writeBits(0x1f, 5);
        System.out.println(out.getStreamPosition() + " " + out.getBitOffset());
        out.writeBit(1);
        out.writeBits(2, 2);
        out.writeBytes("abc\rxy\n");
        out.seek(1);
        out.writeByte(255);
        System.out.println(out.length() + " " + out.getStreamPosition());
        out.flushBefore(2);
        System.out.println(out.getFlushedPosition() + " " + sink.size());
        out.close();
        System.out.println(sink.size());

        ImageInputStream in = new MemoryCacheImageInputStream(new ByteArrayInputStream(sink.toByteArray()));
        System.out.println(in.getByteOrder() + " " + in.length());
        in.mark();
        System.out.println(in.readInt());
        in.setByteOrder(ByteOrder.LITTLE_ENDIAN);
        System.out.println(in.readUnsignedShort() + " " + in.readLong());
        System.out.println(in.readFloat() + " " + in.readDouble());
        System.out.println(in.readUTF());
        int[] numbers = new int[3];
        in.readFully(numbers, 1, 2);
        System.out.println(Arrays.toString(numbers));
        System.out.println(in.readBits(5) + " " + in.getBitOffset());
        in.mark();
        System.out.println(in.readBit() + " " + in.readBits(2));
        in.reset();
        System.out.println(in.readBits(3));
        System.out.println(in.readLine() + " " + in.readLine() + " " + in.readLine());
        try { in.readByte(); } catch (EOFException eof) { System.out.println("eof"); }
        in.reset();
        IIOByteBuffer buffer = new IIOByteBuffer(null, 0, 0);
        in.readBytes(buffer, 4);
        System.out.println(Arrays.toString(buffer.getData()) + " " + buffer.getOffset() + " " + buffer.getLength());
        in.flush();
        try { in.seek(0); } catch (IndexOutOfBoundsException ex) { System.out.println("flushed"); }
        in.close();
        try { in.read(); } catch (IOException ex) { System.out.println("closed"); }
    }
}
