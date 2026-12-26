import java.awt.color.ColorSpace;
import java.awt.image.*;
import java.io.ByteArrayInputStream;
import javax.imageio.ImageIO;

// Use raw samples so that a conversion through sRGB loses information.
public class ImagePngComponentsProbe {
    static void check(String name, BufferedImage source) throws Exception {
        WritableRaster raster = source.getRaster();
        int count = raster.getNumBands();
        for (int b = 0; b < count; b++)
            for (int y = 0; y < 5; y++)
                for (int x = 0; x < 8; x++)
                    raster.setSample(x, y, b, (x * 31 + b * 63 + y * 7) & 255);
        BufferedImage view = source.getSubimage(0, 1, 8, 3);
        System.out.print(name + "/" + count + " direct ");
        javax.imageio.ImageTypeSpecifier spec = javax.imageio.ImageTypeSpecifier.createFromRenderedImage(view);
        boolean available = ImageIO.getImageWriters(spec, "png").hasNext();
        System.out.print(available + " ");
        if (name.equals("cmyk")) {
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
            System.out.println(ImageIO.write(view, "png", out) + "/" + out.size());
        } else {
            ImagePngAssociatedProbe.write(view, null, -1);
        }
        for (int mode : new int[]{0, 1}) {
            for (int[] bands : new int[][]{null, {2, 1, 0}, {1}, {count - 1, 0}}) {
                System.out.print(name + "/" + count + " ");
                ImagePngAssociatedProbe.write(view, bands, mode);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        ImagePngAssociatedProbe.checkFiles = args.length > 0;
        for (int space : new int[]{ColorSpace.CS_sRGB, ColorSpace.CS_LINEAR_RGB, ColorSpace.CS_CIEXYZ}) {
            ColorConvertOp op = new ColorConvertOp(ColorSpace.getInstance(space), null);
            for (int type : new int[]{BufferedImage.TYPE_INT_RGB, BufferedImage.TYPE_INT_ARGB}) {
                BufferedImage input = new BufferedImage(8, 5, type);
                check("space" + space, op.createCompatibleDestImage(input, null));
            }
        }
        java.awt.Graphics2D graphics = new BufferedImage(1, 1, BufferedImage.TYPE_INT_RGB).createGraphics();
        try {
            check("bitmask", graphics.getDeviceConfiguration().createCompatibleImage(
                    8, 5, java.awt.Transparency.BITMASK));
        } finally {
            graphics.dispose();
        }
        check("cmyk", ImageIO.read(new ByteArrayInputStream(ImageJpegCmykProbe.fixture(0))));
    }
}
