import java.awt.image.BufferedImage;
import java.awt.image.WritableRaster;

public final class HeadlessSubimageProbe {
    private static void failure(String name, Runnable operation) {
        try {
            operation.run();
            System.out.println(name + ":ok");
        } catch (RuntimeException e) {
            System.out.println(name + ":" + e.getClass().getName() + ":" + e.getMessage());
        }
    }

    public static void main(String[] args) {
        for (int kind = BufferedImage.TYPE_INT_RGB; kind <= BufferedImage.TYPE_BYTE_INDEXED; kind++) {
            BufferedImage image = new BufferedImage(5, 4, kind);
            image.setRGB(2, 2, 0xccffdfc3);
            BufferedImage sub = image.getSubimage(1, 1, 3, 3);
            BufferedImage nested = sub.getSubimage(1, 1, 2, 2);
            WritableRaster raster = sub.getRaster();
            WritableRaster nestedRaster = nested.getRaster();
            System.out.println(kind + ":" + sub.getType() + ":" + nested.getType()
                    + ":" + sub.getWidth() + ":" + sub.getHeight() + ":" + nested.getWidth()
                    + ":" + (raster.getParent() == image.getRaster())
                    + ":" + (nestedRaster.getParent() == raster)
                    + ":" + (nestedRaster.getWritableParent() == raster)
                    + ":" + nestedRaster.getMinX() + ":" + nestedRaster.getMinY()
                    + ":" + nestedRaster.getSampleModelTranslateX() + ":" + nestedRaster.getSampleModelTranslateY()
                    + ":" + Integer.toHexString(nested.getRGB(0, 0)));
            nested.setRGB(1, 0, 0xd0404080);
            sub.setRGB(0, 2, 0xe030f030);
            int changed = Math.max(1, nestedRaster.getSample(0, 0, 0) / 2);
            nestedRaster.setSample(0, 0, 0, changed);
            int[] region = sub.getRGB(0, 1, 3, 2, null, 0, 3);
            int hash = 1;
            for (int pixel : region) hash = hash * 31 + pixel;
            System.out.println(Integer.toHexString(image.getRGB(3, 2))
                    + ":" + Integer.toHexString(image.getRGB(1, 3))
                    + ":" + image.getRaster().getSample(2, 2, 0) + ":" + hash);
            failure("child-left", () -> image.getSubimage(-1, 0, 2, 2));
            failure("child-top", () -> image.getSubimage(0, -1, 2, 2));
            failure("child-right", () -> image.getSubimage(4, 0, 2, 2));
            failure("child-bottom", () -> image.getSubimage(0, 3, 2, 2));
            failure("width", () -> image.getSubimage(0, 0, 0, 2));
            failure("height", () -> image.getSubimage(0, 0, 2, -1));
            failure("offset-max", () -> image.getSubimage(Integer.MAX_VALUE, 0, 2, 2));
        }
    }
}
