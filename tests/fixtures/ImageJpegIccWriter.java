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

    // Floating D2B0 elements use physical XYZ or Lab units, unlike A2B0.
    static ByteBuffer floatingProfile(ByteBuffer base, boolean lab) {
        int start = base.capacity();
        int length = lab ? 32 + 124 + 60 : 24 + 60;
        ByteBuffer m = ByteBuffer.allocate(start + length);
        m.put(base.array()).putInt(0, m.capacity()).putInt(8, 0x04300000);
        m.putInt(20, lab ? 0x4c616220 : 0x58595a20);
        m.putInt(144, 0x44324230).putInt(148, start).putInt(152, length);
        m.putInt(0x6d706574).putInt(0).putInt(0x00030003).putInt(lab ? 2 : 1);
        if (lab) {
            m.putInt(32).putInt(124).putInt(156).putInt(60);
            m.putInt(0x636c7574).putInt(0).putInt(0x00030003);
            m.putInt(0x02020200).putLong(0).putInt(0);
            for (int r = 0; r < 2; ++r) for (int g = 0; g < 2; ++g) for (int b = 0; b < 2; ++b)
                m.putFloat(30*r + 35*g + 20*b).putFloat(12*g).putFloat(-10*b);
        } else m.putInt(24).putInt(60);
        m.putInt(0x6d617466).putInt(0).putInt(0x00030003);
        float[] diagonal = lab ? new float[]{1,1,1} : new float[]{0.75f,0.8f,0.7f};
        for (int i = 0; i < 9; i++) m.putFloat(i % 4 == 0 ? diagonal[i/4] : 0);
        m.putFloat(lab ? 5 : 0.01f).putFloat(0).putFloat(0);
        return m;
    }

    static void floating(byte[] jpeg, int offset, ByteBuffer base, boolean lab) throws Exception {
        int start = base.capacity();
        ByteBuffer m = floatingProfile(base, lab);
        try (DataOutputStream out = new DataOutputStream(new FileOutputStream(
                lab ? "float-lab.jpg" : "float-xyz.jpg"))) {
            out.write(jpeg, 0, offset);
            part(out, m.array(), 0, m.capacity(), 1, 1);
            out.write(jpeg, offset, jpeg.length - offset);
        }
        if (!lab) {
            // Segmented curves feeding the same XYZ matrix. The red curve
            // interpolates from the preceding formula's value at 0.25.
            ByteBuffer c = ByteBuffer.allocate(start + 312);
            c.put(m.array(), 0, start + 16).putInt(0, c.capacity()).putInt(152, 312);
            c.putInt(start + 12, 2).putInt(32).putInt(220).putInt(252).putInt(60);
            c.putInt(0x63767374).putInt(0).putInt(0x00030003);
            c.putInt(36).putInt(96).putInt(132).putInt(44).putInt(176).putInt(44);
            c.putInt(0x63757266).putInt(0).putInt(0x00030000).putFloat(.25f).putFloat(.75f);
            c.putInt(0x70617266).putLong(0).putFloat(2).putFloat(1).putFloat(0).putFloat(0);
            c.putInt(0x73616d66).putInt(0).putInt(2).putFloat(.4f).putFloat(.75f);
            c.putInt(0x70617266).putLong(0).putFloat(1).putFloat(1).putFloat(0).putFloat(0);
            c.putInt(0x63757266).putInt(0).putInt(0x00010000);
            c.putInt(0x70617266).putInt(0).putInt(0x00010000);
            c.putFloat(1).putFloat(1).putFloat(9).putFloat(1).putFloat(0);
            c.putInt(0x63757266).putInt(0).putInt(0x00010000);
            c.putInt(0x70617266).putInt(0).putInt(0x00020000);
            c.putFloat(1).putFloat(2).putFloat(1).putFloat(0).putFloat(-1);
            c.put(m.array(), start + 24, 60);
            try (DataOutputStream out = new DataOutputStream(new FileOutputStream("float-curves.jpg"))) {
                out.write(jpeg, 0, offset);
                part(out, c.array(), 0, c.capacity(), 1, 1);
                out.write(jpeg, offset, jpeg.length - offset);
            }
        }
        if (lab) {
            // An oversized declaration with a complete element is tolerated.
            m.putInt(start + 20, 0x7fffffff);
            try (DataOutputStream out = new DataOutputStream(new FileOutputStream("long-float.jpg"))) {
                out.write(jpeg, 0, offset);
                part(out, m.array(), 0, m.capacity(), 1, 1);
                out.write(jpeg, offset, jpeg.length - offset);
            }
            // The CLUT itself now requires more samples than the tag contains.
            m.putInt(start + 20, 124).putInt(start + 44, 0x03030300);
            try (DataOutputStream out = new DataOutputStream(new FileOutputStream("bad-float.jpg"))) {
                out.write(jpeg, 0, offset);
                part(out, m.array(), 0, m.capacity(), 1, 1);
                out.write(jpeg, offset, jpeg.length - offset);
            }
        }
    }

    // Small input profiles with a non-identity three-dimensional grid.
    // Input and output curves are identity. The middle grid point tests
    // interpolation independently from the endpoints.
    static ByteBuffer lutProfile(byte[] base, boolean wide) {
        int count = wide ? 2 : 256;
        int length = (wide ? 52 : 48) + (6 * count + 81) * (wide ? 2 : 1);
        ByteBuffer p = ByteBuffer.allocate((188 + length + 3) & ~3);
        p.put(base, 0, 128);
        p.putInt(0, p.capacity()).putInt(8, 0x02100000).putInt(12, 0x73636e72);
        p.putInt(20, wide ? 0x58595a20 : 0x4c616220);
        p.putInt(64, 0);
        p.putInt(3).putInt(0x77747074).putInt(168).putInt(20);
        // The JDK checks the reverse direction before enabling conversion.
        p.putInt(0x41324230).putInt(188).putInt(length);
        p.putInt(0x42324130).putInt(188).putInt(length);
        p.putInt(0x58595a20).putInt(0).putInt(63190).putInt(65536).putInt(54061);
        p.putInt(wide ? 0x6d667432 : 0x6d667431).putInt(0).putInt(0x03030300);
        for (int i = 0; i < 9; i++) p.putInt(i % 4 == 0 ? 65536 : 0);
        if (wide) p.putShort((short)count).putShort((short)count);
        for (int pass = 0; pass < 2; pass++) {
            for (int c = 0; c < 3; c++) for (int i = 0; i < count; i++) {
                if (wide) p.putShort((short)(i * 65535)); else p.put((byte)i);
            }
            if (pass == 1) break;
            for (int r = 0; r < 3; r++) for (int g = 0; g < 3; g++) for (int b = 0; b < 3; b++) {
                int v = r * r + 2 * g + b;
                if (wide) p.putShort((short)(3100*v)).putShort((short)(3200*v)).putShort((short)(2650*v));
                else p.put((byte)(20*v)).put((byte)(128+6*g)).put((byte)(128-5*b));
            }
        }
        return p;
    }

    static ByteBuffer multiStage(ByteBuffer p) {
        // AToB with shared identity curves, an asymmetric 2x3x4 grid,
        // and an affine transform after the grid.
        int start = p.capacity();
        ByteBuffer m = ByteBuffer.allocate(start + 280);
        m.put(p.array()).putInt(0, m.capacity()).putInt(8, 0x04300000);
        m.putInt(148, start).putInt(152, 280);
        m.putInt(0x6d414220).putInt(0).putInt(0x03030000);
        m.putInt(32).putInt(68).putInt(32).putInt(116).putInt(32);
        for (int i = 0; i < 3; i++) m.putInt(0x63757276).putLong(0);
        for (int i = 0; i < 9; i++) m.putInt(i % 4 == 0 ? 32768 : 0);
        m.putInt(200).putInt(200).putInt(200);
        m.putInt(0x02030400).putLong(0).putInt(0).putInt(0x02000000);
        for (int r = 0; r < 2; r++) for (int g = 0; g < 3; g++) for (int b = 0; b < 4; b++) {
            int v = r * 6 + g * 3 + b * 2;
            m.putShort((short)(v*3200)).putShort((short)(v*3300)).putShort((short)(v*2700));
        }
        return m;
    }

    static void lut(byte[] jpeg, int offset, byte[] base, boolean wide) throws Exception {
        ByteBuffer p = lutProfile(base, wide);
        try (DataOutputStream file = new DataOutputStream(new FileOutputStream(wide ? "lut16.jpg" : "lut8.jpg"))) {
            file.write(jpeg, 0, offset);
            part(file, p.array(), 0, p.capacity(), 1, 1);
            file.write(jpeg, offset, jpeg.length - offset);
        }
        if (wide) {
            floating(jpeg, offset, p, false);
            floating(jpeg, offset, p, true);
            int start = p.capacity();
            ByteBuffer m = multiStage(p);
            try (DataOutputStream file = new DataOutputStream(new FileOutputStream("mab.jpg"))) {
                file.write(jpeg, 0, offset);
                part(file, m.array(), 0, m.capacity(), 1, 1);
                file.write(jpeg, offset, jpeg.length - offset);
            }
            // The declared grid does not fit inside its tag.
            m.putInt(start + 116, 0xffffff00);
            try (DataOutputStream file = new DataOutputStream(new FileOutputStream("bad-grid.jpg"))) {
                file.write(jpeg, 0, offset);
                part(file, m.array(), 0, m.capacity(), 1, 1);
                file.write(jpeg, offset, jpeg.length - offset);
            }
            // Retain A2B0 but hide B2A0. A forward-only profile is ignored.
            p.putInt(128, 2);
            try (DataOutputStream file = new DataOutputStream(new FileOutputStream("forward.jpg"))) {
                file.write(jpeg, 0, offset);
                part(file, p.array(), 0, p.capacity(), 1, 1);
                file.write(jpeg, offset, jpeg.length - offset);
            }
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
                lut(jpeg, offset, profile, false);
                lut(jpeg, offset, profile, true);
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
