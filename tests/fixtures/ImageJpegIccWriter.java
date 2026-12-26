// OpenJDK-only generator. Keep the compressed pixels identical across profiles.
import java.awt.color.ColorSpace;
import java.awt.color.ICC_Profile;
import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.FileOutputStream;
import javax.imageio.ImageIO;
import java.nio.ByteBuffer;

public class ImageJpegIccWriter {
    static void part(DataOutputStream out, byte[] bytes, int start, int length,
                     int number, int count) throws Exception {
        out.writeShort(0xffe2);
        out.writeShort(length + 16);
        out.writeBytes("ICC_PROFILE");
        out.writeByte(0);
        out.writeByte(number);
        out.writeByte(count);
        out.write(bytes, start, length);
    }

    static int find(ByteBuffer profile, int tag) {
        for (int i = 0; i < profile.getInt(128); i++) {
            int pos = 132 + i * 12;
            if (profile.getInt(pos) == tag) return pos;
        }
        throw new AssertionError(tag);
    }

    static void custom(byte[] jpeg, int offset, byte[] profile, boolean swap) throws Exception {
        // Give the red channel an independent gamma of two. Allocate its own
        // tag body since the JDK may share identical TRC data across channels.
        int start = (profile.length + 3) & ~3;
        ByteBuffer b = ByteBuffer.allocate(start + 16);
        b.put(profile);
        b.putInt(0, b.capacity());
        int red = find(b, ICC_Profile.icSigRedTRCTag);
        b.putInt(red + 4, start).putInt(red + 8, 16);
        b.putInt(start, 0x63757276).putInt(start + 8, 1).putShort(start + 12, (short)512);
        if (swap) {
            int r = find(b, ICC_Profile.icSigRedColorantTag) + 4;
            int g = find(b, ICC_Profile.icSigGreenColorantTag) + 4;
            int tmp = b.getInt(r);
            b.putInt(r, b.getInt(g)).putInt(g, tmp);
        }
        try (DataOutputStream file = new DataOutputStream(
                new FileOutputStream(swap ? "matrix.jpg" : "curves.jpg"))) {
            file.write(jpeg, 0, offset);
            part(file, b.array(), 0, b.capacity(), 1, 1);
            file.write(jpeg, offset, jpeg.length - offset);
        }
    }

    public static void main(String[] args) throws Exception {
        BufferedImage image = new BufferedImage(32, 8, BufferedImage.TYPE_INT_RGB);
        int[] levels = {16, 64, 128, 192};
        for (int y = 0; y < 8; y++)
            for (int x = 0; x < 32; x++)
                image.setRGB(x, y, levels[x / 8] * 0x010101);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        ImageIO.write(image, "jpeg", out);
        byte[] jpeg = out.toByteArray();
        if ((jpeg[3] & 255) != 0xe0) throw new AssertionError("missing JFIF");
        int offset = 4 + ((jpeg[4] & 255) << 8) + (jpeg[5] & 255);
        for (int space : new int[]{ColorSpace.CS_sRGB, ColorSpace.CS_GRAY, ColorSpace.CS_LINEAR_RGB}) {
            byte[] profile = ICC_Profile.getInstance(space).getData();
            if (profile.length > 65519) throw new AssertionError("profile exceeds one APP2 segment");
            try (DataOutputStream file = new DataOutputStream(new FileOutputStream(space + ".jpg"))) {
                file.write(jpeg, 0, offset);
                part(file, profile, 0, profile.length, 1, 1);
                file.write(jpeg, offset, jpeg.length - offset);
            }
            if (space == ColorSpace.CS_LINEAR_RGB) {
                custom(jpeg, offset, profile, false);
                custom(jpeg, offset, profile, true);
                try (DataOutputStream file = new DataOutputStream(new FileOutputStream("split.jpg"))) {
                    file.write(jpeg, 0, offset);
                    part(file, profile, 0, 137, 1, 2);
                    part(file, profile, 137, profile.length - 137, 2, 2);
                    file.write(jpeg, offset, jpeg.length - offset);
                }
            }
        }
    }
}
