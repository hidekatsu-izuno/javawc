import java.awt.color.ColorSpace;
import java.awt.image.*;
import java.util.Arrays;

public class IndexedConversionProbe {
    static void convert(ColorConvertOp op, BufferedImage src, BufferedImage dst) {
        if (op.filter(src, dst) != dst) throw new AssertionError();
        System.out.println(Arrays.toString(dst.getRaster().getSamples(
                0, 0, dst.getWidth(), dst.getHeight(), 0, (int[]) null)));
    }

    public static void main(String[] args) {
        ColorConvertOp rgb = new ColorConvertOp(ColorSpace.getInstance(ColorSpace.CS_sRGB), null);
        ColorConvertOp gray = new ColorConvertOp(ColorSpace.getInstance(ColorSpace.CS_GRAY), null);
        BufferedImage src = new BufferedImage(4, 2, BufferedImage.TYPE_INT_ARGB);
        src.setRGB(0, 0, 4, 2, new int[] {
                0xffff0000, 0xff00ff00, 0xff0000ff, 0xffffffff,
                0x00ffffff, 0xff000000, 0x80000000, 0xffffffff
        }, 0, 4);
        BufferedImage indexed = new BufferedImage(4, 2, BufferedImage.TYPE_BYTE_INDEXED);
        for (int i = 0; i < 4; i++) indexed.setRGB(i, 1, 0xffffffff);
        convert(rgb, src, indexed);
        convert(rgb, indexed, new BufferedImage(3, 1, BufferedImage.TYPE_BYTE_INDEXED));
        convert(gray, src, new BufferedImage(5, 3, BufferedImage.TYPE_BYTE_BINARY));
        byte[] r = {0, 0, -1, 0, -1};
        byte[] g = {0, 0, -1, -1, 0};
        byte[] b = {0, -1, -1, 0, 0};
        IndexColorModel palette = new IndexColorModel(8, 5, r, g, b);
        convert(rgb, src, new BufferedImage(4, 2, BufferedImage.TYPE_BYTE_INDEXED, palette));
        try {
            new ColorConvertOp(null).filter(src, indexed);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("undefined");
        }
    }
}
