// Reference-side data only. Use the JDK's own linear RGB profile to
// distinguish color conversion from interpreting the same bytes as sRGB.
import java.awt.color.ColorSpace;
import java.awt.color.ICC_Profile;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Paths;

public class ImageBmpProfileWriter {
    static byte[] multiStage(byte[] base, boolean reverse) {
        ByteBuffer forward = ImageJpegIccWriter.multiStage(ImageJpegIccWriter.lutProfile(base, true));
        if (!reverse) return forward.array(); // mAB paired with mft2
        int start = forward.capacity();
        // A separate mBA tag. Apply the matrix before the asymmetric grid.
        ByteBuffer p = ByteBuffer.allocate(start + 280);
        p.put(forward.array()).putInt(0, p.capacity()).putInt(160, start).putInt(164, 280);
        p.put(forward.array(), forward.getInt(148), 280);
        p.putInt(start, 0x6d424120);
        p.position(start + 136);
        for (int r = 0; r < 2; r++) for (int g = 0; g < 3; g++) for (int b = 0; b < 4; b++)
            p.putShort((short)(b*20000)).putShort((short)(g*31000)).putShort((short)(r*65000));
        return p.array();
    }

    static byte[] floating(byte[] base, boolean lab) {
        ByteBuffer forward = ImageJpegIccWriter.floatingProfile(ImageJpegIccWriter.lutProfile(base, true), lab);
        int start = forward.capacity();
        ByteBuffer p = ByteBuffer.allocate(start + 84);
        p.put(forward.array()).putInt(0, p.capacity());
        p.putInt(156, 0x42324430).putInt(160, start).putInt(164, 84);
        p.putInt(0x6d706574).putInt(0).putInt(0x00030003).putInt(1).putInt(24).putInt(60);
        p.putInt(0x6d617466).putInt(0).putInt(0x00030003);
        float[] scale = lab ? new float[]{.01f, .003f, .003f} : new float[]{.9f, .75f, 1};
        for (int i = 0; i < 9; i++) p.putFloat(i % 4 == 0 ? scale[i/4] : 0);
        p.putFloat(0).putFloat(lab ? .5f : .01f).putFloat(lab ? .5f : 0);
        // OpenJDK's ICC_ColorSpace also requires integer fallback tags.
        // Reuse the LUT16 body already present before the floating stages.
        ByteBuffer tags = ByteBuffer.allocate(p.capacity() + 24);
        tags.put(p.array(), 0, 128).putInt(0, tags.capacity()).putInt(5);
        tags.put(p.array(), 132, 36);
        tags.put(ImageJpegIccWriter.lutProfile(base, true).array(), 144, 24);
        tags.put(p.array(), 168, p.capacity() - 168);
        for (int i = 136; i < 196; i += 12) tags.putInt(i, tags.getInt(i) + 24);
        return tags.array();
    }

    public static void main(String[] args) throws Exception {
        ICC_Profile.getInstance(ColorSpace.CS_LINEAR_RGB).write("linear.icc");
        // Share the JPEG generator's idea of swapping colorants. The raster
        // must remain unchanged even though the displayed color changes.
        byte[] data = ICC_Profile.getInstance(ColorSpace.CS_sRGB).getData();
        Files.write(Paths.get("lut8.icc"), ImageJpegIccWriter.lutProfile(data, false).array());
        Files.write(Paths.get("lut16.icc"), ImageJpegIccWriter.lutProfile(data, true).array());
        Files.write(Paths.get("mixed.icc"), multiStage(data, false));
        Files.write(Paths.get("paired.icc"), multiStage(data, true));
        Files.write(Paths.get("float-xyz.icc"), floating(data, false));
        Files.write(Paths.get("float-lab.icc"), floating(data, true));
        ByteBuffer p = ByteBuffer.wrap(data);
        int red = -1, blue = -1;
        for (int i = 0; i < p.getInt(128); i++) {
            int tag = 132 + 12 * i;
            if (p.getInt(tag) == ICC_Profile.icSigRedColorantTag) red = tag + 4;
            if (p.getInt(tag) == ICC_Profile.icSigBlueColorantTag) blue = tag + 4;
        }
        int tmp = p.getInt(red);
        p.putInt(red, p.getInt(blue)).putInt(blue, tmp);
        Files.write(Paths.get("swapped.icc"), data);
        // Exercise all five parametric curve layouts, including a nonzero
        // linear section. Reuse the storage of the original sampled curves.
        double[][] params = {
            {2.2}, {2.0, 1, 0}, {1.8, 1, 0, 0},
            {2, 1, 0, .25, .25}, {2, 1, 0, .25, .25, .01, .01}
        };
        for (int variant = 0; variant < 2; variant++) {
            for (int i = 0; i < p.getInt(128); i++) {
                int tag = 132 + 12 * i;
                int channel;
                switch (p.getInt(tag)) {
                    case ICC_Profile.icSigRedTRCTag: channel = 0; break;
                    case ICC_Profile.icSigGreenTRCTag: channel = 1; break;
                    case ICC_Profile.icSigBlueTRCTag: channel = 2; break;
                    default: continue;
                }
                int kind = (variant * 3 + channel) % params.length;
                int offset = p.getInt(tag + 4);
                p.putInt(tag + 8, 12 + 4 * params[kind].length);
                p.putInt(offset, 0x70617261).putInt(offset + 8, kind << 16);
                for (int j = 0; j < params[kind].length; j++)
                    p.putInt(offset + 12 + j*4, (int)Math.round(params[kind][j]*65536));
            }
            Files.write(Paths.get("param" + variant + ".icc"), data);
        }
    }
}
