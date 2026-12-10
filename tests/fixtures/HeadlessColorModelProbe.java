import java.awt.image.BufferedImage;
import java.awt.image.ColorModel;
import java.awt.image.DirectColorModel;
import java.awt.image.IndexColorModel;

public final class HeadlessColorModelProbe {
    private static void failure(String name, Runnable operation) {
        try {
            operation.run();
            System.out.println(name + ":ok");
        } catch (RuntimeException e) {
            System.out.println(name + ":" + e.getClass().getName() + ":" + e.getMessage());
        }
    }
    public static void main(String[] args) {
        ColorModel standard = ColorModel.getRGBdefault();
        for (int kind = BufferedImage.TYPE_INT_RGB; kind <= BufferedImage.TYPE_BYTE_INDEXED; kind++) {
            BufferedImage image = new BufferedImage(3, 2, kind);
            ColorModel model = image.getColorModel();
            System.out.println(kind + ":" + model.getClass().getName()
                    + ":" + (model == image.getColorModel()) + ":" + (model == standard)
                    + ":" + (model == image.getSubimage(1, 0, 2, 2).getColorModel())
                    + ":" + model.hasAlpha() + ":" + model.isAlphaPremultiplied()
                    + ":" + model.getTransparency() + ":" + model.getPixelSize()
                    + ":" + model.getTransferType() + ":" + model.getNumComponents()
                    + ":" + model.getNumColorComponents() + ":" + java.util.Arrays.toString(model.getComponentSize()));
            int[] sizes = model.getComponentSize();
            sizes[0]--;
            System.out.println("sizes-copy:" + (model.getComponentSize(0) == sizes[0] + 1));
            failure("bad-component", () -> model.getComponentSize(model.getNumComponents()));
            if (model instanceof DirectColorModel) {
                DirectColorModel direct = (DirectColorModel) model;
                System.out.printf("masks:%08x:%08x:%08x:%08x:%08x%n", direct.getRedMask(),
                        direct.getGreenMask(), direct.getBlueMask(), direct.getAlphaMask(), direct.getMask(0));
                int[] masks = direct.getMasks();
                masks[0] = 0;
                System.out.println("masks-copy:" + (direct.getMasks()[0] == direct.getRedMask()));
                failure("bad-mask", () -> direct.getMask(-1));
            }
            if (model instanceof IndexColorModel) {
                IndexColorModel indexed = (IndexColorModel) model;
                int[] rgbs = new int[indexed.getMapSize()];
                indexed.getRGBs(rgbs);
                System.out.println("palette:" + indexed.getMapSize() + ":" + indexed.getTransparentPixel()
                        + ":" + indexed.isValid() + ":" + indexed.isValid(-1) + ":" + indexed.isValid(rgbs.length - 1)
                        + ":" + indexed.isValid(rgbs.length) + ":" + java.util.Arrays.hashCode(rgbs));
            }
        }
    }
}
