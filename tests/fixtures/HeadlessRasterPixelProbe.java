import java.awt.image.BufferedImage;
import java.awt.image.WritableRaster;
import java.util.Arrays;

public final class HeadlessRasterPixelProbe {
    public static void main(String[] args) {
        for (int kind = BufferedImage.TYPE_INT_RGB; kind <= BufferedImage.TYPE_BYTE_INDEXED; kind++) {
            BufferedImage image = new BufferedImage(3, 2, kind);
            WritableRaster raster = image.getSubimage(1, 0, 2, 2).getRaster();
            image.setRGB(1, 0, 0x813b7aab);
            int[] reused = {0, 0, 0, 0, 1000};
            System.out.println(kind + ":" + (raster.getPixel(0, 0, reused) == reused)
                    + ":" + Arrays.toString(reused)
                    + ":" + Arrays.toString(raster.getPixel(0, 0, (float[]) null))
                    + ":" + Arrays.toString(raster.getPixel(0, 0, (double[]) null)));
            int[] shortArray = {6};
            try {
                raster.setPixel(0, 0, shortArray);
                System.out.println("set:ok");
            } catch (ArrayIndexOutOfBoundsException expected) {
                System.out.println("set:" + expected.getMessage());
            }
            System.out.println(Arrays.toString(raster.getPixel(0, 0, (int[]) null)));
            raster.setPixel(1, 0, new float[] {7.5f, 0.25f, 130.5f, 255f});
            raster.setPixel(1, 1, new double[] {3.25d, 2.5d, 1.75d, 255d});
            System.out.println(Arrays.toString(image.getRaster().getPixel(2, 0, (int[]) null))
                    + ":" + Arrays.toString(image.getRaster().getPixel(2, 1, (int[]) null)));
        }
    }
}
