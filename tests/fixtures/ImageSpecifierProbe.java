import java.awt.image.*;
import javax.imageio.ImageTypeSpecifier;

public class ImageSpecifierProbe extends ImageTypeSpecifier {
    ImageSpecifierProbe(ColorModel cm, SampleModel sm) {
        super(cm, sm);
    }

    public static void main(String[] args) {
        BufferedImage image = new BufferedImage(3, 2, BufferedImage.TYPE_INT_ARGB);
        ImageTypeSpecifier standard = ImageTypeSpecifier.createFromBufferedImageType(image.getType());
        ImageTypeSpecifier from = ImageTypeSpecifier.createFromRenderedImage(image);
        System.out.println((standard == from) + "/" + from.getSampleModel().getWidth() + "/"
            + (new ImageTypeSpecifier(image).getSampleModel() == image.getSampleModel()));
        BufferedImage indexed = new BufferedImage(3, 2, BufferedImage.TYPE_BYTE_INDEXED);
        ImageTypeSpecifier palette = ImageTypeSpecifier.createFromRenderedImage(indexed);
        System.out.println((palette.getColorModel() == indexed.getColorModel()) + "/"
            + (palette.getSampleModel() == indexed.getSampleModel()) + "/"
            + (palette == ImageTypeSpecifier.createFromRenderedImage(indexed)));
        for (int invalid : new int[]{0, -1, 14}) {
            try { ImageTypeSpecifier.createFromBufferedImageType(invalid); }
            catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
        }
        ColorModel cm = image.getColorModel();
        SampleModel sm = image.getSampleModel();
        ImageSpecifierProbe spec = new ImageSpecifierProbe(cm, sm);
        ImageTypeSpecifier other = new ImageTypeSpecifier(cm, sm);
        System.out.println((spec.colorModel == cm) + "/" + (spec.sampleModel == sm));
        System.out.println(spec.equals(other) + "/" + spec.equals(null) + "/" + spec.equals(image));
        System.out.println(spec.hashCode() == 9 * cm.hashCode() + 14 * sm.hashCode());
        SampleModel next = spec.getSampleModel(7, 6);
        System.out.println(next.getWidth() + "/" + next.getHeight());
        BufferedImage result = spec.createBufferedImage(4, 5);
        System.out.println(result.getWidth() + "/" + result.getHeight() + "/" + result.getType());
        BufferedImage gray = new BufferedImage(1, 1, BufferedImage.TYPE_BYTE_GRAY);
        spec.sampleModel = gray.getSampleModel();
        spec.colorModel = gray.getColorModel();
        System.out.println((spec.getSampleModel() == spec.sampleModel) + "/" + spec.getNumBands()
            + "/" + spec.getBitsPerBand(0) + "/" + spec.getNumComponents());
        try { new ImageTypeSpecifier(cm, spec.sampleModel); }
        catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
        try { new ImageTypeSpecifier(null, sm); }
        catch (IllegalArgumentException expected) { System.out.println("null"); }
        try { spec.getSampleModel(65536, 65536); }
        catch (IllegalArgumentException expected) { System.out.println("overflow"); }
    }
}
