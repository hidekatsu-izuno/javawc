import java.awt.color.*;
import java.awt.image.*;
import java.util.Arrays;

public class PhotoYccProbe {
    static void show(Raster r) {
        int[] sample = r.getPixels(r.getMinX(), r.getMinY(), r.getWidth(), r.getHeight(), (int[])null);
        System.out.println(Arrays.toString(sample));
    }
    public static void main(String[] args) {
        ColorSpace rgb = ColorSpace.getInstance(ColorSpace.CS_sRGB);
        ICC_Profile p = ICC_Profile.getInstance(ColorSpace.CS_PYCC);
        ICC_ColorSpace ycc = new ICC_ColorSpace(ICC_Profile.getInstance(p.getData()));
        BufferedImage image = new BufferedImage(4, 2, BufferedImage.TYPE_INT_RGB);
        image.setRGB(0,0,4,2,new int[]{0,0xffffff,0xff0000,0x00ff00,
                0x0000ff,0x808080,0x4589bc,0x102030},0,4);
        ColorConvertOp forward = new ColorConvertOp(rgb,ycc,null);
        ColorConvertOp reverse = new ColorConvertOp(ycc,rgb,null);
        WritableRaster raw = forward.filter(image.getRaster().createTranslatedChild(3,-4),null);
        show(raw);
        show(reverse.filter(raw,null));
        BufferedImage encoded = forward.filter(image,null);
        System.out.println(encoded.getColorModel().getColorSpace().getType());
        show(encoded.getRaster());
        show(reverse.filter(encoded,null).getRaster());
        BufferedImage builtin = new ColorConvertOp(ColorSpace.getInstance(ColorSpace.CS_PYCC),null)
                .filter(image,null);
        show(builtin.getRaster());
        for (int x=0;x<4;x++) {
            builtin.setRGB(x,0,image.getRGB(x,1));
            System.out.println(Integer.toHexString(builtin.getRGB(x,0)));
        }
        show(builtin.getRaster());
    }
}
